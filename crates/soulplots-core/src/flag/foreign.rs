//! Flags other plugins describe. Their values stand in [`More`](crate::plot::More) as text and are
//! read by this table each time, so nothing has to change when a plugin comes or goes.

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use super::{Flag, Kind, MAX_ENTRIES, Reading, Unread, Value};

/// Flags of one plugin.
pub const MAX_FLAGS: usize = 256;
/// Letters of a name.
pub const MAX_NAME: usize = 64;
/// Bytes of all values of such flags a plot can have, hidden ones included.
pub const MAX_BYTES: usize = 32 * 1024;

/// A flag of another plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foreign {
    /// Its name: small letters, digits, `-` and `_`.
    pub name: Arc<str>,
    /// What values it has: [`Kind::Switch`], [`Kind::Whole`], [`Kind::Decimal`], [`Kind::Text`],
    /// [`Kind::Words`] or [`Kind::Blocks`].
    pub kind: Kind,
    /// Its value where neither a plot nor its area has one.
    pub default: Option<Arc<str>>,
    /// What it does, for players.
    pub help: Arc<str>,
    /// Whether it only keeps something for its plugin. Then players never see it.
    pub is_hidden: bool,
}

/// Why a flag of another plugin cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoFlag {
    /// A name has 1 to [`MAX_NAME`] small letters, digits, `-` and `_`.
    Name,
    /// SoulPlots has a flag with this name.
    Own,
    /// There are no flags of this kind for other plugins.
    Kind,
    /// The default is no value of this kind.
    Default,
    /// This plugin describes it with another kind.
    Taken(Arc<str>),
    /// The plugin has more than [`MAX_FLAGS`].
    TooMany,
}

/// For the console, behind the name of the flag.
impl fmt::Display for NoFlag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name => write!(
                f,
                "a name has 1 to {MAX_NAME} small letters a to z, digits, - and _"
            ),
            Self::Own => f.write_str("SoulPlots has a flag with this name itself"),
            Self::Kind => {
                f.write_str("the kinds are switch, whole, decimal, text, words and blocks")
            }
            Self::Default => f.write_str("its default is no value of its kind"),
            Self::Taken(plugin) => write!(
                f,
                "{plugin} has a flag with this name already, of another kind"
            ),
            Self::TooMany => write!(f, "a plugin adds at most {MAX_FLAGS}"),
        }
    }
}

/// All flags other plugins have described since the start.
#[derive(Clone, Debug, Default)]
pub struct ForeignFlags {
    /// By name.
    all: Vec<Entry>,
}

#[derive(Clone, Debug)]
struct Entry {
    flag: Arc<Foreign>,
    /// Whose it is. The first one has described it.
    plugins: Vec<Arc<str>>,
}

impl Foreign {
    /// What a stored text says as a value of this flag; `None` if it does not fit.
    pub fn read(&self, text: &str, reading: &Reading<'_>) -> Option<Value> {
        let reading = Reading {
            keeps_tags: true,
            ..*reading
        };
        Value::parse(self.kind, text, &reading).ok()
    }

    /// The same as text, for whoever does not know the blocks of the server: a list of blocks
    /// counts as it stands there.
    pub fn shown<'a>(&self, text: &'a str) -> Option<Cow<'a, str>> {
        if self.kind == Kind::Blocks {
            return Some(text.trim().into());
        }
        let value = self.read(text, &Reading::default())?;
        Some(value.to_string().into())
    }

    fn check(&self) -> Result<(), NoFlag> {
        let is_fine = |letter: u8| {
            letter.is_ascii_lowercase() || letter.is_ascii_digit() || b"-_".contains(&letter)
        };
        if !(1..=MAX_NAME).contains(&self.name.len()) || !self.name.bytes().all(is_fine) {
            return Err(NoFlag::Name);
        }
        if Flag::find(&self.name).is_some() {
            return Err(NoFlag::Own);
        }
        let is_offered = matches!(
            self.kind,
            Kind::Switch | Kind::Whole | Kind::Decimal | Kind::Text | Kind::Words | Kind::Blocks
        );
        if !is_offered {
            return Err(NoFlag::Kind);
        }
        match &self.default {
            Some(text) if self.shown(text).is_none() => Err(NoFlag::Default),
            _ => Ok(()),
        }
    }

    /// One value out of those of two plots: both lists together, else that of the first one.
    fn joined(&self, own: &str, other: &str) -> Option<String> {
        match self.kind {
            Kind::Words => {
                let read = |text| self.read(text, &Reading::default());
                let both = read(own)?.with(&read(other)?).ok()?;
                Some(both.to_string())
            }
            Kind::Blocks => {
                let mut all = entries(own);
                for entry in entries(other) {
                    if !all.iter().any(|known| known.eq_ignore_ascii_case(entry)) {
                        all.push(entry);
                    }
                }
                (all.len() <= MAX_ENTRIES).then(|| all.join(","))
            }
            _ => None,
        }
    }
}

/// The parts of a list of blocks. A comma in brackets belongs to the states of a block.
fn entries(text: &str) -> Vec<&str> {
    let mut depth = 0_u32;
    let parts = text.split(|letter| {
        match letter {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        letter == ',' && depth == 0
    });
    parts
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .collect()
}

impl ForeignFlags {
    /// Takes in what a plugin describes, in place of what it has described before. Answers which
    /// flags cannot be used. If two plugins describe the same flag, that of the first one counts
    /// for both.
    pub fn add(
        &mut self,
        plugin: &str,
        flags: impl IntoIterator<Item = Foreign>,
    ) -> Vec<(Arc<str>, NoFlag)> {
        let plugin: Arc<str> = plugin.into();
        for entry in &mut self.all {
            entry.plugins.retain(|one| *one != plugin);
        }
        self.all.retain(|entry| !entry.plugins.is_empty());
        let mut refused = Vec::new();
        let mut count = 0;
        for flag in flags {
            let name = Arc::clone(&flag.name);
            let result = if count == MAX_FLAGS {
                Err(NoFlag::TooMany)
            } else {
                self.put(&plugin, flag)
            };
            match result {
                Ok(()) => count += 1,
                Err(why) => refused.push((name, why)),
            }
        }
        refused
    }

    fn put(&mut self, plugin: &Arc<str>, flag: Foreign) -> Result<(), NoFlag> {
        flag.check()?;
        match self.place(&flag.name) {
            Ok(at) => {
                let entry = &mut self.all[at];
                if entry.flag.kind != flag.kind {
                    return Err(NoFlag::Taken(Arc::clone(&entry.plugins[0])));
                }
                if !entry.plugins.contains(plugin) {
                    entry.plugins.push(Arc::clone(plugin));
                }
            }
            Err(at) => self.all.insert(
                at,
                Entry {
                    flag: flag.into(),
                    plugins: vec![Arc::clone(plugin)],
                },
            ),
        }
        Ok(())
    }

    fn place(&self, name: &str) -> Result<usize, usize> {
        self.all
            .binary_search_by(|entry| (*entry.flag.name).cmp(name))
    }

    /// The flag with this name; upper and lower case do not matter.
    pub fn find(&self, name: &str) -> Option<&Arc<Foreign>> {
        let at = self.place(&name.to_ascii_lowercase()).ok()?;
        Some(&self.all[at].flag)
    }

    /// All of them by name.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<Foreign>> {
        self.all.iter().map(|entry| &entry.flag)
    }

    /// Those players may see.
    pub fn visible(&self) -> impl Iterator<Item = &Arc<Foreign>> {
        self.iter().filter(|flag| !flag.is_hidden)
    }

    /// Adds the values of another plot. Where both have one, lists become one list; else that of
    /// the first plot stays, as it does if nobody knows the flag now.
    pub(crate) fn join(&self, own: &mut Vec<Unread>, other: &[Unread]) {
        for one in other {
            let Some(at) = own.iter().position(|known| known.is(&one.name)) else {
                own.push(one.clone());
                continue;
            };
            let flag = self.find(&one.name);
            if let Some(both) = flag.and_then(|flag| flag.joined(&own[at].text, &one.text)) {
                own[at].text = both.into();
            }
        }
    }
}

impl Unread {
    /// Whether it is the value of the flag with this name.
    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flag(name: &str, kind: Kind) -> Foreign {
        Foreign {
            name: name.into(),
            kind,
            default: None,
            help: "".into(),
            is_hidden: false,
        }
    }

    #[test]
    fn a_flag_that_cannot_be_used_is_refused_with_its_reason() {
        let mut all = ForeignFlags::default();
        let long = "a".repeat(MAX_NAME + 1);
        let with_default = |text: &str| Foreign {
            default: Some(text.into()),
            ..flag("tax", Kind::Whole)
        };
        for (flag, why) in [
            (flag("", Kind::Text), NoFlag::Name),
            (flag("Shop", Kind::Text), NoFlag::Name),
            (flag(&long, Kind::Text), NoFlag::Name),
            (flag("pvp", Kind::Switch), NoFlag::Own),
            (flag("song", Kind::Item), NoFlag::Kind),
            (with_default("much"), NoFlag::Default),
        ] {
            let name = Arc::clone(&flag.name);
            assert_eq!(all.add("shop", [flag]), [(name, why)]);
        }
        assert_eq!(all.add("shop", [with_default("7")]), []);
        let many = (0..=MAX_FLAGS).map(|number| flag(&format!("f{number}"), Kind::Text));
        let last = Arc::from(format!("f{MAX_FLAGS}"));
        assert_eq!(all.add("many", many), [(last, NoFlag::TooMany)]);
    }

    #[test]
    fn two_plugins_share_a_flag_and_a_plugin_describes_its_own_anew() {
        let mut all = ForeignFlags::default();
        let names = |all: &ForeignFlags| {
            let names = all.iter().map(|flag| flag.name.to_string());
            names.collect::<Vec<_>>().join(" ")
        };
        all.add("one", [flag("tax", Kind::Whole), flag("shop", Kind::Text)]);
        assert_eq!(all.add("two", [flag("tax", Kind::Whole)]), []);
        let taken = NoFlag::Taken("one".into());
        let other = all.add("three", [flag("tax", Kind::Text)]);
        assert_eq!(other, [("tax".into(), taken)]);
        assert_eq!(all.find("TAX").map(|flag| flag.kind), Some(Kind::Whole));
        assert_eq!(names(&all), "shop tax");
        all.add("one", [flag("rent", Kind::Whole)]);
        assert_eq!(names(&all), "rent tax");
        all.add("two", []);
        assert_eq!(names(&all), "rent");
    }

    #[test]
    fn values_of_two_plots_become_one() {
        let mut all = ForeignFlags::default();
        all.add(
            "shop",
            [
                flag("goods", Kind::Words),
                flag("floor", Kind::Blocks),
                flag("tax", Kind::Whole),
            ],
        );
        let values = |values: &[(&str, &str)]| {
            let values = values.iter().map(|&(name, text)| Unread {
                name: name.into(),
                text: text.into(),
            });
            values.collect::<Vec<_>>()
        };
        let mut own = values(&[
            ("goods", "axe,hoe"),
            ("floor", "stone,oak_door[half=lower,open=true]"),
            ("tax", "5"),
            ("gone", "a"),
        ]);
        let other = values(&[
            ("tax", "7"),
            ("gone", "b"),
            ("floor", "oak_door[half=lower,open=true],dirt"),
            ("Goods", "hoe,bow"),
            ("else", "c"),
        ]);
        all.join(&mut own, &other);
        let joined = values(&[
            ("goods", "axe,hoe,bow"),
            ("floor", "stone,oak_door[half=lower,open=true],dirt"),
            ("tax", "5"),
            ("gone", "a"),
            ("else", "c"),
        ]);
        assert_eq!(own, joined);
    }
}
