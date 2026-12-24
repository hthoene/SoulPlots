//! What a flag is, and the list of all of them.

use std::fmt;

use super::{FlagSet, Kind, about, everybody, guests, visit};

/// A flag, as its place in the list. The number holds only in memory; files and players use the
/// name.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Flag(u8);

/// Whom a flag concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Concerns {
    /// Everybody without the right to build.
    Guests,
    /// Everybody, or nobody in particular.
    All,
}

/// One entry of the list.
#[derive(Clone, Copy, Debug)]
pub(super) struct About {
    name: &'static str,
    kind: Kind,
    concerns: Concerns,
    is_on: bool,
    is_internal: bool,
}

impl About {
    pub(super) const fn new(name: &'static str, kind: Kind) -> Self {
        Self {
            name,
            kind,
            concerns: Concerns::All,
            is_on: false,
            is_internal: false,
        }
    }

    /// Yes or no, and no where nobody says anything.
    pub(super) const fn off(name: &'static str) -> Self {
        Self::new(name, Kind::Switch)
    }

    /// Yes or no, and yes where nobody says anything.
    pub(super) const fn on(name: &'static str) -> Self {
        Self::off(name).by_default()
    }

    /// Holds where nobody says anything.
    pub(super) const fn by_default(mut self) -> Self {
        self.is_on = true;
        self
    }

    /// Concerns only guests.
    pub(super) const fn guests(mut self) -> Self {
        self.concerns = Concerns::Guests;
        self
    }

    /// Set by SoulPlots alone.
    pub(super) const fn internal(mut self) -> Self {
        self.is_internal = true;
        self
    }
}

/// Makes the constants of a section and its part of the list. The first number is the end of the
/// section before.
macro_rules! flags {
    (after $start:expr; $($(#[doc = $help:literal])* $name:ident = $about:expr;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms, reason = "counts the entries")]
        enum Place { $($name,)* End }
        /// The number behind the last flag of this section.
        pub(super) const END: usize = $start + Place::End as usize;
        /// The entries of this section.
        pub(super) const LIST: [super::list::About; Place::End as usize] = [$($about),*];
        /// What each of them is about, in the same order.
        pub(super) const HELP: &[&str] = &[$(concat!($($help),*)),*];
        $($(#[doc = $help])* pub const $name: super::Flag =
            super::Flag::numbered($start + Place::$name as usize);)*
    };
}
pub(super) use flags;

/// The entries of the list, by number.
static ABOUT: [About; about::END] = {
    let mut all = [guests::LIST[0]; about::END];
    let sections: [&[About]; 4] = [&guests::LIST, &everybody::LIST, &visit::LIST, &about::LIST];
    let (mut at, mut section) = (0, 0);
    while section < sections.len() {
        let mut i = 0;
        while i < sections[section].len() {
            all[at] = sections[section][i];
            at += 1;
            i += 1;
        }
        section += 1;
    }
    assert!(at == all.len(), "a section names the wrong one before it");
    all
};

/// What the flags are about, by section. Apart from the list, which decisions read.
const HELP: [&[&str]; 4] = [guests::HELP, everybody::HELP, visit::HELP, about::HELP];

impl Flag {
    /// How many flags there are.
    pub const COUNT: usize = about::END;

    #[allow(
        clippy::cast_possible_truncation,
        reason = "checked to be below 256, by the compiler"
    )]
    pub(super) const fn numbered(number: usize) -> Self {
        assert!(number < FlagSet::CAPACITY, "too many flags");
        Self(number as u8)
    }

    /// All flags, in the order they are shown.
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        (0..Self::COUNT).map(Self::numbered)
    }

    /// The flag with this name; upper and lower case do not matter.
    pub fn find(name: &str) -> Option<Self> {
        Self::all().find(|flag| flag.name().eq_ignore_ascii_case(name))
    }

    /// Its place in the list, below [`Flag::COUNT`].
    #[inline]
    pub const fn number(self) -> usize {
        self.0 as usize
    }

    #[inline]
    fn about(self) -> &'static About {
        &ABOUT[self.number()]
    }

    /// As it stands in files, commands and permissions.
    pub fn name(self) -> &'static str {
        self.about().name
    }

    /// What it is about, in English, for the reference.
    pub fn help(self) -> &'static str {
        let mut all = HELP.iter().copied().flatten();
        all.nth(self.number()).map_or("", |help| help.trim())
    }

    /// What values it has.
    pub fn kind(self) -> Kind {
        self.about().kind
    }

    /// Whom it concerns.
    pub fn concerns(self) -> Concerns {
        self.about().concerns
    }

    /// Whether it is on where neither a plot nor its area says anything. The other kinds of flags
    /// then do nothing.
    pub fn is_on_by_default(self) -> bool {
        self.about().is_on
    }

    /// Whether only SoulPlots itself sets it, never `/plot flag`.
    pub fn is_internal(self) -> bool {
        self.about().is_internal
    }
}

impl fmt::Debug for Flag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag;

    #[test]
    fn every_flag_is_found_by_its_name_and_explained() {
        for flag in Flag::all() {
            assert_eq!(Flag::find(flag.name()), Some(flag));
            assert!(!flag.help().is_empty(), "{flag:?}");
            assert!(flag.name().len() <= 64);
        }
        assert_eq!(flag::BREAK.number(), 0);
        assert_eq!(flag::ANALYSIS.number() + 1, Flag::COUNT);
        assert_eq!(Flag::find("fall-damage"), None);
    }
}
