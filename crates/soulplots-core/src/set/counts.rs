//! What is set anywhere, so that handlers rest which nobody needs.

use std::sync::Arc;

use crate::flag::{Flag, FlagSet};
use crate::plot::Plot;

/// How many plots there are of each sort.
#[derive(Clone, Debug)]
pub(super) struct Counts(Arc<Table>);

#[derive(Clone, Debug)]
struct Table {
    flags: [u32; Flag::COUNT],
    /// Plots that deny somebody.
    denying: u32,
    /// The flags with a number above 0.
    used: FlagSet,
}

impl Default for Counts {
    fn default() -> Self {
        Self(Arc::new(Table {
            flags: [0; Flag::COUNT],
            denying: 0,
            used: FlagSet::EMPTY,
        }))
    }
}

impl Counts {
    /// The flags that are set at a plot.
    pub(super) fn flags(&self) -> FlagSet {
        self.0.used
    }

    pub(super) fn has_denied(&self) -> bool {
        self.0.denying > 0
    }

    /// A plot is no longer as it was, or is there now. The numbers never fall below 0, because
    /// each plot goes as it came.
    pub(super) fn change(&mut self, old: Option<&Plot>, new: Option<&Plot>) {
        let flags = |plot: Option<&Plot>| plot.map_or(FlagSet::EMPTY, |plot| plot.flags.all());
        let denies = |plot: Option<&Plot>| plot.is_some_and(|plot| plot.members.denies());
        if (flags(old), denies(old)) == (flags(new), denies(new)) {
            return;
        }
        let table = Arc::make_mut(&mut self.0);
        for flag in flags(old).iter() {
            let count = &mut table.flags[flag.number()];
            *count = count.saturating_sub(1);
            table.used.put(flag, *count > 0);
        }
        for flag in flags(new).iter() {
            table.flags[flag.number()] += 1;
            table.used.put(flag, true);
        }
        table.denying = table.denying.saturating_sub(denies(old).into()) + u32::from(denies(new));
    }
}
