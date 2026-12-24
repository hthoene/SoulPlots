//! What wakes the handlers that ask for no [`Action`](soulkit_protect::Action).

use super::Area;
use crate::flag::FlagSet;

/// What the areas of loaded worlds want to hear of. Handlers that nobody needs rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// The flags that are set anywhere: at a plot, in an area or on its roads.
    pub flags: FlagSet,
    /// There is an area at all.
    pub areas: bool,
    /// Somebody is denied somewhere, so steps and teleports can be refused.
    pub denied: bool,
    /// An area is closed, so nobody may enter, build or claim there.
    pub closed: bool,
}

impl Needs {
    pub(super) fn of(area: &Area) -> Self {
        let rules = &area.rules;
        let set = [&rules.flags, &rules.roads].map(|defaults| defaults.flags().all());
        Self {
            flags: area.plots.used().union(&set[0]).union(&set[1]),
            areas: true,
            denied: area.plots.has_denied(),
            closed: !area.is_open,
        }
    }

    pub(super) fn and(self, other: Self) -> Self {
        Self {
            flags: self.flags.union(&other.flags),
            areas: self.areas || other.areas,
            denied: self.denied || other.denied,
            closed: self.closed || other.closed,
        }
    }
}
