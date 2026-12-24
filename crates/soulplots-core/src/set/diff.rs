//! What differs between two moments.

use super::Plots;
use crate::plot::Plot;

/// A plot that differs: as it was and as it is, `None` where there was or is none.
pub type Changed<'a> = (Option<&'a Plot>, Option<&'a Plot>);

impl Plots {
    /// The plots that differ from those at an earlier moment, all of them if there was no area
    /// then. Quick as long as little has changed, however many plots there are.
    pub fn changed_since<'a>(&'a self, old: Option<&'a Self>) -> Vec<Changed<'a>> {
        let mut changed = Vec::new();
        self.all.compare(old.map(|old| &old.all), &mut |new, old| {
            let (new, old) = (new.and_then(Option::as_ref), old.and_then(Option::as_ref));
            if new != old {
                changed.push((old, new));
            }
        });
        changed
    }

    /// Whether nothing has changed since then. A look at one place, but a change that was taken
    /// back counts as one.
    pub fn is_same(&self, old: &Self) -> bool {
        self.all.is_same(&old.all)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use soulkit::testing::Rng;

    use super::*;
    use crate::grid::{Grid, PlotId, Side};
    use crate::set::PlotNo;

    /// The plots by their ids, of which each is there once.
    fn by_id(all: &[Plot]) -> HashMap<PlotId, &Plot> {
        let by_id: HashMap<_, _> = all.iter().map(|plot| (plot.id(), plot)).collect();
        assert_eq!(by_id.len(), all.len());
        by_id
    }

    #[test]
    fn only_what_differs_is_found() {
        let mut plots = Plots::new(Grid::new(42, 7, None).unwrap());
        let mut random = Rng::new(3);
        let mut numbers: Vec<PlotNo> = Vec::new();
        for round in 0..400_u32 {
            let old = plots.clone();
            assert!(plots.is_same(&old));
            // More of them each time, so that the tree grows between two moments as well.
            for _ in 0..=round / 8 {
                let id = plots.free().next().unwrap();
                numbers.push(plots.insert(Plot::new(id, 1, 0)).unwrap());
            }
            let one = numbers[random.below(u32::try_from(numbers.len()).unwrap()) as usize];
            // Some of them are gone already.
            let _: bool = match random.below(3) {
                0 => plots.remove(one).is_ok(),
                1 => plots
                    .change(one, |plot| plot.set_owner(round.into()))
                    .is_ok(),
                _ => plots.join(PlotId::new(0, 0), Side::East).is_ok(),
            };
            assert!(!plots.is_same(&old));
            let all =
                |plots: &Plots| -> Vec<Plot> { plots.iter().map(|(_, p)| p.clone()).collect() };
            let (before, after) = (all(&old), all(&plots));
            let (was, is) = (by_id(&before), by_id(&after));
            let changed = plots.changed_since(Some(&old));
            let gone = changed.iter().filter_map(|(old, _)| *old);
            let gone: Vec<_> = gone.cloned().collect();
            let new: Vec<_> = changed
                .iter()
                .filter_map(|(_, new)| *new)
                .cloned()
                .collect();
            assert!(
                before
                    .iter()
                    .filter(|plot| is.get(&plot.id()) != Some(plot))
                    .eq(&gone)
            );
            assert!(
                after
                    .iter()
                    .filter(|plot| was.get(&plot.id()) != Some(plot))
                    .eq(&new)
            );
        }
        assert_eq!(plots.changed_since(None).len(), plots.len());
    }
}
