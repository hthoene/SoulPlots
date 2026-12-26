//! What areas say themselves, changed one setting at a time by a program that somebody uses at the
//! same time as others and the file. What was written into the file by hand stays, and counts once
//! that is read again.

use std::io::{self, ErrorKind};
use std::path::Path;

use soulkit::config::{self, Own};
use soulkit::files::{Kept, Problem};
use soulkit::message::Message;

use super::{AreaSettings, Areas, FILE, File, GROUND, path};

/// What an area said itself, and what it shall say.
#[derive(Clone, Debug)]
pub struct Edit {
    /// Its name, as the file has it.
    pub name: String,
    /// What it said.
    pub from: Own,
    /// What it shall say. Everything else it says by now stays.
    pub to: Own,
}

/// The file as somebody may have edited it just now.
#[derive(Debug)]
pub struct Stored {
    file: Kept,
    areas: Areas,
}

/// Whether a setting shapes the ground. It stays as it is as long as the world is there.
pub fn is_ground(key: &str) -> bool {
    GROUND.contains(&key)
}

impl Stored {
    /// Reads the file in the plugin's folder; `base` holds where an area says nothing. Touches files.
    pub fn read(folder: &Path, base: &AreaSettings) -> io::Result<Self> {
        let file = Kept::new(folder.join(FILE));
        let text = String::from_utf8(file.read()?.unwrap_or_default());
        let text = text.map_err(|_| ErrorKind::InvalidData)?;
        let areas = Areas::parse(text, base, &[]);
        Ok(Self { file, areas })
    }

    /// The areas as they stand there.
    pub const fn areas(&self) -> &Areas {
        &self.areas
    }

    /// The same, for whoever only reads.
    pub fn into_areas(self) -> Areas {
        self.areas
    }

    /// Writes other areas there, which were made of these. An error if somebody has edited the file
    /// since it was read. Touches files.
    pub fn write(&self, new: &Areas) -> io::Result<()> {
        self.file.write(new.text.as_bytes())
    }
}

impl Areas {
    /// What an area says itself; `None` if there is none with this name.
    pub fn own(&self, name: &str) -> Option<Own> {
        self.file.worlds.own(name)
    }

    /// The same areas with other settings where they say nothing; `problems` are those of the file
    /// these are from. As the file was read last, so [`renewed`](Self::renewed) has to follow.
    #[must_use]
    pub fn over(&self, base: &AreaSettings, problems: &[Problem]) -> Self {
        Self::parse(self.text.clone(), base, problems)
    }

    /// The same areas, as [`over`](Self::over), with other settings of their own, or what is wrong
    /// with these.
    pub fn edited(&self, edits: &[Edit], base: &AreaSettings) -> Result<Self, Vec<Problem>> {
        let before = self.over(base, &[]).file;
        let mut after = before.clone();
        for Edit { name, from, to } in edits {
            for (key, _) in from.iter().filter(|(key, _)| to.get(key).is_none()) {
                after.worlds.unset(name, key);
            }
            for (key, value) in to.iter().filter(|(key, new)| from.get(key) != Some(*new)) {
                let set = after.worlds.set(name, key, value);
                set.map_err(|wrong| named(wrong, name))?;
            }
        }
        let unreadable = || vec![Problem::of(FILE, Message::new("setup.unreadable"))];
        let changed = config::changed_text::<File>(&self.text, &before, &after);
        let (text, left) = changed.ok_or_else(unreadable)?;
        if !left.is_empty() {
            let no_place = |key| Problem {
                key,
                ..Problem::of(FILE, Message::new("common.config.no-place"))
            };
            return Err(left.into_iter().map(no_place).collect());
        }
        Ok(Self::parse(text, base, &self.base_problems))
    }
}

/// Problems with a value of an area, with their keys as the file has them.
fn named(problems: Vec<Problem>, name: &str) -> Vec<Problem> {
    let of = |problem: Problem| Problem {
        key: path(name, Some(&problem.key)),
        ..problem
    };
    problems.into_iter().map(of).collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn own(all: &[(&str, &str)]) -> Own {
        let all = all.iter();
        all.map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn a_change_keeps_what_was_written_by_hand_and_the_ground_stays() {
        let folder = soulkit::testing::folder("areas-edit");
        let file = folder.join(FILE);
        let text = "# mine\n[worlds.a]\nplot.size = 9\nmisc_spawn_unowned = false\n[worlds.b]\n";
        fs::write(&file, text).unwrap();
        let base = AreaSettings::default();
        let live = Areas::read(&folder, &base, &[]);
        let hand = text.replace("= 9", "= 12") + "home.default = \"center\"\n";
        fs::write(&file, &hand).unwrap();

        let stored = Stored::read(&folder, &base).unwrap();
        assert!(stored.areas().is_whole());
        let from = stored.areas().own("a").unwrap();
        assert_eq!(from.get("plot.size"), Some("12"));
        let edit = Edit {
            name: "a".to_owned(),
            from: own(&[("misc_spawn_unowned", "false")]),
            to: own(&[("world.max_height", "200")]),
        };
        let new = stored
            .areas()
            .edited(std::slice::from_ref(&edit), &base)
            .unwrap();
        stored.write(&new).unwrap();
        let written = fs::read_to_string(&file).unwrap();
        for part in ["# mine", "size = 12", "= \"center\"", "max_height = 200"] {
            assert!(written.contains(part), "{written}");
        }
        assert!(!written.contains("misc_spawn"), "{written}");
        // In force only this one counts, and what the areas say themselves is still known.
        let (now, _) = live.renewed(live.edited(&[edit], &base).unwrap());
        let a = now.get("a").unwrap();
        assert_eq!((a.world.max_height, a.plot.size), (200, 9));
        let said = now.own("a").unwrap();
        assert_eq!(
            said,
            own(&[("plot.size", "9"), ("world.max_height", "200")])
        );
        assert_eq!(now.own("b"), Some(Own::default()));

        fs::write(&file, &hand).unwrap();
        assert!(stored.write(&new).is_err());
        let wrong = Edit {
            name: "b".to_owned(),
            from: Own::default(),
            to: own(&[("world.max_height", "true")]),
        };
        let wrong = live.edited(&[wrong], &base).unwrap_err();
        assert_eq!(wrong[0].key, "worlds.b.world.max_height");
        let mut other = base.clone();
        other.world.max_height = 100;
        let (now, _) = live.renewed(live.over(&other, &[]));
        assert_eq!(now.get("b").unwrap().world.max_height, 100);
    }
}
