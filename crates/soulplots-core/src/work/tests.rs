//! Works in a simulated world, against the ground as the plots and what players have built say it
//! has to be.

mod foreign;
mod measuring;
mod schematics;
mod single;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use souledit_core::clipboard::Clipboard;
use souledit_core::common::biome::BiomeId;
use souledit_core::common::nbt::{Compound, EncodedCompound, Tag};
use souledit_core::common::section::{BlockEntity, SectionContent};
use souledit_core::common::state::StateId;
use souledit_core::common::tables::Tables;
use souledit_core::common::testing::side_by_side;
use souledit_core::engine::{End, Recorder as _, Summary};
use souledit_core::op::ColumnOperation as _;
use souledit_core::sim::{SimClock, SimWorld};
use souledit_core::world::{Entity, WorldAccess as _};
use soulkit::palette::Style;
use soulkit::pos::{BlockPos, ChunkPos};
use soulkit::testing::Rng;

use super::*;
use crate::blank::{Base, Blank, tables};
use crate::flag::{self, Reading, Value};
use crate::grid::{Grid, Limits, Plan, PlotId, Side};
use crate::original::Originals;
use crate::plot::Plot;
use crate::set::Plots;
use crate::settings::{AreaKind, AreaSettings};
use crate::view::{Area, AreaNo, Rules, Terrain, View, WorkNo};

/// Heights of the world in sections, and of its floor.
const SECTIONS: std::ops::RangeInclusive<i32> = 0..=1;
const FLOOR: i32 = 10;
/// The ids that are looked at, on each axis from 0.
const IDS: i32 = 3;

struct Ground {
    tables: Tables,
    settings: AreaSettings,
    blank: Arc<Blank>,
    world: SimWorld,
    view: View,
    area: AreaNo,
    /// What players have placed.
    built: HashMap<BlockPos, StateId>,
    /// The ids that are used, on each axis from 0.
    ids: i32,
    /// Where ground is written down.
    folder: PathBuf,
    /// What is put on plots.
    schematic: Option<(Arc<Clipboard>, Base)>,
}

impl Drop for Ground {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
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

fn added(world: &mut SimWorld, beings: &[Entity]) {
    for is_added in world.add_entities(beings) {
        is_added.unwrap();
    }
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
            let mut new: Vec<_> = SECTIONS.map(with_biomes).collect();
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
            settings,
            blank,
            world,
            view,
            area,
            built: HashMap::new(),
            ids: IDS,
            schematic: None,
            folder: {
                static COUNT: AtomicU32 = AtomicU32::new(0);
                let number = (std::process::id(), COUNT.fetch_add(1, Relaxed));
                std::env::temp_dir().join(format!("soulplots-work-{}-{}", number.0, number.1))
            },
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

    /// A single plot of these sides in such a world, with things of the world on it. Its ground is
    /// not written down yet.
    fn single(sides: [u32; 2], random: &mut Rng) -> Self {
        let mut ground = Self::new(sides[0].max(sides[1]), 0);
        let around = ground.state("andesite");
        ground.each_of(|world, at| world.set_state(at, around));
        ground.settings.generator.r#type = AreaKind::Single;
        ground.settings.road.width = 0;
        let offset = &mut ground.settings.road.offset;
        (offset.x, offset.z) = (-5, -5);
        [ground.settings.plot.size, ground.settings.plot.depth] = sides;
        let blank = Blank::new("w:a", &ground.settings, &ground.tables).unwrap();
        ground.view.remove(ground.area);
        let mut area = Area::new("w:a", "w", Plots::new(*blank.grid()));
        area.follow(&Arc::new(Rules {
            terrain: Terrain::Kept,
            ..Rules::default()
        }));
        ground.area = ground.view.insert(area).unwrap();
        ground.blank = Arc::new(blank);
        ground.furnish(id(1, 1), random);
        ground
    }

    fn originals(&self) -> Originals {
        Originals::of(&self.folder)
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

    fn materials<R>(&self, with: impl FnOnce(&Materials<'_>) -> R) -> R {
        let sign = |plot: &Plot| {
            let owner = plot.owners().next().unwrap_or_default();
            let line = |text: String| SignLine::new(&text, Style::NONE, "", Style::NONE);
            let (id, owner) = (line(plot.id().to_string()), line(owner.to_string()));
            [id, owner, SignLine::default(), SignLine::default()]
        };
        with(&Materials {
            blank: &self.blank,
            tables: &self.tables,
            continues_walls: true,
            sign: &sign,
            schematic: self.schematic.clone(),
            original: Kept::open(&self.originals().path("w:a"), &self.tables)
                .ok()
                .map(|kept| (Arc::new(kept), 77)),
        })
    }

    fn kept(&self, which: Which) -> PathBuf {
        self.folder.join(format!("{which:?}"))
    }

    /// The jobs of a work: at one place, or at two.
    fn jobs(&self, work: WorkNo) -> Vec<Job> {
        let area = self.view.area(self.area).unwrap();
        let work = self.view.works().get(work).unwrap();
        let open = |which| Kept::open(&Keeper::path(&self.kept(which)), &self.tables).map(Arc::new);
        let job = |which| self.materials(|with| work.job(which, area, with, &open).unwrap());
        [Which::Here, Which::Goal]
            .into_iter()
            .filter_map(job)
            .collect()
    }

    /// Writes down what a work needs. It reads chunk by chunk, and changes nothing.
    fn prepare(&mut self, work: WorkNo) {
        for which in [Which::Here, Which::Goal] {
            let _ = std::fs::remove_dir_all(self.kept(which));
            let area = self.view.area(self.area).unwrap();
            let mut writes = None;
            let job = self.materials(|with| {
                let work = self.view.works().get(work).unwrap();
                let job = work.saving(which, area, with, |ground| {
                    let keeper = Keeper::new(&self.kept(which), ground, &self.tables)?;
                    writes = Some(keeper.clone());
                    Ok(keeper)
                });
                job.unwrap()
            });
            let Some((mut job, mut keeper)) = job.zip(writes) else {
                continue;
            };
            let beings = job.beings.as_mut().unwrap();
            beings.found(self.world.all_entities().clone());
            assert_eq!(beings.removed().unwrap().len(), 0);
            for chunk in job.blocks.chunks().unwrap() {
                let mut new: Vec<_> = SECTIONS.map(with_biomes).collect();
                job.blocks.compute(chunk, &self.world, &mut new);
                let is_kept = new
                    .iter()
                    .all(|new| new.blocks.as_uniform() == Some(StateId::KEEP));
                assert!(is_kept && job.blocks.failure().is_none());
            }
            let summary = Summary {
                end: End::Done,
                changed: 0,
                entities: 0,
                left_out: 0,
                not_loaded: 0,
                unpaid: Vec::new(),
                took_ns: 0,
            };
            keeper.finish(&summary, &[]).unwrap();
        }
        self.view.prepared_work(work);
    }

    /// Does the first chunks of a work, in any order, and answers whether these were all.
    fn go(&mut self, work: WorkNo, most: usize, random: &mut Rng) -> bool {
        if !self.view.works().get(work).unwrap().is_prepared {
            self.prepare(work);
        }
        let mut left = most;
        for mut job in self.jobs(work) {
            let Some(rest) = self.go_job(&mut job, left, random) else {
                return false;
            };
            left = rest;
        }
        true
    }

    /// How many chunks it could have done more; `None` if it was cut off.
    fn go_job(&mut self, job: &mut Job, most: usize, random: &mut Rng) -> Option<usize> {
        if let Some(beings) = &mut job.beings {
            beings.found(self.world.all_entities().clone());
            let removed = self.world.remove_entities(&beings.removed().unwrap());
            for was in removed {
                was.unwrap();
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
            assert!(job.blocks.failure().is_none());
            self.world.write(chunk, &new).unwrap();
        }
        let left = most.checked_sub(count)?;
        if let Some(beings) = &mut job.beings {
            added(&mut self.world, &beings.added().unwrap());
        }
        Some(left)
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
    let grounds = [0, 1, 2, 3, 6, 7].into_iter();
    let grounds = grounds.flat_map(|road| [4, 11].map(|size| (size, road)));
    side_by_side((120..).zip(grounds), |(seed, (size, road))| {
        let mut random = Rng::new(seed);
        let mut ground = Ground::new(size, road);
        for _ in 0..12 {
            step(&mut ground, &mut random);
        }
    });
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
        // All roads anew, in a part that is far larger than the area.
        let part = Plan {
            min: [-512; 2],
            max: [511; 2],
        };
        let is_road = |at: &BlockPos| {
            let found = ground.plots().find(at.x, at.z);
            found.is_some_and(|(_, place)| !matches!(place, crate::set::Place::Plot(_)))
        };
        let mut all = Vec::new();
        ground.each(|at| all.push(at));
        let old = all
            .into_iter()
            .find(|at| at.y == FLOOR + 2 && is_road(at) && road > 0);
        if let Some(at) = old {
            let block = ground.state("andesite");
            ground.world.set_state(at, block);
        }
        let area = ground.area;
        assert_eq!(ground.view.make_roads(area, &[part], 5, None), Ok(1));
        let (work, _) = ground.view.works().iter().last().unwrap();
        ground.finish(work, &mut random);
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
    ground.view.end_work(work);

    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    let plot = plots.insert(Plot::new(ids[1], 7, 0)).unwrap();
    let goes = ground.view.move_plot((area, plot), (area, ids[0]), ASKED);
    assert_eq!(goes, Err(WorkError::Wild));
    assert_eq!(
        ground.view.make_roads(area, &[], 0, None),
        Err(WorkError::Wild)
    );
    let [to, from] = ids.map(|id| ground.blank.grid().plot(id));
    let block = |plan: Plan| BlockPos::new(plan.min[0] + 1, FLOOR + 3, plan.min[1] + 2);
    let stone = ground.state("stone");
    ground.world.set_state(block(from), stone);
    let mut wanted = ground.content();
    let work = ground.view.copy_plot((area, plot), (area, ids[0]), ASKED);
    assert!(ground.go(work.unwrap(), usize::MAX, &mut random));
    for (at, state, ..) in &mut wanted {
        if *at == block(to) {
            *state = stone;
        }
    }
    assert!(
        ground.content() == wanted,
        "only the plot looks like the other"
    );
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
    let changed = |unsaved: &[[i32; 2]]| {
        let unsaved = unsaved.iter().copied().collect();
        let quiet = [[7, 7]].into();
        [Left { unsaved, quiet }, Left::default()]
    };
    ground.view.settle_work(work, changed(&chunks));
    assert!(ground.view.area(area).unwrap().locks.is_empty());
    let saved = |ground: &mut Ground, chunk, is_settled| {
        ground
            .view
            .chunks_saved("a", &[chunk].into(), |_| is_settled);
    };
    saved(&mut ground, chunks[0], false);
    saved(&mut ground, [99, 99], true);
    assert_eq!(
        ground.view.works().get(work).unwrap().at.left,
        changed(&chunks)[0]
    );
    saved(&mut ground, chunks[0], true);
    // A player has changed something there. A crash must not undo that.
    saved(&mut ground, [7, 7], true);
    let left = &ground.view.works().get(work).unwrap().at.left;
    assert_eq!(left.all(), [chunks[1]].into());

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
    ground.view.settle_work(work, changed(&chunks[1..]));
    saved(&mut ground, chunks[1], true);
    assert_eq!(ground.view.works().iter().count(), 0);
}

#[test]
fn after_a_crash_a_plot_stays_locked_for_the_next_work() {
    let mut ground = Ground::new(5, 7);
    let area = ground.area;
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    let plot = plots.insert(Plot::new(id(0, 0), 7, 0)).unwrap();
    let first = (ground.view.move_plot((area, plot), (area, id(1, 1)), ASKED)).unwrap();
    let mut works = vec![(first, ground.view.end_work(first).unwrap())];
    let plot = ground.plots().at(id(1, 1)).unwrap();
    let second = (ground.view.move_plot((area, plot), (area, id(0, 0)), ASKED)).unwrap();
    works.push((second, ground.view.end_work(second).unwrap()));

    // The first one was done, but not all of it saved.
    let mut done = Work::clone(&works[0].1);
    (done.is_prepared, done.is_settled) = (true, true);
    works[0].1 = Arc::new(done);
    for (number, work) in works {
        ground
            .view
            .restore_work(number, Work::clone(&work))
            .unwrap();
    }
    let by = |ground: &Ground| {
        let locks = &ground.view.area(area).unwrap().locks;
        [id(0, 0), id(1, 1)].map(|id| locks.by(id))
    };
    assert_eq!(by(&ground), [Some(first); 2]);
    let unsaved = Left {
        unsaved: [[0, 0]].into(),
        ..Left::default()
    };
    ground.view.settle_work(first, [unsaved.clone(), unsaved]);
    assert_eq!(by(&ground), [Some(second); 2]);
    ground.view.end_work(first);
    assert_eq!(by(&ground), [Some(second); 2]);
    ground.view.end_work(second);
    assert_eq!(by(&ground), [None; 2]);
}

#[test]
fn records_keep_every_order() {
    let place = |area: &str, unsaved: &[[i32; 2]]| Place {
        area: area.into(),
        lots: vec![
            (id(-1, 2), crate::grid::Joins(0x12)),
            (id(0, 2), crate::grid::Joins(0)),
        ],
        signs: vec![id(-1, 2)],
        left: Left {
            unsaved: unsaved.iter().copied().collect(),
            quiet: unsaved.iter().map(|[x, z]| [x + 1, *z]).collect(),
        },
    };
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
        Order::Copy { seed: 5 },
        Order::Move { seed: 5 },
        Order::Swap { seed: 5 },
        Order::Save,
        Order::Load {
            file: "1-clear.ground".into(),
            seed: 5,
            only_missing: false,
        },
        Order::Load {
            file: "1-arrived.ground".into(),
            seed: 5,
            only_missing: true,
        },
    ] {
        let has_goal = matches!(
            order,
            Order::Copy { .. } | Order::Move { .. } | Order::Swap { .. }
        );
        let goal = |unsaved| has_goal.then(|| place("w:b", unsaved));
        let begun = Work::new(order, place("w:a", &[]), goal(&[]), Some(1));
        let mut kept = begun.clone();
        (kept.has_backup, kept.is_prepared) = (true, false);
        let mut prepared = kept.clone();
        prepared.is_prepared = true;
        let settled = Work {
            is_prepared: true,
            is_settled: true,
            at: place("w:a", &[[1, -2], [3, 4]]),
            goal: goal(&[[5, 6]]),
            ..begun.clone()
        };
        let ordered = Work {
            ordered: Some(Arc::new(Ordered {
                id: 7 << 100,
                plugin: "my-shop".into(),
            })),
            ..settled.clone()
        };
        for work in [begun, kept, prepared, settled, ordered] {
            let text = work.write().unwrap();
            assert_eq!(Work::read(&text).unwrap(), work, "{text}");
        }
    }
    for wrong in ["dig", "copy"] {
        let text = format!(r#"{{"area":"a","order":"{wrong}","lots":{{}}}}"#);
        assert!(Work::read(&text).is_err());
    }
}

/// A plot as it lies in the world: each block with its biome and data, from its first corner on, and
/// its beings.
type Look = (Vec<(StateId, u16, Option<EncodedCompound>)>, Vec<Being>);
/// Where it stands, and its data.
type Being = ([i64; 3], EncodedCompound);

/// Content that takes over biomes as well.
fn with_biomes(y: i32) -> SectionContent {
    let mut content = SectionContent::keep(y);
    content.biomes_mut();
    content
}

/// Names the first difference; a whole plot would be too much to read.
fn assert_same(one: &Look, two: &Look, what: &str) {
    let mut blocks = one.0.iter().zip(&two.0).enumerate();
    let other = blocks.find(|(_, (one, two))| one != two);
    assert!(other.is_none(), "{what}: {other:?}");
    assert_eq!(one.1, two.1, "{what}");
}

impl Ground {
    fn look(&mut self, ids: &[PlotId]) -> Look {
        let grid = *self.blank.grid();
        let first = grid.plot(ids[0]).min;
        let mut blocks = Vec::new();
        let mut beings = Vec::new();
        let all = self.world.all_entities().clone();
        for plan in ids.iter().map(|&id| grid.plot(id)) {
            for y in 0..32 {
                for (x, z) in (plan.min[0]..=plan.max[0])
                    .flat_map(|x| (plan.min[1]..=plan.max[1]).map(move |z| (x, z)))
                {
                    let at = BlockPos::new(x, y, z);
                    let old = souledit_core::world::OldWorld::section(&self.world, at.section());
                    let old = old.unwrap();
                    let data = old.block_entities.iter().find(|e| e.block == at.index());
                    blocks.push((
                        old.blocks.get(at.index()),
                        old.biomes.as_ref().unwrap().get(at.index()).get(),
                        data.map(|e| e.data.clone()),
                    ));
                }
            }
            for being in &all {
                let at = being.block();
                let is_in = (plan.min[0]..=plan.max[0]).contains(&at.x)
                    && (plan.min[1]..=plan.max[1]).contains(&at.z);
                if is_in {
                    let from = [first[0], 0, first[1]];
                    let pos = [0, 1, 2].map(|axis| {
                        #[allow(clippy::cast_possible_truncation, reason = "a small world")]
                        let pos = (being.pos[axis] * 4.0) as i64;
                        pos - 4 * i64::from(from[axis])
                    });
                    beings.push((pos, being.data.clone()));
                }
            }
        }
        beings.sort_by(|one, two| (one.0, one.1.as_bytes()).cmp(&(two.0, two.1.as_bytes())));
        (blocks, beings)
    }

    /// The walls and the sign of a plot that was claimed.
    fn frame(&mut self, plot: PlotId, random: &mut Rng) {
        let work = self.view.frame(self.area, &[plot], None).unwrap();
        self.finish_any(work, random);
    }

    /// Things of all kinds on a plot: blocks, some with data, another biome, and beings, one of
    /// them ridden.
    fn furnish(&mut self, plot: PlotId, random: &mut Rng) {
        let plan = self.blank.grid().plot(plot);
        let size = (plan.max[0] - plan.min[0] + 1).cast_unsigned();
        let text = |name: &str, value: String| -> Compound {
            Compound::from_iter([(Box::from(name), Tag::String(value))])
        };
        for number in 0..30 {
            let [x, z] =
                [0, 1].map(|axis: usize| plan.min[axis] + random.below(size).cast_signed());
            let at = BlockPos::new(x, random.below(28).cast_signed(), z);
            self.world.set_biome(at, BiomeId::new(0).unwrap());
            if number % 3 > 0 {
                self.build(at, "andesite");
                continue;
            }
            self.build(at, "oak_wall_sign");
            let data = EncodedCompound::new(&text("holds", format!("{plot} {number}"))).unwrap();
            let block = at.index();
            self.world.set_block_entity(at, BlockEntity { block, data });
        }
        for number in 0..4 {
            let uuid = u128::from(random.next_u64()) << 64 | number;
            let [x, z] = [0, 1].map(|axis: usize| {
                f64::from(plan.min[axis]) + f64::from(random.below(size * 4)) / 4.0
            });
            let mut data = text("id", format!("minecraft:being_{plot}_{number}"));
            if number == 0 {
                let mut rider = text("id", "minecraft:rider".to_owned());
                rider.insert("UUID", Tag::IntArray(vec![1, 2, plot.x, plot.z]));
                data.insert("Passengers", Tag::List(vec![Tag::Compound(rider)]));
            }
            self.world.all_entities().push(Entity {
                uuid,
                pos: [x, 11.25, z],
                data: EncodedCompound::new(&data).unwrap(),
            });
        }
    }

    /// The same without the ids of riders, which are new in each place.
    fn plain(mut look: Look) -> Look {
        for (_, data) in &mut look.1 {
            let limits = souledit_core::common::nbt::Limits::of_bytes(1 << 20);
            let mut all = data.decode(limits).unwrap();
            if let Some(Tag::List(riders)) = all.get_mut("Passengers") {
                for rider in riders {
                    if let Tag::Compound(rider) = rider {
                        rider.insert("UUID", Tag::IntArray(Vec::new()));
                        rider.insert("Pos", Tag::List(Vec::new()));
                    }
                }
            }
            *data = EncodedCompound::new(&all).unwrap();
        }
        look
    }

    /// Does a work, cut off after each number of chunks, and has each attempt begin with a world of
    /// which only some chunks were saved.
    fn crash_often(&mut self, work: WorkNo, random: &mut Rng) {
        self.prepare(work);
        let mut most = 0;
        loop {
            let before = self.world.clone();
            if self.go(work, most, random) {
                break;
            }
            if random.below(2) == 0 {
                self.forget_chunks(&before, random);
            }
            most += 1 + most / 2;
        }
    }

    /// Some chunks are as they were, together with the beings in them.
    fn forget_chunks(&mut self, before: &SimWorld, random: &mut Rng) {
        let [low, high] = edges(self.blank.grid()).map(|at| at >> 4);
        let mut before = before.clone();
        let old = before.all_entities().clone();
        for (x, z) in (low..=high).flat_map(|x| (low..=high).map(move |z| (x, z))) {
            if random.below(2) == 0 {
                continue;
            }
            let chunk = ChunkPos::new(x, z);
            let mut content: Vec<_> = SECTIONS.map(with_biomes).collect();
            before.read(chunk, &mut content).unwrap();
            self.world.write(chunk, &content).unwrap();
            let is_here = |being: &Entity| being.chunk() == chunk;
            let all = self.world.all_entities();
            all.retain(|being| !is_here(being));
            for being in old.iter().filter(|being| is_here(being)) {
                // The server keeps only one with the same id.
                if all.iter().all(|other| other.uuid != being.uuid) {
                    all.push(being.clone());
                }
            }
        }
    }
}

const ASKED: Asked = Asked {
    by: Some(9),
    now_ms: 1_766_500_000_000,
};

#[test]
fn plots_go_elsewhere_with_all_that_is_on_them() {
    let mut random = Rng::new(124);
    for (size, road) in [(4, 0), (5, 7), (16, 0), (19, 3), (30, 2)] {
        for order in 0..3 {
            let mut ground = Ground::new(size, road);
            let area = ground.area;
            let (from, to) = (id(0, 1), id(2, 0));
            let untouched = ground.look(&[to]);
            let mut own = Plot::new(from, 7, 0);
            own.set_alias(Some("castle")).unwrap();
            own.members.put(9, crate::plot::Role::Added).unwrap();
            let place = ground.view.area_mut(area).unwrap();
            let one = place.plots.insert(own).unwrap();
            ground.frame(from, &mut random);
            ground.furnish(from, &mut random);
            let was = Ground::plain(ground.look(&[from]));
            assert_eq!(was.1.len(), 4);
            let work = match order {
                0 => ground.view.copy_plot((area, one), (area, to), ASKED),
                1 => {
                    // A being nobody owns is in the way.
                    let plan = ground.blank.grid().plot(to);
                    let mut being = ground.world.all_entities()[0].clone();
                    being.uuid = 5;
                    being.pos = [f64::from(plan.min[0]), 11.0, f64::from(plan.min[1])];
                    ground.world.all_entities().push(being);
                    ground.view.move_plot((area, one), (area, to), ASKED)
                }
                _ => {
                    let place = ground.view.area_mut(area).unwrap();
                    let two = place.plots.insert(Plot::new(to, 8, 0)).unwrap();
                    ground.frame(to, &mut random);
                    ground.furnish(to, &mut random);
                    ground.view.swap_plots((area, one), (area, two), ASKED)
                }
            };
            let other = Ground::plain(ground.look(&[to]));
            let work = work.unwrap();
            assert_eq!(
                ground
                    .view
                    .clone()
                    .clear(area, ground.plots().at(to).unwrap(), None),
                Err(WorkError::Busy(work))
            );
            ground.crash_often(work, &mut random);
            let now = [from, to].map(|id| Ground::plain(ground.look(&[id])));
            let source = match order {
                0 => &was,
                1 => &untouched,
                _ => &other,
            };
            assert!(now[1] == was, "{size} {road} {order}: not all has come");
            assert!(
                now[0] == *source,
                "{size} {road} {order}: wrong ground is left"
            );

            // Roads, walls and signs belong to the plots as they are now.
            let grid = *ground.blank.grid();
            let shift = |at: BlockPos, from, to| {
                let [from, to] = [from, to].map(|id| grid.plot(id).min);
                at.offset([to[0] - from[0], 0, to[1] - from[1]])
            };
            let is_on =
                |at: BlockPos, plot| grid.find(at.x, at.z) == Some((plot, crate::grid::Part::Plot));
            let mut built = HashMap::new();
            for (at, state) in std::mem::take(&mut ground.built) {
                if is_on(at, from) {
                    built.insert(shift(at, from, to), state);
                }
                if order == 0 {
                    built.insert(at, state);
                } else if is_on(at, to) {
                    built.insert(shift(at, to, from), state);
                }
            }
            ground.built = built;
            ground.view.end_work(work).unwrap();
            ground.check();

            // What does not lie on the ground.
            let show = |id| {
                ground
                    .plots()
                    .at(id)
                    .and_then(|plot| ground.plots().get(plot))
            };
            let goal = show(to).unwrap();
            assert!(goal.is_owner(if order == 0 { 9 } else { 7 }));
            assert_eq!(goal.alias().is_some(), order > 0);
            assert_eq!(goal.members.is_empty(), order == 0);
            assert_eq!(show(from).is_some_and(|plot| plot.is_owner(7)), order == 0);
        }
    }
}

#[test]
fn merged_plots_can_be_copied_only() {
    let mut random = Rng::new(6);
    let mut ground = Ground::new(6, 3);
    let area = ground.area;
    for x in 0..2 {
        let plots = &mut ground.view.area_mut(area).unwrap().plots;
        plots.insert(Plot::new(id(x, 0), 7, 0)).unwrap();
    }
    let joins = [(id(0, 0), Side::East)];
    let work = ground.view.merge(area, &joins, true, None).unwrap();
    ground.finish_any(work, &mut random);
    for x in 0..2 {
        ground.furnish(id(x, 0), &mut random);
    }
    let between = ground.blank.grid().plot(id(0, 0)).max[0] + 2;
    let z = ground.blank.grid().plot(id(0, 0)).min[1];
    ground.build(BlockPos::new(between, FLOOR + 1, z), "andesite");
    let plot = ground.plots().at(id(0, 0)).unwrap();
    let mut other = ground.view.clone();
    assert_eq!(
        other.move_plot((area, plot), (area, id(0, 2)), ASKED),
        Err(WorkError::Merged)
    );
    let onto_itself = other.copy_plot((area, plot), (area, id(1, 0)), ASKED);
    let taken = crate::set::ChangeError::Taken(id(1, 0));
    assert_eq!(onto_itself, Err(WorkError::Change(taken)));

    let work = ground.view.copy_plot((area, plot), (area, id(1, 2)), ASKED);
    let was = Ground::plain(ground.look(&[id(0, 0), id(1, 0)]));
    ground.crash_often(work.unwrap(), &mut random);
    let now = Ground::plain(ground.look(&[id(1, 2), id(2, 2)]));
    assert_same(&now, &was, "the copy");
    let road = ground.blank.grid().plot(id(1, 2));
    let at = BlockPos::new(road.max[0] + 2, FLOOR + 1, road.min[1]);
    assert_eq!(ground.name(at), "andesite", "the former road as well");
}

#[test]
fn a_backup_brings_everything_back() {
    let mut random = Rng::new(7);
    let mut ground = Ground::new(19, 7);
    let area = ground.area;
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    let plot = plots.insert(Plot::new(id(1, 1), 7, 0)).unwrap();
    let untouched = ground.look(&[id(1, 1)]);
    let file = |ground: &Ground| Keeper::path(&ground.kept(Which::Here));

    // Of untouched ground.
    let work = ground.view.save_plot(area, plot, None).unwrap();
    assert!(ground.go(work, usize::MAX, &mut random));
    ground.view.end_work(work);
    let empty = std::fs::read(file(&ground)).unwrap();
    assert!(empty.len() < 1000, "{}", empty.len());

    ground.furnish(id(1, 1), &mut random);
    let was = Ground::plain(ground.look(&[id(1, 1)]));
    let work = ground.view.clear(area, plot, None).unwrap();
    ground.view.keep_backup(work);
    ground.crash_often(work, &mut random);
    ground.view.end_work(work);
    assert_same(&ground.look(&[id(1, 1)]), &untouched, "cleared");
    let full = std::fs::read(file(&ground)).unwrap();

    ground.furnish(id(1, 1), &mut random);
    for (content, expected) in [(full, was), (empty, untouched)] {
        let load = ground.view.load_plot(area, id(1, 1), "x", None, ASKED);
        let load = load.unwrap();
        ground.view.prepared_work(load);
        std::fs::write(file(&ground), content).unwrap();
        for round in 0.. {
            if ground.go(load, round, &mut random) {
                break;
            }
        }
        ground.view.end_work(load);
        let now = Ground::plain(ground.look(&[id(1, 1)]));
        assert_same(&now, &expected, "brought back");
    }
}

#[test]
fn what_was_saved_of_a_moved_plot_is_not_brought_again() {
    let mut random = Rng::new(8);
    let mut ground = Ground::new(40, 7);
    let area = ground.area;
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    let plot = plots.insert(Plot::new(id(0, 0), 7, 0)).unwrap();
    ground.furnish(id(0, 0), &mut random);
    let was = Ground::plain(ground.look(&[id(0, 0)]));
    let before = ground.world.clone();
    let work = ground.view.move_plot((area, plot), (area, id(1, 1)), ASKED);
    let work = work.unwrap();
    assert!(ground.go(work, usize::MAX, &mut random));

    // Half of the goal is saved, with a being that has gone since. Then the server crashes.
    let plan = ground.blank.grid().plot(id(1, 1));
    let chunks = |min: [i32; 2], max: [i32; 2]| {
        (min[0] >> 4..=max[0] >> 4)
            .flat_map(move |x| (min[1] >> 4..=max[1] >> 4).map(move |z| [x, z]))
    };
    let own = ground.blank.grid().plot(id(0, 0));
    let middle = (plan.min[0] + 20) >> 4;
    let is_saved = |chunk: &[i32; 2]| chunk[0] <= middle;
    let goal: std::collections::BTreeSet<_> = chunks(plan.min, plan.max).collect();
    let is_there = |being: &Entity| goal.contains(&[being.chunk().x, being.chunk().z]);
    let mut left = ground.world.all_entities().clone();
    let gone = left
        .iter()
        .position(|being| is_there(being) && is_saved(&[being.chunk().x, being.chunk().z]));
    left.remove(gone.expect("one of the beings is in the saved half"));
    let mut after = ground.world.clone();
    ground.world = before.clone();
    for &[x, z] in goal.iter().filter(|chunk| is_saved(chunk)) {
        let mut content: Vec<_> = SECTIONS.map(with_biomes).collect();
        after.read(ChunkPos::new(x, z), &mut content).unwrap();
        ground.world.write(ChunkPos::new(x, z), &content).unwrap();
    }
    let all = ground.world.all_entities();
    all.extend(
        left.into_iter()
            .filter(|being| is_there(being) && is_saved(&[being.chunk().x, being.chunk().z])),
    );
    let unsaved = |chunks: Vec<[i32; 2]>| Left {
        unsaved: chunks.into_iter().collect(),
        ..Left::default()
    };
    let rest = goal.iter().copied().filter(|chunk| !is_saved(chunk));
    let settled = [
        unsaved(chunks(own.min.map(|at| at - 1), own.max.map(|at| at + 1)).collect()),
        unsaved(rest.collect()),
    ];
    ground.view.settle_work(work, settled);
    assert!(ground.view.area(area).unwrap().locks.is_empty());
    assert!(ground.go(work, usize::MAX, &mut random));
    let now = Ground::plain(ground.look(&[id(1, 1)]));
    assert_eq!(now.1.len(), was.1.len() - 1);
    assert_eq!(ground.world.all_entities().len(), now.1.len());
    assert_same(&(now.0, Vec::new()), &(was.0, Vec::new()), "moved");
}

#[test]
fn what_a_crash_has_taken_of_a_copied_plot_is_counted_and_comes_back() {
    let mut random = Rng::new(9);
    let mut ground = Ground::new(40, 7);
    let area = ground.area;
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    let plot = plots.insert(Plot::new(id(0, 0), 7, 0)).unwrap();
    ground.furnish(id(0, 0), &mut random);
    let before = ground.world.clone();
    let work = ground.view.copy_plot((area, plot), (area, id(1, 1)), ASKED);
    let work = work.unwrap();
    assert!(ground.go(work, usize::MAX, &mut random));
    let seed = ground.view.end_work(work).unwrap().order.seed().unwrap();
    let compare = |ground: &mut Ground| {
        let path = Keeper::path(&ground.kept(Which::Here));
        let kept = Arc::new(Kept::open(&path, &ground.tables).unwrap());
        let place = ground.view.area(area).unwrap();
        let blank = Arc::clone(&ground.blank);
        let compared = place.compare_arrival(id(1, 1), (kept, seed), blank);
        let (mut job, comparison) = compared.unwrap().unwrap();
        let was = (ground.content(), ground.world.all_entities().clone());
        ground.go_job(&mut job, usize::MAX, &mut Rng::new(1));
        let now = (ground.content(), ground.world.all_entities().clone());
        assert_same(&now, &was, "compared");
        comparison.missing()
    };
    let complete = compare(&mut ground);
    assert_eq!((complete.chunks, complete.beings), (0, 0));

    // A chunk of the goal is as before, and all beings of the goal are gone.
    let plan = ground.blank.grid().plot(id(1, 1));
    let lost = ChunkPos::new((plan.min[0] + 20) >> 4, (plan.min[1] + 20) >> 4);
    let mut content: Vec<_> = SECTIONS.map(with_biomes).collect();
    before.clone().read(lost, &mut content).unwrap();
    ground.world.write(lost, &content).unwrap();
    let all = ground.world.all_entities().clone();
    let is_there = |being: &Entity| {
        let at = being.block();
        (plan.min[0]..=plan.max[0]).contains(&at.x) && (plan.min[1]..=plan.max[1]).contains(&at.z)
    };
    ground.world.all_entities().retain(|being| !is_there(being));
    let missing = compare(&mut ground);
    assert_eq!((missing.chunks, missing.of), (1, complete.of));
    assert!(missing.beings == missing.of && missing.of > 0);

    // What is there does not come twice, and the blocks stay as they are.
    for _ in 0..2 {
        let blocks = ground.content();
        let load = ground
            .view
            .load_plot(area, id(1, 1), "x", Some(seed), ASKED);
        let load = load.unwrap();
        ground.view.prepared_work(load);
        assert!(ground.go(load, usize::MAX, &mut random));
        ground.view.end_work(load);
        let is_same = ground.content() == blocks;
        assert!(is_same);
        let ids = |all: &[Entity]| -> std::collections::BTreeSet<_> {
            all.iter().map(|being| being.uuid).collect()
        };
        let now = ground.world.all_entities().clone();
        assert_eq!((now.len(), ids(&now)), (all.len(), ids(&all)));
    }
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
            schematic: None,
            original: None,
            sign: &|_| SignText::default(),
        };
        let plot = place.plots.at(id(0, 0)).unwrap();
        let (losses, count) = Losses::new(place, place.plots.get(plot).unwrap(), &with);
        for chunk in losses.chunks().unwrap() {
            let mut new: Vec<_> = SECTIONS.map(with_biomes).collect();
            losses.compute(chunk, &ground.world, &mut new);
        }
        let count = count.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(count, 3, "a road of {road}");
    }
}

#[test]
fn only_chunks_within_an_area_inside_of_a_world_are_compared() {
    let mut ground = Ground::partial(20, 3);
    let area = ground.area;
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    plots.insert(Plot::new(id(0, 0), 7, 0)).unwrap();
    let Plan { min, max } = ground.plots().grid().extent().unwrap();
    let likeness = Likeness::new(ground.view.area(area).unwrap(), Arc::clone(&ground.blank));
    assert_ne!(likeness.chunks(), []);
    for chunk in likeness.chunks() {
        let chunk = chunk.section(0).bounds();
        let (first, last) = (chunk.min(), chunk.max());
        assert!(min[0] <= first.x && min[1] <= first.z && last.x <= max[0] && last.z <= max[1]);
    }
}

#[test]
fn ground_somebody_else_has_generated_is_compared() {
    for road in [1, 2, 3, 7] {
        let mut ground = Ground::new(5, road);
        let area = ground.area;
        for x in 0..2 {
            let plots = &mut ground.view.area_mut(area).unwrap().plots;
            plots.insert(Plot::new(id(x, 0), 7, 0)).unwrap();
        }
        let is_alike = |ground: &Ground, settings: &dyn Fn(&mut AreaSettings)| {
            let mut own = ground.settings.clone();
            settings(&mut own);
            let blank = Arc::new(Blank::new("a", &own, &ground.tables).unwrap());
            let place = ground.view.area(area).unwrap();
            let likeness = Likeness::new(place, blank);
            // There are no others in this world.
            let [low, high] = edges(ground.blank.grid()).map(|at| at >> 4);
            let is_made = |at: &&ChunkPos| [at.x, at.z].iter().all(|at| (low..=high).contains(at));
            for chunk in likeness.chunks().iter().filter(is_made) {
                likeness.look(*chunk, |at| {
                    souledit_core::world::OldWorld::state(&ground.world, at)
                });
            }
            likeness.is_alike()
        };
        // What players build on plots does not matter.
        let plan = ground.blank.grid().plot(id(0, 0));
        ground.build(BlockPos::new(plan.min[0], FLOOR, plan.min[1]), "andesite");
        assert!(is_alike(&ground, &|_| {}), "a road of {road}");
        for up in [-2, -1, 1, 2] {
            let settings = |settings: &mut AreaSettings| {
                settings.road.height = FLOOR + up;
                settings.wall.height = FLOOR + up;
            };
            assert!(
                !is_alike(&ground, &settings),
                "a road of {road}, {up} higher"
            );
        }

        let plot = ground.plots().at(id(0, 0)).unwrap();
        ground.view.area_mut(area).unwrap().is_unsure = true;
        assert_eq!(
            ground.view.clone().delete(area, plot, None),
            Err(WorkError::Unsure)
        );
    }
}
