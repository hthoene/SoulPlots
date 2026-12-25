//! Lists of blocks follow the tags of the server when data packs are reloaded.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::{AreaNo, View};
use crate::flag::{Defaults, Flag, FlagSet, Flags, Kind, StateTable};
use crate::set::PlotNo;

/// Plots whose lists have other blocks with new tags: their flags as they were, and as they are
/// to be.
#[derive(Debug)]
pub struct Stale(Vec<(AreaNo, PlotNo, Flags, Flags)>);

impl View {
    /// Finds the plots whose lists have other blocks in this table. Looks at every plot of an area
    /// where one has such a list, so not under a lock.
    pub fn stale_lists(&self, table: &StateTable) -> Stale {
        let mut stale = Vec::new();
        for (number, area) in self.with_lists() {
            for (plot, own) in area.plots.iter() {
                if let Some(new) = own.flags.renewed(table) {
                    stale.push((number, plot, own.flags.clone(), new));
                }
            }
        }
        Stale(stale)
    }

    /// Gives these plots and all areas the blocks of their tags in this table.
    pub fn renew_lists(&mut self, Stale(stale): Stale, table: &StateTable) {
        for (number, plot, old, new) in stale {
            // Nothing may change in a closed area; it is read again before it opens.
            let area = self.area_mut(number).filter(|area| area.is_open);
            let _ = area.map(|area| {
                area.plots.change(plot, |plot| {
                    if plot.flags == old {
                        plot.flags = new;
                    } else if let Some(new) = plot.flags.renewed(table) {
                        plot.flags = new;
                    }
                })
            });
        }
        let numbers: Vec<_> = self.areas().map(|(number, _)| number).collect();
        for number in numbers {
            let Some(area) = self.area(number) else {
                continue;
            };
            let renewed = |defaults: &Defaults| defaults.flags().renewed(table).map(Defaults::new);
            let (flags, roads) = (renewed(&area.rules.flags), renewed(&area.rules.roads));
            if (flags.is_some() || roads.is_some())
                && let Some(area) = self.area_mut(number)
            {
                let rules = Arc::make_mut(&mut area.rules);
                rules.flags = flags.unwrap_or_else(|| rules.flags.clone());
                rules.roads = roads.unwrap_or_else(|| rules.roads.clone());
            }
        }
    }

    /// The tags lists of blocks name although they are not in this table.
    pub fn missing_tags(&self, table: &StateTable) -> BTreeSet<Arc<str>> {
        let rules = self.areas().map(|(_, area)| &area.rules);
        let of_areas = rules.flat_map(|rules| [rules.flags.flags(), rules.roads.flags()]);
        let plots = self.with_lists().flat_map(|(_, area)| area.plots.iter());
        let all = of_areas.chain(plots.map(|(_, plot)| &plot.flags));
        let tags = all.flat_map(Flags::tags);
        tags.filter(|tag| table.tag(tag).is_none())
            .map(Into::into)
            .collect()
    }

    /// The areas where a plot has a list of blocks.
    fn with_lists(&self) -> impl Iterator<Item = (AreaNo, &super::Area)> {
        let lists: FlagSet = Flag::all()
            .filter(|flag| flag.kind() == Kind::Blocks)
            .collect();
        self.areas()
            .filter(move |(_, area)| area.plots.used().meets(&lists))
    }
}

#[cfg(test)]
mod tests {
    use souledit_core::common::state::{DataVersion, StateId, StateInfo, StateTableBuilder};
    use soulkit_protect::BlockState;

    use super::*;
    use crate::flag::{self, Reading, Value};
    use crate::grid::{Grid, PlotId};
    use crate::plot::Plot;
    use crate::set::Plots;
    use crate::view::Area;

    /// Stone and dirt, with these tags.
    fn table(tags: &[(&str, &str)]) -> StateTable {
        let mut builder = StateTableBuilder::new(DataVersion(1));
        for (name, number) in [("minecraft:stone", 0), ("minecraft:dirt", 1)] {
            let id = StateId::new(number).unwrap();
            let info = StateInfo {
                text: name.into(),
                ..StateInfo::default()
            };
            builder.add_block(name, id, id, [info]).unwrap();
        }
        for (tag, block) in tags {
            builder.add_tag(tag, [*block]).unwrap();
        }
        builder.finish().unwrap()
    }

    #[test]
    fn lists_follow_tags_that_change_go_and_come() {
        let first = table(&[("mine:shops", "stone")]);
        let flags = |text| {
            let reading = Reading {
                states: Some(&first),
                keeps_tags: true,
                ..Reading::default()
            };
            let mut flags = Flags::default();
            let value = Value::parse(Kind::Blocks, text, &reading).unwrap();
            assert!(flags.set(flag::USE, value));
            flags
        };
        let mut view = View::default();
        let mut plots = Plots::new(Grid::new(42, 7, None).unwrap());
        for (x, text) in [(0, "#mine:shops"), (1, "dirt"), (2, "dirt,#mine:late")] {
            let mut plot = Plot::new(PlotId::new(x, 0), 7, 0);
            plot.flags = flags(text);
            plots.insert(plot).unwrap();
        }
        let area = view.insert(Area::new("w", "w", plots)).unwrap();
        let rules = Arc::make_mut(&mut view.area_mut(area).unwrap().rules);
        rules.roads = Defaults::new(flags("#mine:shops"));
        // Which of the two blocks may be used: on the roads and on the three plots.
        let used = |view: &View| {
            let area = view.area(area).unwrap();
            let own = area.plots.iter().map(|(_, plot)| &plot.flags);
            let all = [area.rules.roads.flags()].into_iter().chain(own);
            let has = |flags: &Flags| {
                [0, 1].map(|state| {
                    let nothing = Defaults::default();
                    nothing.has_block(flags, flag::USE, BlockState(state))
                })
            };
            all.map(has).collect::<Vec<_>>()
        };
        let (none, stone, dirt) = ([false; 2], [true, false], [false, true]);
        assert_eq!(used(&view), [stone, stone, dirt, dirt]);
        for (tags, told, missing) in [
            (
                &[("mine:shops", "dirt"), ("mine:late", "stone")][..],
                [dirt, dirt, dirt, [true; 2]],
                &[][..],
            ),
            (&[], [none, none, dirt, dirt], &["mine:late", "mine:shops"]),
            (
                &[("mine:shops", "stone")],
                [stone, stone, dirt, dirt],
                &["mine:late"],
            ),
        ] {
            let table = table(tags);
            let before = view.clone();
            view.renew_lists(view.stale_lists(&table), &table);
            assert_eq!(used(&view), told);
            let gone = view.missing_tags(&table);
            assert_eq!(gone.iter().map(|tag| &**tag).collect::<Vec<_>>(), missing);
            assert_eq!(view.stale_lists(&table).0.len(), 0);
            // Nothing to write down, and nothing to tell others.
            let (new, old) = (&view.area(area).unwrap().plots, before.area(area).unwrap());
            assert_eq!(new.changed_since(Some(&old.plots)).len(), 0);
        }
    }
}
