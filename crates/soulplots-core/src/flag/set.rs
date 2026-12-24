//! Compact sets of flags.

use super::Flag;

/// A set of flags, one bit for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FlagSet([u64; 2]);

impl FlagSet {
    /// How many flags there can be.
    pub const CAPACITY: usize = 128;
    /// No flag.
    pub const EMPTY: Self = Self([0; 2]);

    /// These flags.
    pub const fn of(flags: &[Flag]) -> Self {
        let mut set = Self::EMPTY;
        let mut i = 0;
        while i < flags.len() {
            set.put(flags[i], true);
            i += 1;
        }
        set
    }

    /// Adds a flag or takes it out.
    pub const fn put(&mut self, flag: Flag, is_in: bool) {
        let number = flag.number();
        let bit = 1 << (number % 64);
        if is_in {
            self.0[number / 64] |= bit;
        } else {
            self.0[number / 64] &= !bit;
        }
    }

    /// Whether the flag is in it.
    #[inline]
    pub const fn has(&self, flag: Flag) -> bool {
        let number = flag.number();
        self.0[number / 64] >> (number % 64) & 1 == 1
    }

    /// Whether there is none in it.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.0[0] | self.0[1] == 0
    }

    /// Whether both have a flag in common.
    #[inline]
    pub const fn meets(&self, other: &Self) -> bool {
        self.0[0] & other.0[0] | self.0[1] & other.0[1] != 0
    }

    /// The flags of both.
    #[must_use]
    pub const fn union(&self, other: &Self) -> Self {
        Self([self.0[0] | other.0[0], self.0[1] | other.0[1]])
    }

    /// Its flags in the order of the list.
    pub fn iter(&self) -> impl Iterator<Item = Flag> + use<> {
        let set = *self;
        Flag::all().filter(move |&flag| set.has(flag))
    }
}

impl FromIterator<Flag> for FlagSet {
    fn from_iter<I: IntoIterator<Item = Flag>>(flags: I) -> Self {
        let mut set = Self::EMPTY;
        for flag in flags {
            set.put(flag, true);
        }
        set
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag;

    #[test]
    fn a_set_has_what_was_put_in() {
        let mut set = FlagSet::of(&[flag::BREAK, flag::ANALYSIS]);
        assert!(set.has(flag::BREAK) && set.has(flag::ANALYSIS) && !set.has(flag::USE));
        assert!(set.meets(&FlagSet::of(&[flag::ANALYSIS])));
        assert!(!set.meets(&FlagSet::of(&[flag::USE])));
        set.put(flag::BREAK, false);
        assert_eq!(set.iter().collect::<Vec<_>>(), [flag::ANALYSIS]);
        assert_eq!(Flag::all().collect::<FlagSet>().iter().count(), Flag::COUNT);
    }
}
