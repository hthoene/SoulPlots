//! Works in a simulated world, against the ground as the plots and what players have built say it
//! has to be.

use std::collections::HashMap;
use std::sync::Arc;

use souledit_core::common::nbt::{Compound, EncodedCompound};
use souledit_core::common::section::SectionContent;
use souledit_core::common::state::StateId;
use souledit_core::common::tables::Tables;
use souledit_core::op::ColumnOperation as _;
use souledit_core::sim::{SimClock, SimWorld};
use souledit_core::world::{Entity, WorldAccess as _};
use soulkit::pos::{BlockPos, ChunkPos};
use soulkit::testing::Rng;

use super::*;
use crate::blank::{Blank, tables};
use crate::flag::{self, Reading, Value};
use crate::grid::{Grid, Limits, PlotId, Side};
use crate::plot::Plot;
use crate::set::Plots;
use crate::settings::AreaSettings;
use crate::view::{Area, AreaNo, Rules, Terrain, View, WorkNo};

/// Heights of the world in sections, and of its floor.
const SECTIONS: std::ops::RangeInclusive<i32> = 0..=1;
const FLOOR: i32 = 10;
/// The ids that are looked at, on each axis from 0.
const IDS: i32 = 3;

struct Ground {
    tables: Tables,
    blank: Arc<Blank>,
    world: SimWorld,
    view: View,
    area: AreaNo,
    /// What players have placed.
    built: HashMap<BlockPos, StateId>,
    /// The ids that are used, on each axis from 0.
    ids: i32,
}

fn id(x: i32, z: i32) -> PlotId {
    PlotId::new(x, z)
}

/// The corner of the blocks that are looked at.
fn edges(grid: &Grid) -> [i32; 2] {
    [
        grid.whole_cell(id(0, 0)).min[0] - 3,
        grid.whole_cell(id(IDS - 1, IDS - 1)).max[0] + 3,
    ]
}

impl Ground {
    fn new(size: u32, road: u32) -> Self {
        let tables = tables();
        let mut settings = AreaSettings::default();
        settings.plot.size = size;
        settings.road.width = road;
        settings.plot.height = FLOOR;
        settings.wall.height = FLOOR;
        settings.road.height = FLOOR;
        settings.world.min_gen_height = 0;
        settings.world.max_gen_height = 20;
        let blank = Arc::new(Blank::new("a", &settings, &tables).unwrap());
        let mut world = SimWorld::new(SECTIONS, StateId::new(0).unwrap(), SimClock::default());
        let [low, high] = edges(blank.grid()).map(|at| at >> 4);
        for (x, z) in (low..=high).flat_map(|x| (low..=high).map(move |z| (x, z))) {
            let chunk = ChunkPos::new(x, z);
            let mut new: Vec<_> = SECTIONS.map(SectionContent::keep).collect();
            for section in &mut new {
                let all = &souledit_core::common::section::BlockSet::FULL;
                blank.fill(chunk.section(section.y), all, section);
                section.biomes_mut().fill(blank.biome());
            }
            world.write(chunk, &new).unwrap();
        }
        let mut view = View::default();
        let grid = Grid::new(size, road, None).unwrap();
        let area = view.insert(Area::new("a", "a", Plots::new(grid))).unwrap();
        Self {
            tables,
            blank,
            world,
            view,
            area,
            built: HashMap::new(),
            ids: IDS,
        }
    }

    /// The first ids of it as an area in a world that is andesite everywhere.
    fn partial(size: u32, road: u32) -> Self {
        let mut ground = Self::new(size, road);
        let around = ground.state("andesite");
        ground.each_of(|world, at| world.set_state(at, around));
        ground.ids = IDS - 1;
        let limits = Limits {
            min: id(0, 0),
            max: id(IDS - 2, IDS - 2),
        };
        let grid = Grid::new(size, road, Some(limits)).unwrap();
        ground.view.remove(ground.area);
        let area = Area::new("w:a", "w", Plots::new(grid));
        ground.area = ground.view.insert(area).unwrap();
        ground
    }

    fn each_of(&mut self, mut change: impl FnMut(&mut SimWorld, BlockPos)) {
        let mut all = Vec::new();
        self.each(|at| all.push(at));
        for at in all {
            change(&mut self.world, at);
        }
    }

    fn state(&self, name: &str) -> StateId {
        self.tables.states.parse(name).unwrap()
    }

    fn name(&self, at: BlockPos) -> String {
        let state = souledit_core::world::OldWorld::state(&self.world, at).unwrap();
        let text = self.tables.states.text(state).to_string();
        text.trim_start_matches("minecraft:").to_owned()
    }

    fn plots(&self) -> &Plots {
        &self.view.area(self.area).unwrap().plots
    }

    fn build(&mut self, at: BlockPos, name: &str) {
        let state = self.state(name);
        self.world.set_state(at, state);
        self.built.insert(at, state);
    }

    fn job(&self, work: WorkNo) -> Job {
        let area = self.view.area(self.area).unwrap();
        let sign = |plot: &Plot| {
            let owner = plot.owners().next().unwrap_or_default();
            [
                plot.id().to_string(),
                owner.to_string(),
                String::new(),
                String::new(),
            ]
        };
        let with = Materials {
            blank: &self.blank,
            tables: &self.tables,
            continues_walls: true,
            sign: &sign,
        };
        self.view
            .works()
            .get(work)
            .unwrap()
            .job(area, &with)
            .unwrap()
    }

    /// Does the first chunks of a job, in any order, and answers whether these were all.
    fn go(&mut self, work: WorkNo, most: usize, random: &mut Rng) -> bool {
        let mut job = self.job(work);
        if let Some(beings) = &mut job.beings {
            beings.found(self.world.all_entities().clone());
            for being in beings.removed().unwrap() {
                self.world.remove_entity(&being).unwrap();
            }
        }
        let bounds = job.blocks.bounds();
        let before = self.world.clone();
        let [low, high] = [bounds.min(), bounds.max()].map(|at| at.section().chunk());
        let all = (low.x..=high.x).flat_map(|x| (low.z..=high.z).map(move |z| (x, z)));
        let all = all.map(|(x, z)| ChunkPos::new(x, z));
        let mut chunks = job.blocks.chunks().unwrap_or_else(|| all.collect());
        let count = chunks.len();
        for _ in 0..count.min(most) {
            let chunk =
                chunks.swap_remove(random.below(u32::try_from(chunks.len()).unwrap()) as usize);
            let heights = bounds.min().section().y.max(0)..=bounds.max().section().y.min(1);
            let mut new: Vec<_> = heights.map(SectionContent::keep).collect();
            job.blocks.compute(chunk, &before, &mut new);
            self.world.write(chunk, &new).unwrap();
        }
        most >= count
    }

    /// Everything that is looked at: blocks, biomes and the data of signs.
    fn content(&self) -> Vec<(BlockPos, StateId, u16, Option<EncodedCompound>)> {
        let mut all = Vec::new();
        self.each(|at| {
            let old = souledit_core::world::OldWorld::section(&self.world, at.section()).unwrap();
            let data = old.block_entities.iter().find(|e| e.block == at.index());
            all.push((
                at,
                old.blocks.get(at.index()),
                old.biomes.as_ref().unwrap().get(at.index()).get(),
                data.map(|e| e.data.clone()),
            ));
        });
        all
    }

    fn each(&self, mut look: impl FnMut(BlockPos)) {
        let [low, high] = edges(self.blank.grid());
        for y in 0..=20 {
            for x in low..=high {
                (low..=high).for_each(|z| look(BlockPos::new(x, y, z)));
            }
        }
    }

    /// Does a work, stopped and begun again once, and compares it with doing it in one go.
    fn finish(&mut self, work: WorkNo, random: &mut Rng) {
        let before = self.world.clone();
        assert!(self.go(work, usize::MAX, random));
        let whole = self.content();
        self.world = before;
        for round in 0.. {
            if self.go(work, round, random) {
                break;
            }
        }
        assert!(self.content() == whole, "a repeated work ends differently");
        self.view.end_work(work).unwrap();
        self.check();
    }

    /// The ground as it has to be, block by block, without anything of `site`.
    fn check(&self) {
        let plots = self.plots();
        let is_plot = |x: i32, z: i32| {
            plots
                .find(x, z)
                .is_some_and(|(_, place)| matches!(place, crate::set::Place::Plot(_)))
        };
        let grid = *self.blank.grid();
        let names = ["bedrock", "stone", "grass_block", "air", "stone_slab"];
        let [bedrock, stone, grass, air, slab] = names.map(|name| self.state(name));
        let [quartz, claimed] = ["quartz_block", "sandstone_slab"].map(|name| self.state(name));
        let sign = self.state("oak_wall_sign");
        let signs: Vec<_> = plots
            .iter()
            .map(|(_, plot)| self.blank.sign_place(plot.id()))
            .collect();
        self.each(|at| {
            // A plot nobody owns is a plot as well.
            let is_ground = |x, z| {
                is_plot(x, z) || matches!(grid.find(x, z), Some((_, crate::grid::Part::Plot)))
            };
            let around = |near: &dyn Fn(i32, i32) -> bool| {
                (-1..=1).any(|x| (-1..=1).any(|z| near(at.x + x, at.z + z)))
            };
            let below = |filling, surface| match at.y {
                0 => bedrock,
                1..FLOOR => filling,
                FLOOR => surface,
                _ => air,
            };
            let expected = if plots.find(at.x, at.z).is_none() {
                self.state("andesite")
            } else if is_ground(at.x, at.z) {
                self.built
                    .get(&at)
                    .copied()
                    .unwrap_or_else(|| below(stone, grass))
            } else if self.blank.sign().is_some() && signs.contains(&at) {
                sign
            } else if around(&is_ground) {
                match at.y {
                    0 => bedrock,
                    1..=FLOOR => stone,
                    11 if around(&is_plot) => claimed,
                    11 => slab,
                    _ => air,
                }
            } else {
                below(quartz, quartz)
            };
            let found = souledit_core::world::OldWorld::state(&self.world, at).unwrap();
            let text = |state| self.tables.states.text(state).to_string();
            assert!(
                found == expected,
                "{at:?}: {} instead of {} with a road of {}",
                text(found),
                text(expected),
                grid.road()
            );
        });
    }

    /// Forgets what was built where a plot was cleared or a road is again.
    fn forget(&mut self, is_gone: impl Fn(&Self, BlockPos) -> bool) {
        let mut built = std::mem::take(&mut self.built);
        built.retain(|at, _| !is_gone(self, *at));
        self.built = built;
    }
}

#[test]
fn works_leave_the_ground_the_plots_ask_for() {
    let mut random = Rng::new(120);
    for road in [0, 1, 2, 3, 6, 7] {
        for size in [4, 11] {
            let mut ground = Ground::new(size, road);
            for _ in 0..12 {
                step(&mut ground, &mut random);
            }
        }
    }
}

#[test]
fn an_area_in_a_world_changes_nothing_around_it() {
    let mut random = Rng::new(7);
    for road in [0, 1, 2, 3, 7] {
        let mut ground = Ground::partial(5, road);
        let make = |ground: &mut Ground, random: &mut Rng| {
            let work = ground.view.make_ground(ground.area, None).unwrap();
            let locks = &ground.view.area(ground.area).unwrap().locks;
            assert_eq!(locks.by(id(1, 1)), Some(work));
            ground.forget(|_, _| true);
            ground.finish(work, random);
        };
        make(&mut ground, &mut random);
        for _ in 0..12 {
            step(&mut ground, &mut random);
        }
        // Owners and joined plots stay, what is built goes.
        make(&mut ground, &mut random);
    }
}

#[test]
fn ground_of_the_world_stays_as_it_is() {
    let mut random = Rng::new(3);
    let mut ground = Ground::partial(5, 7);
    let area = ground.area;
    let rules = Rules {
        terrain: Terrain::All,
        ..Rules::default()
    };
    ground.view.area_mut(area).unwrap().rules = rules.into();
    let before = ground.content();
    let ids = [id(0, 0), id(1, 0)];
    for id in ids {
        let plots = &mut ground.view.area_mut(area).unwrap().plots;
        plots.insert(Plot::new(id, 7, 0)).unwrap();
    }
    let plot = ground.plots().at(ids[0]).unwrap();
    assert_eq!(ground.view.make_ground(area, None), Err(WorkError::Wild));
    let clear = ground.view.clone().clear(area, plot, None);
    assert_eq!(clear, Err(WorkError::Wild));
    let works = [
        ground.view.frame(area, &ids, None),
        ground.view.merge(area, &[(ids[0], Side::East)], true, None),
    ];
    for work in works {
        assert!(ground.go(work.unwrap(), usize::MAX, &mut random));
        ground.view.end_work(work.unwrap());
    }
    let plot = ground.plots().at(ids[0]).unwrap();
    let work = ground.view.delete(area, plot, None).unwrap();
    assert!(ground.go(work, usize::MAX, &mut random));
    assert_eq!(ground.content(), before);
}

fn step(ground: &mut Ground, random: &mut Rng) {
    let area = ground.area;
    let [low, high] = edges(ground.blank.grid());
    for _ in 0..60 {
        let at = [low, 9, low].map(|from| from);
        let wide = (high - low + 1).cast_unsigned();
        let [x, z] = [0; 2].map(|_: i32| random.below(wide).cast_signed());
        let at = BlockPos::new(at[0] + x, 1 + random.below(18).cast_signed(), at[2] + z);
        let place = ground.plots().find(at.x, at.z);
        if place.is_some_and(|(_, place)| matches!(place, crate::set::Place::Plot(_))) {
            ground.build(at, "andesite");
        }
    }
    let ids = ground.ids.cast_unsigned();
    let [x, z] = [0; 2].map(|_: i32| random.below(ids).cast_signed());
    let id = id(x, z);
    let Some(plot) = ground.plots().at(id) else {
        let plots = &mut ground.view.area_mut(area).unwrap().plots;
        plots.insert(Plot::new(id, 7, 0)).unwrap();
        let work = ground.view.frame(area, &[id], None).unwrap();
        ground.finish(work, random);
        return;
    };
    let was = ground.plots().get(plot).unwrap().clone();
    let grid = *ground.blank.grid();
    let is_of = move |plots: &Plots, at: BlockPos| {
        plots
            .find(at.x, at.z)
            .is_some_and(|(id, _)| was.lot(id).is_some())
    };
    let work = match random.below(8) {
        0..=3 => {
            let side = Side::ALL[random.below(4) as usize];
            match ground.view.clone().merge(area, &[(id, side)], true, None) {
                Ok(_) => ground.view.merge(area, &[(id, side)], true, None),
                Err(_) => return,
            }
        }
        4 => {
            ground.forget(|ground, at| is_of(ground.plots(), at));
            ground.view.clear(area, plot, None)
        }
        5 => {
            ground.forget(|ground, at| is_of(ground.plots(), at));
            ground.view.delete(area, plot, None)
        }
        kind => {
            let is_road = move |_: &Ground, at: BlockPos| {
                !matches!(grid.find(at.x, at.z), Some((_, crate::grid::Part::Plot)))
            };
            ground.forget(|ground, at| is_of(ground.plots(), at) && is_road(ground, at));
            if kind == 6 {
                ground.view.unlink(area, plot, true, None)
            } else {
                ground.view.release(area, plot, None)
            }
        }
    };
    ground.finish(work.unwrap(), random);
}

#[test]
fn components_are_where_players_expect_them() {
    let mut random = Rng::new(1);
    let mut ground = Ground::new(5, 7);
    let area = ground.area;
    for x in 0..2 {
        let plots = &mut ground.view.area_mut(area).unwrap().plots;
        plots.insert(Plot::new(id(x, 0), 7, 0)).unwrap();
    }
    let work = ground
        .view
        .merge(area, &[(id(0, 0), Side::East)], true, None);
    assert!(ground.go(work.unwrap(), usize::MAX, &mut random));
    ground.view.end_work(work.unwrap());
    let plot = ground.plots().at(id(0, 0)).unwrap();
    let start = (ground.world.clone(), ground.view.clone());
    let columns = 5 * (5 + 7 + 5);
    let outline = 2 * (5 + 17) - 4;
    let wall = 2 * (5 + 17) + 4;
    for (component, count) in [
        (Component::Main, columns * 9),
        (Component::Floor, columns),
        (Component::Air, columns * 21),
        (Component::All, columns * 31),
        (Component::Middle, 1),
        // Up to the highest generated layer, which is a lid.
        (Component::Outline, outline * 10 + columns),
        (Component::Wall, wall * 10),
        (Component::Border, wall),
    ] {
        (ground.world, ground.view) = start.clone();
        let blocks = ("andesite", 1);
        let work = ground
            .view
            .set_component(area, plot, component, blocks, None);
        assert!(ground.go(work.unwrap(), usize::MAX, &mut random));
        let andesite = ground.state("andesite");
        let [low, high] = edges(ground.blank.grid());
        let mut found = 0;
        for y in 0..32 {
            for (x, z) in (low..=high).flat_map(|x| (low..=high).map(move |z| (x, z))) {
                let at = BlockPos::new(x, y, z);
                let state = souledit_core::world::OldWorld::state(&ground.world, at);
                found += i32::from(state == Some(andesite));
            }
        }
        assert_eq!(found, count, "{component}");
    }
    let middle = ground.blank.grid().plot(id(0, 0)).min;
    let at = BlockPos::new(middle[0] + 8, FLOOR, middle[1] + 2);
    (ground.world, ground.view) = start.clone();
    let work = ground
        .view
        .set_component(area, plot, Component::Middle, ("andesite", 1), None);
    ground.go(work.unwrap(), usize::MAX, &mut random);
    assert_eq!(ground.name(at), "andesite");

    (ground.world, ground.view) = start;
    let work = ground.view.set_biome(area, plot, "plains", None).unwrap();
    ground.go(work, usize::MAX, &mut random);
    let content = ground.content();
    let plains = content
        .iter()
        .filter(|(_, _, biome, _)| *biome == 0)
        .count();
    assert_eq!(plains, 5 * 17 * 21);
}

#[test]
fn new_walls_continue_those_beside_them() {
    let mut random = Rng::new(2);
    let mut ground = Ground::new(5, 7);
    let area = ground.area;
    for x in 0..2 {
        let plots = &mut ground.view.area_mut(area).unwrap().plots;
        plots.insert(Plot::new(id(x, 0), 7, 0)).unwrap();
    }
    let plot = ground.plots().at(id(0, 0)).unwrap();
    let work = ground
        .view
        .set_component(area, plot, Component::Wall, ("andesite", 1), None);
    ground.finish_any(work.unwrap(), &mut random);
    let work = ground
        .view
        .merge(area, &[(id(0, 0), Side::East)], true, None);
    let work = work.unwrap();
    // Stopped in the middle and done again.
    ground.go(work, 1, &mut random);
    ground.finish_any(work, &mut random);
    let plan = ground.blank.grid().plot(id(0, 0));
    let wall = |ground: &Ground, x| ground.name(BlockPos::new(x, FLOOR, plan.min[1] - 1));
    let names: Vec<_> = (1..=7).map(|by| wall(&ground, plan.max[0] + by)).collect();
    assert_eq!(names[..3], ["andesite"; 3]);
    assert_eq!(names[5..], ["stone"; 2]);
}

impl Ground {
    fn finish_any(&mut self, work: WorkNo, random: &mut Rng) {
        assert!(self.go(work, usize::MAX, random));
        self.view.end_work(work).unwrap();
    }
}

#[test]
fn beings_go_with_the_ground_they_stand_on() {
    let mut random = Rng::new(3);
    let mut ground = Ground::new(5, 7);
    let area = ground.area;
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    plots.insert(Plot::new(id(0, 0), 7, 0)).unwrap();
    let plot = ground.plots().at(id(0, 0)).unwrap();
    let plan = ground.blank.grid().plot(id(0, 0));
    let being = |uuid: u128, x: i32| Entity {
        uuid,
        pos: [f64::from(x) + 0.5, 11.0, f64::from(plan.min[1]) + 0.5],
        data: EncodedCompound::new(&Compound::new()).unwrap(),
    };
    let outside = plan.min[0] - 1;
    *ground.world.all_entities() = vec![being(1, plan.min[0]), being(2, outside)];
    let work = ground.view.clear(area, plot, None).unwrap();
    ground.finish(work, &mut random);
    let left: Vec<_> = ground.world.all_entities().iter().map(|e| e.uuid).collect();
    assert_eq!(left, [2]);
}

#[test]
fn a_plot_has_one_work_at_a_time() {
    let mut ground = Ground::new(5, 7);
    let (area, view) = (ground.area, &mut ground.view);
    for x in 0..3 {
        let plots = &mut view.area_mut(area).unwrap().plots;
        plots.insert(Plot::new(id(x, 0), 7, 0)).unwrap();
    }
    let number = |view: &View, x| view.area(area).unwrap().plots.at(id(x, 0)).unwrap();
    let plots = &mut view.area_mut(area).unwrap().plots;
    let first = plots.at(id(0, 0)).unwrap();
    let done = Value::parse(flag::DONE.kind(), "1", &Reading::default()).unwrap();
    let _ = plots.change(first, |plot| plot.flags.set(flag::DONE, done));
    let work = view
        .merge(area, &[(id(0, 0), Side::East)], true, Some(9))
        .unwrap();
    let plot = number(view, 0);
    assert_eq!(plot, number(view, 1));
    assert_eq!(view.clear(area, plot, None), Err(WorkError::Busy(work)));
    let next = view
        .clone()
        .merge(area, &[(id(1, 0), Side::East)], true, None);
    assert_eq!(next, Err(WorkError::Busy(work)));
    let other = number(view, 2);
    let second = view.delete(area, other, None).unwrap();
    assert_eq!(
        view.frame(area, &[id(2, 0)], None),
        Err(WorkError::Busy(second))
    );

    // As after a start of the server.
    let texts: Vec<_> = view
        .works()
        .iter()
        .map(|(no, work)| (no, work.write().unwrap()))
        .collect();
    let mut again = view.clone();
    for (no, _) in &texts {
        again.end_work(*no).unwrap();
    }
    assert!(again.area(area).unwrap().locks.is_empty());
    for (no, text) in &texts {
        let read = Work::read(text).unwrap();
        assert_eq!(&read, &**view.works().get(*no).unwrap());
        again.restore_work(*no, read).unwrap();
    }
    assert_eq!(again.clear(area, plot, None), Err(WorkError::Busy(work)));
    again.end_work(work).unwrap();
    let third = again.clear(area, plot, None).unwrap();
    assert!(third > second);
    let plot = again.area(area).unwrap().plots.get(plot).unwrap();
    assert!(!plot.flags.has(flag::DONE));
}

#[test]
fn a_done_work_is_noted_until_its_chunks_are_saved() {
    let mut random = Rng::new(4);
    let mut ground = Ground::new(40, 7);
    let area = ground.area;
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    plots.insert(Plot::new(id(0, 0), 7, 0)).unwrap();
    let plot = ground.plots().at(id(0, 0)).unwrap();
    let min = ground.blank.grid().plot(id(0, 0)).min;
    let places = [0, 36].map(|by| BlockPos::new(min[0] + by, 15, min[1] + 1));
    let andesite = ground.state("andesite");
    ground.world.set_state(places[0], andesite);
    ground.world.set_state(places[1], andesite);
    let before = ground.world.clone();
    let work = ground.view.clear(area, plot, None).unwrap();
    assert!(ground.go(work, usize::MAX, &mut random));
    let chunks = places.map(|at| [at.x >> 4, at.z >> 4]);
    ground.view.settle_work(work, chunks.into());
    assert!(ground.view.area(area).unwrap().locks.is_empty());
    let saved = |ground: &mut Ground, chunk, is_settled| {
        ground
            .view
            .chunks_saved("a", &[chunk].into(), |_| is_settled);
    };
    saved(&mut ground, chunks[0], false);
    saved(&mut ground, [99, 99], true);
    assert_eq!(
        ground.view.works().get(work).unwrap().unsaved,
        Some(chunks.into())
    );
    saved(&mut ground, chunks[0], true);

    // The server crashes: the first chunk was saved with what a player has built since.
    let text = ground.view.works().get(work).unwrap().write().unwrap();
    ground.world = before;
    ground.view.end_work(work);
    ground
        .view
        .restore_work(work, Work::read(&text).unwrap())
        .unwrap();
    assert!(!ground.view.area(area).unwrap().locks.is_empty());
    assert!(ground.go(work, usize::MAX, &mut random));
    assert_eq!(places.map(|at| ground.name(at)), ["andesite", "air"]);
    ground.view.settle_work(work, [chunks[1]].into());
    saved(&mut ground, chunks[1], true);
    assert_eq!(ground.view.works().iter().count(), 0);
}

#[test]
fn records_keep_every_order() {
    for order in [
        Order::Clear,
        Order::Delete,
        Order::Merge,
        Order::Unlink,
        Order::Release,
        Order::Frame,
        Order::Signs,
        Order::Set {
            component: Component::Border,
            blocks: "stone:5,andesite".into(),
            seed: u64::MAX,
        },
        Order::Biome("minecraft:plains".into()),
    ] {
        let work = Work {
            area: "w:a".into(),
            order,
            lots: vec![
                (id(-1, 2), crate::grid::Joins(0x12)),
                (id(0, 2), crate::grid::Joins(0)),
            ],
            signs: vec![id(-1, 2)],
            by: Some(1),
            unsaved: Some([[1, -2], [3, 4]].into()),
        };
        let text = work.write().unwrap();
        assert_eq!(Work::read(&text).unwrap(), work, "{text}");
    }
    assert!(Work::read(r#"{"area":"a","order":"dig","lots":{}}"#).is_err());
}

#[test]
fn what_unlinking_destroys_is_counted() {
    let mut random = Rng::new(5);
    for road in [1, 2, 3, 7] {
        let mut ground = Ground::new(5, road);
        let area = ground.area;
        for x in 0..2 {
            let plots = &mut ground.view.area_mut(area).unwrap().plots;
            plots.insert(Plot::new(id(x, 0), 7, 0)).unwrap();
        }
        let joins = [(id(0, 0), Side::East)];
        let work = ground.view.merge(area, &joins, true, None).unwrap();
        ground.finish_any(work, &mut random);
        let plan = ground.blank.grid().plot(id(0, 0));
        let [x, z] = [plan.max[0] + 1, plan.min[1]];
        let at = |x, y| BlockPos::new(x, y, z);
        // Two on the former road, one in its ground; a hole and one beside do not count.
        ground.build(at(x, FLOOR + 1), "andesite");
        ground.build(at(x, FLOOR + 9), "andesite");
        ground.build(at(x, 3), "andesite");
        ground.build(at(x, 4), "air");
        ground.build(at(x - 1, FLOOR + 1), "andesite");
        let place = ground.view.area(area).unwrap();
        let with = Materials {
            blank: &ground.blank,
            tables: &ground.tables,
            continues_walls: true,
            sign: &|_| SignText::default(),
        };
        let plot = place.plots.at(id(0, 0)).unwrap();
        let (losses, count) = Losses::new(place, place.plots.get(plot).unwrap(), &with);
        for chunk in losses.chunks().unwrap() {
            let mut new: Vec<_> = SECTIONS.map(SectionContent::keep).collect();
            losses.compute(chunk, &ground.world, &mut new);
        }
        let count = count.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(count, 3, "a road of {road}");
    }
}
