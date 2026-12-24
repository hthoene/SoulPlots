//! What wakes the handlers that ask for no [`Action`](soulkit_protect::Action).

use super::Area;
use crate::flag::{self, FlagSet};

/// What the areas of loaded worlds want to hear of. Handlers that nobody needs rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// The flags that are set anywhere: at a plot, in an area or on its roads.
    pub flags: FlagSet,
    /// There is an area at all.
    pub areas: bool,
    /// A step can be refused: somebody is denied somewhere, or an area is closed, ends at a border
    /// or lets nobody out.
    pub refuses: bool,
}

impl Needs {
    pub(super) fn of(area: &Area) -> Self {
        let rules = &area.rules;
        let set = [&rules.flags, &rules.roads].map(|defaults| defaults.flags().all());
        let flags = area.plots.used().union(&set[0]).union(&set[1]);
        Self {
            areas: true,
            refuses: area.plots.has_denied()
                || !area.is_open
                || rules.border.is_some()
                || flags.has(flag::DENY_EXIT),
            flags,
        }
    }

    pub(super) fn and(self, other: Self) -> Self {
        Self {
            flags: self.flags.union(&other.flags),
            areas: self.areas || other.areas,
            refuses: self.refuses || other.refuses,
        }
    }
}
