//! The areas of all worlds.

use std::collections::BTreeSet;
use std::sync::Arc;

use soulkit::pos::BlockPos;
use soulkit_protect::Action;

use super::{Acting, Cluster, Locks, Needs, Rules, Terrain};
use crate::flag::ForeignFlags;
use crate::plot::Plot;
use crate::rule;
use crate::set::{Place, Plots};
use crate::work::{Work, Works};

/// The server's number for a loaded world. An unloaded world's index is used again, with another
/// generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldKey {
    /// The index, a small number.
    pub index: u32,
    /// Which of the worlds with this index is meant.
    pub generation: u32,
}

/// The number of an area in its [`View`]. It stays the same until the server stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AreaNo(u32);

/// All areas, also those of worlds that are not loaded.
#[derive(Clone, Debug, Default)]
pub struct View {
    areas: Vec<Option<Arc<Area>>>,
    /// The loaded worlds with areas, by index.
    worlds: Vec<Option<World>>,
    /// What holds for machines and mobs in all of them.
    pub acting: Acting,
    /// What still has to happen on the ground of plots.
    pub(crate) works: Works,
    /// The flags of other plugins.
    pub(crate) foreign: Arc<ForeignFlags>,
    /// The payments whose purpose is in this state, by their numbers, until the list of payments knows.
    pub(crate) paid: Arc<BTreeSet<u64>>,
    /// How many of the steps that led here were noted as those of plugins.
    pub(crate) plugin_changes: u64,
}

#[derive(Clone, Debug)]
struct World {
    key: WorldKey,
    areas: Arc<[AreaNo]>,
}

/// A grid of plots in a world.
#[derive(Clone, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the area"
)]
pub struct Area {
    /// Its full name: that of its world, or `world:id` for one of several.
    pub name: Arc<str>,
    /// The name of its world.
    pub world: Arc<str>,
    /// Where its cells lie, and its plots.
    pub plots: Plots,
    /// What holds in it.
    pub rules: Arc<Rules>,
    /// Where work runs.
    pub locks: Locks,
    /// Where only invited players may claim.
    pub clusters: Arc<[Cluster]>,
    /// Whether its plots and rules are known. As long as they are not, everything is refused.
    pub is_open: bool,
    /// Whether nobody has found out yet if its old chunks look as its settings say. As long as that
    /// is so, no work puts untouched ground anywhere. For a [single plot](Self::is_single): whether the
    /// ground it had is not in its file yet.
    pub is_unsure: bool,
    /// The UUID of the world its plots belong to; `None` until such a world was loaded.
    pub identity: Option<u128>,
    /// The one they were of until the present one has kept them.
    pub before: Option<u128>,
    /// Whether its world was deleted on purpose, and nobody has made another one since.
    pub is_gone: bool,
    /// Whether the console has said that another world keeps the plots. Once is enough: a map can be
    /// copied afresh again and again.
    pub is_told: bool,
    /// That of the world that is loaded under this name now, if it is another one. The area is
    /// closed until its plots are exchanged.
    pub replaced_by: Option<u128>,
}

/// Where somebody is: equal as long as they stay in the same plot, or on roads of the same area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Here {
    /// In which area.
    pub area: AreaNo,
    /// Where in it, never [`Place::Outside`].
    pub place: Place,
}

impl AreaNo {
    /// The number itself. It goes up from area to area.
    pub const fn number(self) -> u32 {
        self.0
    }
}

/// This area already has the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameTaken(pub AreaNo);

/// Whose the plots in a world that has just come are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identified {
    /// Areas are closed until their plots are [exchanged](crate::store::Store::exchange).
    pub is_other: bool,
    /// These have kept the plots of another world, and nobody was told yet.
    pub kept: Vec<Arc<str>>,
}

impl Area {
    /// An open area with the original's default rules.
    pub fn new(name: impl Into<Arc<str>>, world: impl Into<Arc<str>>, plots: Plots) -> Self {
        Self {
            name: name.into(),
            world: world.into(),
            plots,
            rules: Arc::default(),
            locks: Locks::default(),
            clusters: Arc::default(),
            is_open: true,
            is_unsure: false,
            identity: None,
            before: None,
            is_gone: false,
            is_told: false,
            replaced_by: None,
        }
    }

    /// Whether its ground is the world's own. Then nothing changes it but what somebody asks for
    /// with blocks of their own.
    pub fn is_wild(&self) -> bool {
        self.rules.terrain == Terrain::All
    }

    /// Whether nothing brings back what its plots were like, as nobody knows it: they are only
    /// borders, and the setting `generator.restore_terrain` is off.
    pub fn keeps_ground(&self) -> bool {
        self.is_wild() && !self.rules.restores_terrain
    }

    /// Whether the generator of its world is asked what its untouched ground looks like.
    pub fn is_natural(&self) -> bool {
        match self.rules.terrain {
            Terrain::None => self.rules.is_augmented,
            Terrain::Ore | Terrain::Road => true,
            Terrain::All => self.rules.restores_terrain,
            Terrain::Kept => false,
        }
    }

    /// Whether it is one plot whose ground was there before it, and is kept in a file.
    pub fn is_single(&self) -> bool {
        self.rules.terrain == Terrain::Kept
    }

    /// Whether it lies in the world with this name.
    pub fn is_in(&self, world: &str) -> bool {
        self.world.eq_ignore_ascii_case(world)
    }

    /// What the same area of another world is called.
    pub fn name_in(&self, world: &str) -> String {
        let id = self.name.get(self.world.len()..).unwrap_or_default();
        format!("{world}{id}")
    }

    /// Whether there are plots or clusters in it.
    pub fn has_any(&self) -> bool {
        !self.plots.is_empty() || !self.clusters.is_empty()
    }

    /// Lets other rules hold. Of a single plot nobody knows then whether its ground is kept.
    pub fn follow(&mut self, rules: &Arc<Rules>) {
        let was_single = self.is_single();
        self.rules = Arc::clone(rules);
        self.is_unsure |= self.is_single() && !was_single;
    }

    /// Where the world ends, in blocks from its middle in each direction; `None`: nowhere. It lies
    /// behind the farthest plot somebody has claimed since the start. An area inside of a world
    /// has none: the world goes on around it.
    #[inline]
    pub fn border(&self) -> Option<i32> {
        if self.plots.grid().extent().is_some() {
            return None;
        }
        let more = i32::try_from(self.rules.border?).unwrap_or(i32::MAX);
        let [x, z] = self.plots.grid().cell();
        let cell = x.max(z);
        let reach = self.plots.reach().max(cell);
        Some(reach.saturating_add(more.saturating_mul(cell)))
    }
}

impl View {
    /// Puts in a new area. In a loaded world it counts only from the next [`View::load`] on.
    pub fn insert(&mut self, area: Area) -> Result<AreaNo, NameTaken> {
        if let Some((number, _)) = self.find(&area.name) {
            return Err(NameTaken(number));
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "nobody has that many areas"
        )]
        let number = AreaNo(self.areas.len() as u32);
        self.areas.push(Some(Arc::new(area)));
        Ok(number)
    }

    /// Takes an area out.
    pub fn remove(&mut self, area: AreaNo) {
        if let Some(entry) = self.areas.get_mut(area.0 as usize) {
            *entry = None;
        }
    }

    /// The area with this number.
    #[inline]
    pub fn area(&self, area: AreaNo) -> Option<&Area> {
        self.areas.get(area.0 as usize)?.as_deref()
    }

    /// The same to change it. Views that share it do not see the change.
    pub fn area_mut(&mut self, area: AreaNo) -> Option<&mut Area> {
        let area = self.areas.get_mut(area.0 as usize)?.as_mut()?;
        Some(Arc::make_mut(area))
    }

    /// All areas.
    pub fn areas(&self) -> impl Iterator<Item = (AreaNo, &Area)> {
        let all = (0..).map(AreaNo).zip(&self.areas);
        all.filter_map(|(number, area)| Some((number, area.as_deref()?)))
    }

    /// Whether no plot of its areas has changed since that moment. A look at each area.
    pub fn has_same_plots(&self, old: &Self) -> bool {
        self.areas().all(|(number, area)| {
            let old = old.area(number);
            old.map_or(area.plots.is_empty(), |old| area.plots.is_same(&old.plots))
        })
    }

    /// The flags other plugins have described.
    pub fn foreign(&self) -> &ForeignFlags {
        &self.foreign
    }

    /// The same to change them.
    pub fn foreign_mut(&mut self) -> &mut ForeignFlags {
        Arc::make_mut(&mut self.foreign)
    }

    /// The works that are not done yet.
    pub const fn works(&self) -> &Works {
        &self.works
    }

    /// The numbers of the payments for what is in this state. They are written in the same line as
    /// that, so after a crash each number says that its purpose has taken place.
    pub fn paid(&self) -> &BTreeSet<u64> {
        &self.paid
    }

    /// Notes that what a payment is for takes place with this change.
    pub fn note_payment(&mut self, number: u64) {
        Arc::make_mut(&mut self.paid).insert(number);
    }

    /// The list of payments knows by itself that this one is over.
    pub fn forget_payment(&mut self, number: u64) {
        if self.paid.contains(&number) {
            Arc::make_mut(&mut self.paid).remove(&number);
        }
    }

    /// The area with this full name; upper and lower case do not matter.
    pub fn find(&self, name: &str) -> Option<(AreaNo, &Area)> {
        let mut areas = self.areas();
        areas.find(|(_, area)| area.name.eq_ignore_ascii_case(name))
    }

    /// The world with this name is loaded: its areas count from now on.
    pub fn load(&mut self, key: WorldKey, name: &str) {
        self.unload(key.index);
        let here = self
            .areas()
            .filter(|(_, area)| area.world.eq_ignore_ascii_case(name));
        let areas: Arc<[AreaNo]> = here.map(|(number, _)| number).collect();
        if areas.is_empty() {
            return;
        }
        let index = key.index as usize;
        if index >= self.worlds.len() {
            self.worlds.resize(index + 1, None);
        }
        self.worlds[index] = Some(World { key, areas });
    }

    /// The world that has just come has this identity. Its open areas belong to it from now on,
    /// except those of another world whose rules say that a new one starts empty. What was done in
    /// another one is not done again here.
    pub fn identify(&mut self, key: WorldKey, identity: u128) -> Identified {
        let mut found = Identified::default();
        let mut others = Vec::new();
        for number in self.world(key).unwrap_or_default().to_vec() {
            let known = self.area(number).filter(|area| area.is_open);
            if known.is_none_or(|area| area.identity == Some(identity)) {
                continue;
            }
            let Some(area) = self.area_mut(number) else {
                continue;
            };
            if area.identity.is_some() && area.rules.new_world_starts_empty {
                (area.is_open, area.replaced_by) = (false, Some(identity));
                found.is_other = true;
                continue;
            }
            let other = area.identity.replace(identity);
            area.is_gone = false;
            if other.is_some() {
                others.push(Arc::clone(&area.name));
            }
            if other.is_some() && area.has_any() {
                area.before = other;
                if !area.is_told {
                    area.is_told = true;
                    found.kept.push(Arc::clone(&area.name));
                }
            }
        }
        self.end_settled(&others);
        found
    }

    /// The world has been put into another state on purpose and is still the same. What was done in the
    /// state before is not done again in this one.
    pub fn renewed(&mut self, world: &str) {
        let own = self.areas().filter(|(_, area)| area.is_in(world));
        let own: Vec<_> = own.map(|(_, area)| Arc::clone(&area.name)).collect();
        self.end_settled(&own);
    }

    /// Nothing waits any more for the ground of works in these areas that is done.
    fn end_settled(&mut self, areas: &[Arc<str>]) {
        let is_there = |work: &Work| work.places().any(|place| areas.contains(&place.area));
        let over = self.works().iter();
        let over = over.filter(|(_, work)| work.is_settled() && is_there(work));
        for number in over.map(|(number, _)| number).collect::<Vec<_>>() {
            self.end_work(number);
        }
    }

    /// Gives the areas of a copy of the `former` world the same plots and clusters if they have none.
    /// Answers with the names of the areas and of those they are copies of.
    pub fn copy(&mut self, former: &str, world: &str) -> Vec<(Arc<str>, Arc<str>)> {
        let own = self.areas().filter(|(_, area)| area.is_in(former));
        let own: Vec<_> = own.map(|(_, area)| area.clone()).collect();
        let mut copied = Vec::new();
        for from in own {
            let known = self.find(&from.name_in(world)).map(|(number, _)| number);
            let Some(area) = known.and_then(|number| self.area_mut(number)) else {
                continue;
            };
            if area.has_any() || !from.has_any() || area.plots.grid() != from.plots.grid() {
                continue;
            }
            area.plots = from.plots;
            area.clusters = from.clusters;
            area.is_unsure |= area.is_single();
            copied.push((Arc::clone(&area.name), from.name));
        }
        copied
    }

    /// The world with this index is not loaded any more. Its areas stay, without a world.
    pub fn unload(&mut self, index: u32) {
        let gone = self.worlds.get_mut(index as usize).and_then(Option::take);
        for &number in gone.iter().flat_map(|world| &*world.areas) {
            let waits = self
                .area(number)
                .is_some_and(|area| area.replaced_by.is_some());
            if let Some(area) = self.area_mut(number).filter(|_| waits) {
                (area.is_open, area.replaced_by) = (true, None);
            }
        }
    }

    /// The areas of a loaded world; `None` if it has none.
    #[inline]
    pub fn world(&self, key: WorldKey) -> Option<&[AreaNo]> {
        let world = self.worlds.get(key.index as usize)?.as_ref()?;
        (world.key == key).then_some(&*world.areas)
    }

    /// The loaded worlds that have areas.
    pub fn worlds(&self) -> impl Iterator<Item = WorldKey> {
        self.worlds.iter().flatten().map(|world| world.key)
    }

    /// The loaded world an area lies in.
    pub fn world_of(&self, area: AreaNo) -> Option<WorldKey> {
        let mut worlds = self.worlds.iter().flatten();
        worlds
            .find(|world| world.areas.contains(&area))
            .map(|world| world.key)
    }

    /// The areas of all loaded worlds.
    pub fn loaded(&self) -> impl Iterator<Item = (AreaNo, &Area)> {
        let worlds = self.worlds.iter().flatten();
        let numbers = worlds.flat_map(|world| world.areas.iter().copied());
        numbers.filter_map(|number| Some((number, self.area(number)?)))
    }

    /// Where a block is; `None` outside of all areas.
    #[inline]
    pub fn here(&self, world: WorldKey, at: BlockPos) -> Option<Here> {
        self.world(world)?.iter().find_map(|&area| {
            let (_, place) = self.area(area)?.plots.find(at.x, at.z)?;
            Some(Here { area, place })
        })
    }

    /// Whether two blocks of a world are [in the same place](Self::here).
    #[inline]
    pub fn is_same_place(&self, world: WorldKey, one: BlockPos, other: BlockPos) -> bool {
        for area in self.world(world).into_iter().flatten() {
            let Some(Area { plots, .. }) = self.area(*area) else {
                continue;
            };
            let grid = plots.grid();
            if grid.is_one_plot([one.x, one.z], [other.x, other.z]) {
                if grid.find(one.x, one.z).is_some() {
                    return true;
                }
                continue;
            }
            let place = |at: BlockPos| plots.find(at.x, at.z).map(|(_, place)| place);
            let (one, other) = (place(one), place(other));
            if one.is_some() || other.is_some() {
                return one == other;
            }
        }
        true
    }

    /// The plot somebody is in, with its area.
    pub fn plot(&self, here: Here) -> Option<(&Area, &Plot)> {
        let area = self.area(here.area)?;
        match here.place {
            Place::Plot(plot) => Some((area, area.plots.get(plot)?)),
            _ => None,
        }
    }

    /// All plots of a player, area by area.
    pub fn plots_of(&self, owner: u128) -> impl Iterator<Item = (AreaNo, &Plot)> {
        self.areas().flat_map(move |(number, area)| {
            let plots = area.plots.of(owner);
            plots.map(move |(_, plot)| (number, plot))
        })
    }

    /// Whether an area in a loaded world has a say in this action. If not, whoever hears of it
    /// need not listen.
    pub fn asks(&self, action: Action) -> bool {
        let rule = rule::of(action);
        !rule.is_free() && self.loaded().any(|(_, area)| rule.is_used(&area.rules))
    }

    /// What the areas of loaded worlds want to hear of besides.
    pub fn needs(&self) -> Needs {
        self.loaded()
            .map(|(_, area)| Needs::of(area))
            .fold(Needs::default(), Needs::and)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::PlotId;
    use crate::grid::{Grid, Limits};

    const KEY: WorldKey = WorldKey {
        index: 2,
        generation: 1,
    };

    fn plots(from: i32, to: i32) -> Plots {
        let limits = Limits {
            min: PlotId::new(from, from),
            max: PlotId::new(to, to),
        };
        Plots::new(Grid::new(10, 4, Some(limits)).unwrap())
    }

    #[test]
    fn areas_count_only_in_the_loaded_world() {
        let mut view = View::default();
        let one = view.insert(Area::new("w:one", "w", plots(1, 2))).unwrap();
        let two = view.insert(Area::new("w:two", "w", plots(5, 6))).unwrap();
        let again = view.insert(Area::new("W:ONE", "w", plots(1, 2)));
        assert_eq!(again.unwrap_err(), NameTaken(one));
        let at = |x| BlockPos::new(x, 64, x);
        assert!(view.here(KEY, at(5)).is_none() && !view.asks(Action::Break));
        view.load(KEY, "w");
        assert_eq!(view.here(KEY, at(5)).map(|here| here.area), Some(one));
        assert_eq!(view.here(KEY, at(60)).map(|here| here.area), Some(two));
        assert_eq!(view.here(KEY, at(40)), None);
        assert!(view.asks(Action::Break) && !view.asks(Action::CrossTripwire));
        let next = WorldKey {
            generation: 2,
            ..KEY
        };
        assert_eq!(view.here(next, at(5)), None);
        view.remove(one);
        assert_eq!(view.here(KEY, at(5)), None);
        view.unload(KEY.index);
        assert!(!view.asks(Action::Break) && view.find("w:TWO").is_some());
    }
}
