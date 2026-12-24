//! Flags of ours and of other plugins alike.

use std::sync::Arc;

use super::{Plot, TooLarge};
use crate::flag::{Defaults, Flag, Foreign, ForeignFlags, Kind, Reading, Value};

/// A flag of ours, or one another plugin has described.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnyFlag {
    /// One of ours.
    Own(Flag),
    /// One of another plugin.
    Foreign(Arc<Foreign>),
}

/// Whose value of a flag holds on a plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// That of the plot itself.
    Plot,
    /// That of its area.
    Area,
    /// What the flag has by itself.
    Default,
}

/// Why a flag has not got a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSet {
    /// The value is of another kind.
    Kind,
    /// The plot would keep too much for other plugins.
    TooLarge,
}

impl From<TooLarge> for NotSet {
    fn from(_: TooLarge) -> Self {
        Self::TooLarge
    }
}

impl From<Flag> for AnyFlag {
    fn from(flag: Flag) -> Self {
        Self::Own(flag)
    }
}

impl AnyFlag {
    /// The flag with this name, also one that players do not see.
    pub fn find(name: &str, foreign: &ForeignFlags) -> Option<Self> {
        let of_others = || foreign.find(name).cloned().map(Self::Foreign);
        Flag::find(name).map(Self::Own).or_else(of_others)
    }

    /// Its name.
    pub fn name(&self) -> &str {
        match self {
            Self::Own(flag) => flag.name(),
            Self::Foreign(flag) => &flag.name,
        }
    }

    /// What values it has.
    pub fn kind(&self) -> Kind {
        match self {
            Self::Own(flag) => flag.kind(),
            Self::Foreign(flag) => flag.kind,
        }
    }

    /// Whether players never see it: ours that only the plugin sets, and hidden ones of others.
    pub fn is_internal(&self) -> bool {
        match self {
            Self::Own(flag) => flag.is_internal(),
            Self::Foreign(flag) => flag.is_hidden,
        }
    }

    /// Its value on the plot itself.
    pub fn of_plot(&self, plot: &Plot, reading: &Reading<'_>) -> Option<Value> {
        match self {
            Self::Own(flag) => plot.flags.get(*flag),
            Self::Foreign(flag) => {
                let text = plot.more()?.foreign_text(&flag.name)?;
                flag.read(text, reading)
            }
        }
    }

    /// Its value for all plots of an area.
    pub fn of_area(&self, area: &Defaults, reading: &Reading<'_>) -> Option<Value> {
        match self {
            Self::Own(flag) => area.flags().get(*flag),
            Self::Foreign(flag) => flag.read(of_area(area, &flag.name)?, reading),
        }
    }

    /// Its value where neither says anything.
    pub fn by_default(&self, reading: &Reading<'_>) -> Option<Value> {
        match self {
            Self::Own(flag) => {
                let is_switch = flag.kind() == Kind::Switch;
                is_switch.then(|| Value::Switch(flag.is_on_by_default()))
            }
            Self::Foreign(flag) => flag.read(flag.default.as_ref()?, reading),
        }
    }

    /// The text of a value, for whoever does not know the blocks of the server; and whose it is.
    /// `None` where nobody says anything.
    pub fn shown(&self, plot: Option<&Plot>, area: &Defaults) -> Option<(String, Whose)> {
        let nothing = Reading::default();
        let own = |value: Option<Value>, from| Some((value?.to_string(), from));
        match self {
            Self::Own(_) => own(
                plot.and_then(|plot| self.of_plot(plot, &nothing)),
                Whose::Plot,
            )
            .or_else(|| own(self.of_area(area, &nothing), Whose::Area))
            .or_else(|| own(self.by_default(&nothing), Whose::Default)),
            Self::Foreign(flag) => {
                let of_plot = plot.and_then(|plot| plot.more()?.foreign_text(&flag.name));
                let texts = [
                    (of_plot, Whose::Plot),
                    (of_area(area, &flag.name), Whose::Area),
                    (flag.default.as_deref(), Whose::Default),
                ];
                let mut fitting = texts
                    .into_iter()
                    .filter_map(|(text, from)| Some((flag.shown(text?)?.into_owned(), from)));
                fitting.next()
            }
        }
    }

    /// Gives it a value on a plot, or takes that away. After an error the plot is as before.
    pub fn put(&self, plot: &mut Plot, value: Option<Value>) -> Result<(), NotSet> {
        let is_fine = value.as_ref().is_none_or(|value| value.is(self.kind()));
        match (self, value) {
            _ if !is_fine => return Err(NotSet::Kind),
            (Self::Own(flag), Some(value)) => _ = plot.flags.set(*flag, value),
            (Self::Own(flag), None) => plot.flags.remove(*flag),
            (Self::Foreign(flag), value) => {
                let text = value.map(|value| value.to_string());
                plot.edit_more(|more| more.set_foreign(&flag.name, text.as_deref()))?;
            }
        }
        Ok(())
    }
}

fn of_area<'a>(area: &'a Defaults, name: &str) -> Option<&'a str> {
    let mut all = area.flags().unread().iter();
    all.find(|one| one.is(name)).map(|one| &*one.text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag::{Flags, Unread};
    use crate::grid::PlotId;

    #[test]
    fn a_value_is_there_before_with_and_after_its_plugin() {
        let mut plot = Plot::new(PlotId::new(1, 1), 7, 0);
        plot.edit_more(|more| more.set_foreign("tax", Some("7")))
            .unwrap();
        let mut flags = Flags::default();
        flags.set_unread(vec![Unread {
            name: "tax".into(),
            text: "3".into(),
        }]);
        let area = Defaults::new(flags);
        let mut all = ForeignFlags::default();
        let shown = |all: &ForeignFlags, plot: &Plot| {
            let (text, from) = AnyFlag::find("tax", all)?.shown(Some(plot), &area)?;
            Some(format!("{text} {from:?}"))
        };
        assert_eq!(shown(&all, &plot), None);
        let tax = Foreign {
            name: "tax".into(),
            kind: Kind::Whole,
            default: Some("1".into()),
            help: "".into(),
            is_hidden: false,
        };
        all.add("shop", [tax.clone()]);
        assert_eq!(shown(&all, &plot).as_deref(), Some("7 Plot"));
        let flag = AnyFlag::find("Tax", &all).unwrap();
        let no_number = flag.put(&mut plot, Some(Value::Switch(true)));
        assert_eq!(no_number, Err(NotSet::Kind));
        assert_eq!(flag.put(&mut plot, None), Ok(()));
        assert_eq!(plot, Plot::new(PlotId::new(1, 1), 7, 0));
        assert_eq!(shown(&all, &plot).as_deref(), Some("3 Area"));
        // The next version of the plugin has another kind: the value is passed over, but stays.
        plot.edit_more(|more| more.set_foreign("tax", Some("7")))
            .unwrap();
        let kind = Kind::Switch;
        let default = Some("true".into());
        all.add(
            "shop",
            [Foreign {
                kind,
                default,
                ..tax
            }],
        );
        assert_eq!(shown(&all, &plot).as_deref(), Some("true Default"));
        all.add("shop", []);
        assert_eq!(shown(&all, &plot), None);
        assert_eq!(plot.foreign().len(), 1);
    }
}
