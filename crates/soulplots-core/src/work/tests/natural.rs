//! Areas that have something of the landscape the world has without them.

use souledit_core::clipboard::{ContentBuilder, Room};
use souledit_core::common::section::Section;
use souledit_core::engine::Memory;

use super::*;
use crate::blank::ores;

/// The biome of the landscape.
const WILD: u16 = 0;

/// What the generator of the world makes at a place: hills with ores in them, and something with data in each chunk.
fn landscape(tables: &Tables, at: BlockPos) -> StateId {
    let top = 8 + (at.x * 7 + at.z * 3).rem_euclid(6);
    let name = match at.y {
        0 => "bedrock",
        y if y > top => "air",
        5 if (at.x & 15, at.z & 15) == (3, 3) => "oak_wall_sign",
        y if (at.x + y * 5 + at.z * 11).rem_euclid(9) == 0 => "coal_ore",
        _ => "andesite",
    };
    tables.states.parse(name).unwrap()
}

/// Hands over the landscape, as the engine does before the blocks change.
fn generate(tables: &Tables, wanted: &Wanted) {
    let bounds = wanted.clipboard.bounds();
    let room = Room::of(Arc::new(Memory::new(1 << 26)));
    let mut builder = ContentBuilder::new(&bounds, room).unwrap();
    for chunk in wanted.shape.chunks().unwrap() {
        for y in SECTIONS {
            let at = chunk.section(y);
            let mut blocks = Section::uniform(StateId::KEEP);
            let mut biomes = Section::uniform(BiomeId::KEEP);
            let mut data = Vec::new();
            for block in wanted.shape.blocks_in(at).iter() {
                let state = landscape(tables, at.block(block));
                blocks.set(block, state);
                biomes.set(block, BiomeId::new(WILD.into()).unwrap());
                if state == tables.states.parse("oak_wall_sign").unwrap() {
                    let loot =
                        ["LootTable", "CustomName"].map(|name| (Box::from(name), Tag::Int(1)));
                    data.push(BlockEntity {
                        block,
                        data: EncodedCompound::new(&loot.into_iter().collect()).unwrap(),
                    });
                }
            }
            builder
                .put(at, &mut blocks, data, Some(&mut biomes))
                .unwrap();
        }
    }
    wanted
        .clipboard
        .fill(Ok(builder.finish(Vec::new()).unwrap()));
}

impl Ground {
    /// Such an area around two joined plots, on which somebody has built everywhere.
    fn natural(terrain: Terrain, is_whole: bool) -> Self {
        let mut ground = if is_whole {
            Self::new(5, 7)
        } else {
            Self::partial(5, 7)
        };
        let rules = Rules {
            terrain,
            restores_terrain: true,
            is_augmented: is_whole,
            ..Rules::default()
        };
        let area = ground.view.area_mut(ground.area).unwrap();
        area.rules = rules.into();
        for id in [id(0, 0), id(1, 0)] {
            area.plots.insert(Plot::new(id, 7, 0)).unwrap();
        }
        let built = ground.state("quartz_block");
        ground.each_of(|world, at| world.set_state(at, built));
        ground
    }

    /// Does a work part by part, each once its ground is generated.
    fn restore(&mut self, work: WorkNo) {
        let mut random = Rng::new(5);
        for job in self.jobs(work) {
            for part in job.into_parts() {
                if let Some(wanted) = &part.wanted {
                    generate(&self.tables, wanted);
                }
                let mut job = Job {
                    blocks: part.blocks,
                    beings: part.beings,
                    size: part.size,
                    wanted: Vec::new(),
                };
                self.go_job(&mut job, usize::MAX, &mut random).unwrap();
            }
        }
        self.view.end_work(work);
    }

    fn biome(&self, at: BlockPos) -> u16 {
        let section = souledit_core::world::OldWorld::section(&self.world, at.section()).unwrap();
        section.biomes.as_ref().unwrap().get(at.index()).get()
    }
}

#[test]
fn the_landscape_comes_back_where_the_area_has_it() {
    for (terrain, is_whole) in [
        (Terrain::None, true),
        (Terrain::Ore, false),
        (Terrain::Road, false),
        (Terrain::Road, true),
        (Terrain::All, false),
    ] {
        let mut ground = Ground::natural(terrain, is_whole);
        let (area, one, two) = (ground.area, id(0, 0), id(1, 0));
        let what = format!("{terrain:?}, {is_whole}");
        let own = ground.blank.grid().plot(one);
        let ore = ores(&ground.tables.states);
        // What a clean plot column has, at each height.
        let expected = |ground: &Ground, at: BlockPos| {
            let natural = landscape(&ground.tables, at);
            let made = match at.y {
                0 => "bedrock",
                1..FLOOR => "stone",
                FLOOR => "grass_block",
                _ => "air",
            };
            match terrain {
                Terrain::Road | Terrain::All => natural,
                Terrain::Ore if (1..FLOOR).contains(&at.y) && ore.contains(natural) => natural,
                _ => ground.state(made),
            }
        };
        let look = |ground: &Ground, x: i32, z: i32| {
            for y in 0..=20 {
                let at = BlockPos::new(x, y, z);
                let expected = ground.tables.states.text(expected(ground, at)).to_string();
                assert_eq!(
                    ground.name(at),
                    expected.trim_start_matches("minecraft:"),
                    "{what} {at:?}"
                );
            }
        };
        let plot = ground.plots().at(one).unwrap();
        let work = ground.view.clear(area, plot, None).unwrap();
        ground.restore(work);
        for x in own.min[0]..=own.max[0] {
            (own.min[1]..=own.max[1]).for_each(|z| look(&ground, x, z));
        }
        let middle = BlockPos::new(own.min[0] + 1, 9, own.min[1] + 1);
        let own_biome = ground.blank.biome().get();
        let is_worlds = matches!(terrain, Terrain::Road | Terrain::All);
        let biome = if is_worlds { WILD } else { own_biome };
        assert_ne!(own_biome, WILD);
        assert_eq!(ground.biome(middle), biome, "{what}");
        // Only what the work is about changes: neither the walls nor the plot beside it.
        let beside = BlockPos::new(own.min[0] - 1, 20, own.min[1]);
        let is_wild = terrain == Terrain::All;
        assert_eq!(ground.name(beside), "quartz_block", "{what}");
        assert_eq!(
            ground.name(BlockPos::new(
                ground.blank.grid().plot(two).min[0],
                9,
                own.min[1]
            )),
            "quartz_block"
        );
        if is_wild {
            continue;
        }

        // Between joined plots the ground is that of a plot, and the road comes back.
        let joins = [(one, Side::East)];
        let work = ground.view.merge(area, &joins, true, None).unwrap();
        ground.restore(work);
        let road = own.max[0] + 3;
        look(&ground, road, own.min[1]);
        let on_road = BlockPos::new(road, FLOOR, own.min[1]);
        assert_eq!(ground.biome(on_road), biome, "{what}");
        let plot = ground.plots().at(one).unwrap();
        let work = ground.view.unlink(area, plot, true, None).unwrap();
        ground.restore(work);
        let names = [FLOOR, FLOOR + 1].map(|y| ground.name(BlockPos::new(road, y, own.min[1])));
        assert_eq!(names, ["quartz_block", "air"], "{what}");
        // Biomes come in squares of four blocks, and those of a plot win.
        let square = [on_road.x, on_road.z].map(|at| at & !3);
        let has_plot = (0..16).any(|at| {
            let cover = ground.blank.cover(square[0] + at % 4, square[1] + at / 4);
            cover == crate::blank::Cover::Plot
        });
        let expected = if has_plot { biome } else { own_biome };
        assert_eq!(ground.biome(on_road), expected, "{what}");
    }
}

#[test]
fn containers_of_the_landscape_come_back_empty() {
    let mut ground = Ground::natural(Terrain::Road, false);
    let area = ground.area;
    let plot = ground.plots().at(id(0, 0)).unwrap();
    let work = ground.view.clear(area, plot, None).unwrap();
    ground.restore(work);
    let mut found = 0;
    let all = (-1..=2).flat_map(|x| (-1..=2).map(move |z| ChunkPos::new(x, z)));
    for chunk in all {
        let Some(old) = souledit_core::world::OldWorld::section(&ground.world, chunk.section(0))
        else {
            continue;
        };
        for entity in &old.block_entities {
            let data = entity.data.decode(crate::blank::BEING).unwrap();
            assert!(data.get("LootTable").is_none());
            found += usize::from(data.get("CustomName").is_some());
        }
    }
    let plan = ground.blank.grid().plot(id(0, 0));
    let has_chest = |axis: usize| (plan.min[axis]..=plan.max[axis]).any(|at| at & 15 == 3);
    assert_eq!(found > 0, has_chest(0) && has_chest(1));
}

#[test]
fn a_new_chunk_is_the_same_as_ground_that_is_brought_back() {
    let tables = tables();
    for terrain in [Terrain::None, Terrain::Ore, Terrain::Road, Terrain::All] {
        let ground = Ground::natural(terrain, true);
        let ores = ores(&tables.states);
        for chunk in [ChunkPos::new(0, 0), ChunkPos::new(-1, 1)] {
            let place = |at: usize| {
                let along = |at: usize| i32::try_from(at).unwrap();
                let first = chunk.section(0).bounds().min();
                first.offset([along(at % 16), along(at / 256), along(at / 16 % 16)])
            };
            let mut blocks: Vec<u32> = (0..32 * 256)
                .map(|at| landscape(&tables, place(at)).get().into())
                .collect();
            let natural = blocks.clone();
            ground.blank.settle(chunk, 0, (terrain, &ores), &mut blocks);
            let once = blocks.clone();
            ground.blank.settle(chunk, 0, (terrain, &ores), &mut blocks);
            assert!(once == blocks, "{terrain:?}");
            let mut biomes = vec![u32::from(WILD); 8 * 16];
            ground.blank.settle_biomes(chunk, terrain, &mut biomes);
            let own_biomes = ground.blank.own_biomes(chunk, terrain);
            for (at, &biome) in biomes.iter().enumerate() {
                let first = at / 16 * 4 * 256 + at / 4 % 4 * 4 * 16 + at % 4 * 4;
                let is_plot = (0..16).any(|by| {
                    let at = place(first + by / 4 * 16 + by % 4);
                    ground.blank.cover(at.x, at.z) == crate::blank::Cover::Plot
                });
                let is_own = match terrain {
                    Terrain::Road => !is_plot,
                    Terrain::All | Terrain::Kept => false,
                    Terrain::None | Terrain::Ore => true,
                };
                let own = u32::from(ground.blank.biome().get());
                assert_eq!(biome == own, is_own, "{terrain:?} at {:?}", place(first));
                assert_eq!(own_biomes.contains(place(first).index()), is_own);
            }
            if ground.blank.is_wild(chunk, terrain) {
                assert!(once == natural, "{terrain:?}");
            }
            for (at, (&block, &natural)) in once.iter().zip(&natural).enumerate() {
                let at = place(at);
                let own = u32::from(ground.blank.state(at).get());
                let is_plot = ground.blank.cover(at.x, at.z) == crate::blank::Cover::Plot;
                let is_ore = ores.contains(StateId::new(natural).unwrap());
                let expected = match terrain {
                    Terrain::All => natural,
                    Terrain::Road if is_plot => natural,
                    Terrain::Ore if is_plot && is_ore && (1..FLOOR).contains(&at.y) => natural,
                    _ => own,
                };
                assert_eq!(block, expected, "{terrain:?} at {at:?}");
            }
        }
    }
}
