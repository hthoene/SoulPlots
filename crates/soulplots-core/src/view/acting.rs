//! What holds for the machines and mobs of all areas, and what is on at one place.

use soulkit::pos::BlockPos;

use super::{Here, View, WorldKey};
use crate::flag::{self, Flag, Flags, Value};
use crate::plot::{Online, Plot, Role};
use crate::set::Place;

/// Settings of the whole server that handlers ask for. The defaults are the original's.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Acting {
    /// `redstone.disable-unoccupied`: redstone works only while a player is on the plot.
    pub needs_visitor: bool,
    /// `redstone.disable-offline`: it works only while an owner or member is online.
    pub needs_member: bool,
    /// `enabled-components.disable-beacon-effect-overflow`: beacons act only in their own plot.
    pub keeps_beacons: bool,
    /// `paper-components.entity-pathing`: mobs plan no way out of their plot.
    pub keeps_mobs: bool,
    /// `enabled-components.kill-road-…`: what does not stay on roads.
    pub roads: Litter,
    /// `enabled-components.chunk-processor`: what a chunk of an area may hold; `None`: anything.
    pub chunks: Option<PerChunk>,
    /// `chunk-processor.auto-trim`: chunks no claimed plot needs are not saved while nobody changes them.
    pub skips_untouched: bool,
}

/// What a chunk of an area may hold, and whether its blocks react to changes beside them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerChunk {
    /// Blocks with contents or data of their own.
    pub most_blocks: u32,
    /// Beings and things, without players and what lies around.
    pub most_beings: u32,
    /// Blocks are not updated by their neighbours.
    pub is_still: bool,
}

/// What is removed from roads. Nothing by default.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own"
)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Litter {
    /// Animals, villagers and monsters.
    pub mobs: bool,
    /// Items that lie around.
    pub items: bool,
    /// Boats and minecarts.
    pub vehicles: bool,
    /// Of the mobs also those that belong to somebody.
    pub owned: bool,
    /// Of the mobs also those with a name.
    pub named: bool,
    /// Ticks between two looks.
    pub every_ticks: u32,
}

/// What may lie or walk on a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    /// An animal, a villager or a monster.
    Mob,
    /// An item.
    Item,
    /// A boat or a minecart.
    Vehicle,
}

impl Litter {
    /// Whether anything is removed at all.
    pub const fn is_any(self) -> bool {
        self.mobs || self.items || self.vehicles
    }

    /// Whether this is removed. `is_spared` is asked, only about mobs, whether one has a name or an
    /// owner, whichever of them saves it.
    pub fn takes(self, thing: Thing, is_spared: impl FnOnce(Spares) -> bool) -> bool {
        match thing {
            Thing::Item => self.items,
            Thing::Vehicle => self.vehicles,
            Thing::Mob => {
                self.mobs
                    && !is_spared(Spares {
                        named: !self.named,
                        owned: !self.owned,
                    })
            }
        }
    }
}

/// What saves a mob on a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spares {
    /// A name of its own.
    pub named: bool,
    /// Being tamed or on a leash.
    pub owned: bool,
}

impl Default for Acting {
    fn default() -> Self {
        Self {
            needs_visitor: false,
            needs_member: false,
            keeps_beacons: true,
            keeps_mobs: true,
            roads: Litter::default(),
            chunks: None,
            skips_untouched: false,
        }
    }
}

impl Acting {
    /// Whether `chunk-processor.disable-physics` holds.
    pub fn is_still(&self) -> bool {
        self.chunks.is_some_and(|chunks| chunks.is_still)
    }
}

impl View {
    /// Whether a flag is on at a place. On roads the flags of the plots do not count, only
    /// `road.flags`.
    #[inline]
    pub fn is_on(&self, here: Here, flag: Flag) -> bool {
        self.flags(here, |defaults, own| defaults.is_on(own, flag))
            .unwrap_or(false)
    }

    /// The value of a flag that is no switch.
    pub fn value(&self, here: Here, flag: Flag) -> Option<Value> {
        self.flags(here, |defaults, own| defaults.value(own, flag).cloned())?
    }

    #[inline]
    fn flags<R>(&self, here: Here, ask: impl FnOnce(&flag::Defaults, &Flags) -> R) -> Option<R> {
        let area = self.area(here.area)?;
        let rules = &area.rules;
        Some(match here.place {
            Place::Road => ask(&rules.roads, rules.roads.flags()),
            Place::Plot(plot) => ask(&rules.flags, &area.plots.get(plot)?.flags),
            Place::Unowned(_) | Place::Outside => ask(&rules.flags, &Flags::default()),
        })
    }

    /// Whether fire may light a portal of these blocks: `deny-portals` is off at each of them, and
    /// all lie in the same plot, on the road or outside.
    pub fn may_hold_portal(&self, world: WorldKey, blocks: &[BlockPos]) -> bool {
        let mut places = blocks.iter().map(|&at| self.here(world, at));
        let Some(first) = places.next() else {
            return true;
        };
        !first.is_some_and(|here| self.is_on(here, flag::DENY_PORTALS))
            && places.all(|place| place == first)
    }

    /// Whether something at one block may not go to another, because it would leave its plot.
    /// Whatever is on a road goes where it likes.
    #[inline]
    pub fn leaves(&self, world: WorldKey, from: BlockPos, to: BlockPos) -> bool {
        let Some(here) = self.here(world, from) else {
            return false;
        };
        here.place != Place::Road && self.here(world, to) != Some(here)
    }

    /// Whether two blocks lie in different plots, or one in a plot and the other on a road or in
    /// the wilderness.
    #[inline]
    pub fn is_apart(&self, world: WorldKey, from: BlockPos, to: BlockPos) -> bool {
        self.here(world, from) != self.here(world, to)
    }

    /// Whether redstone works there. `is_visited` is asked only if it matters whether a player is
    /// on the plot.
    pub fn has_power(
        &self,
        here: Here,
        online: &(impl Online + ?Sized),
        is_visited: impl FnOnce() -> bool,
    ) -> bool {
        if !self.is_on(here, flag::REDSTONE) {
            return false;
        }
        let is_attended = || {
            let plot = self.plot(here).map(|(_, plot)| plot);
            plot.is_none_or(|plot| plot.is_of_server() || has_somebody(plot, online))
        };
        here.place == Place::Road
            || (!self.acting.needs_member || is_attended())
                && (!self.acting.needs_visitor || is_visited())
    }
}

/// Whether an owner or member is online.
fn has_somebody(plot: &Plot, online: &(impl Online + ?Sized)) -> bool {
    let mut members = [Role::Trusted, Role::Added]
        .into_iter()
        .flat_map(|role| plot.members.list(role));
    plot.owners().any(|player| online.is_online(player))
        || members.any(|player| online.is_online(player))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag::Defaults;
    use crate::grid::{Grid, PlotId, Side};
    use crate::set::Plots;
    use crate::view::Area;
    use std::sync::Arc;

    const KEY: WorldKey = WorldKey {
        index: 0,
        generation: 0,
    };

    #[test]
    fn machines_stand_still_where_a_flag_or_a_setting_says_so() {
        let mut plots = Plots::new(Grid::new(10, 4, None).unwrap());
        let mut plot = Plot::new(PlotId::new(1, 1), 1, 0);
        plot.members.put(2, Role::Added).unwrap();
        let home = plots.insert(plot).unwrap();
        let mut view = View::default();
        let area = view.insert(Area::new("w", "w", plots)).unwrap();
        view.load(KEY, "w");
        let at = |x| BlockPos::new(x, 64, 5);
        let has_power = |view: &View, x, player: u128, is_visited| {
            let here = view.here(KEY, at(x)).unwrap();
            view.has_power(here, &|other| other == player, || is_visited)
        };
        // A plot with an owner, a road, a plot without one.
        let all = |view: &View, player, is_visited| {
            [5, 13, 18].map(|x| has_power(view, x, player, is_visited))
        };
        assert_eq!(all(&view, 9, false), [true; 3]);
        view.acting.needs_member = true;
        assert_eq!(all(&view, 9, false), [false, true, true]);
        assert_eq!(all(&view, 2, false), [true; 3]);
        view.acting.needs_visitor = true;
        assert_eq!(all(&view, 1, false), [false, true, false]);
        assert_eq!(all(&view, 1, true), [true; 3]);

        view.acting = Acting::default();
        let off = |view: &mut View| {
            let area = view.area_mut(area).unwrap();
            let off =
                |plot: &mut Plot| assert!(plot.flags.set(flag::REDSTONE, Value::Switch(false)));
            area.plots.change(home, off).unwrap();
        };
        off(&mut view);
        assert_eq!(all(&view, 1, true), [false, true, true]);
        let mut roads = Flags::default();
        assert!(roads.set(flag::REDSTONE, Value::Switch(false)));
        let rules = &mut view.area_mut(area).unwrap().rules;
        Arc::make_mut(rules).roads = Defaults::new(roads);
        assert_eq!(all(&view, 1, true), [false, false, true]);
    }

    #[test]
    fn a_merged_plot_is_not_apart_from_its_former_road() {
        let mut plots = Plots::new(Grid::new(10, 1, None).unwrap());
        for x in [1, 2] {
            plots.insert(Plot::new(PlotId::new(x, 1), 1, 0)).unwrap();
        }
        let mut view = View::default();
        let area = view.insert(Area::new("w", "w", plots)).unwrap();
        view.load(KEY, "w");
        let at = |x| BlockPos::new(x, 64, 5);
        // The road is at 11, the second plot begins behind it.
        let is_apart = |view: &View| [5, 11, 12].map(|x| view.is_apart(KEY, at(10), at(x)));
        assert_eq!(is_apart(&view), [false, true, true]);
        let plots = &mut view.area_mut(area).unwrap().plots;
        plots.join(PlotId::new(1, 1), Side::East).unwrap();
        assert_eq!(is_apart(&view), [false; 3]);
        // Outside of all areas everything is alike.
        let elsewhere = WorldKey { index: 1, ..KEY };
        assert!(!view.is_apart(elsewhere, at(5), at(12)));
    }

    #[test]
    fn roads_lose_only_what_the_settings_name() {
        let tame = |spares: Spares| spares.owned;
        let named = |spares: Spares| spares.named;
        let wild = |_: Spares| false;
        let mut roads = Litter::default();
        assert!(!roads.is_any() && !roads.takes(Thing::Mob, wild));
        roads.mobs = true;
        assert!(roads.is_any() && roads.takes(Thing::Mob, wild));
        assert!(!roads.takes(Thing::Mob, tame) && !roads.takes(Thing::Mob, named));
        assert!(!roads.takes(Thing::Item, wild) && !roads.takes(Thing::Vehicle, wild));
        roads.owned = true;
        assert!(roads.takes(Thing::Mob, tame) && !roads.takes(Thing::Mob, named));
    }
}
