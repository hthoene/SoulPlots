//! Schematics over the ground of an area.

use std::collections::HashMap;
use std::sync::Arc;

use souledit_core::clipboard::{Clipboard, ContentBuilder, Filter, HeldClipboard, Room};
use souledit_core::common::context::Tile;
use souledit_core::common::nbt::{Compound, EncodedCompound, Tag};
use souledit_core::common::section::{BlockEntity, BlockSet, Section, SectionContent};
use souledit_core::common::state::StateId;
use souledit_core::engine::Memory;
use souledit_core::world::Entity;
use soulkit::pos::{BlockBox, BlockIndex, BlockPos, ChunkPos, SectionPos};
use soulkit::testing::Rng;

use super::*;
use crate::grid::{Grid, Plan, PlotId};
use crate::settings::AreaSettings;

/// A clipboard with a state of its own for each block, a sign with data in one and perhaps a being
/// in another.
pub(crate) fn clip(size: [i32; 3], random: &mut Rng, being: Option<[f64; 3]>) -> Arc<Clipboard> {
    let low = BlockPos::new(-7, 3, 20);
    let bounds = BlockBox::new(low, low.offset(size.map(|size| size - 1)));
    let clipboard = Clipboard::new(bounds, BlockPos::new(5, 5, 5));
    let room = Room::of(Arc::new(Memory::new(1 << 24)));
    let mut content = ContentBuilder::new(&bounds, room).unwrap();
    let heights = bounds.section_heights();
    let chunks = bounds.chunks();
    for at in chunks.flat_map(|chunk| heights.clone().map(move |y| chunk.section(y))) {
        let mut blocks = Section::uniform(StateId::KEEP);
        let set = BlockSet::from_box(at, &bounds);
        for block in set.iter() {
            blocks.set(block, StateId::new(random.below(9)).unwrap());
        }
        let sign = low.offset([1, 1, 1]);
        let mut entities = Vec::new();
        if sign.section() == at {
            blocks.set(sign.index(), StateId::new(8).unwrap());
            let id = Tag::String("minecraft:sign".into());
            let data = [(Box::from("id"), id), (Box::from("text"), Tag::Int(7))];
            let data = Compound::from_iter(data);
            entities.push(BlockEntity {
                block: sign.index(),
                data: EncodedCompound::new(&data).unwrap(),
            });
        }
        content.put(at, &mut blocks, entities, None).unwrap();
    }
    let being = being.map(|at| {
        let id = Compound::from_iter([(Box::from("id"), Tag::String("minecraft:cow".into()))]);
        Entity {
            uuid: 5,
            pos: [
                at[0] + f64::from(low.x),
                at[1] + f64::from(low.y),
                at[2] + f64::from(low.z),
            ],
            data: EncodedCompound::new(&id).unwrap(),
        }
    });
    clipboard.fill(content.finish(being.into_iter().collect()));
    Arc::new(clipboard)
}

/// The block at a place in a clipboard.
fn state(tile: &dyn Tile, at: [i32; 3]) -> StateId {
    let mut new = SectionContent::keep(0);
    let block = BlockIndex::at(0, 0, 0);
    let set: BlockSet = [block].into_iter().collect();
    tile.fill(&at.map(|at| [at; 16]), &set, &mut new).unwrap();
    new.blocks.get(block)
}

fn settings(random: &mut Rng) -> AreaSettings {
    let mut settings = AreaSettings::default();
    let mut below = |end: u32| random.below(end);
    settings.plot.size = 2 + below(30);
    settings.road.width = 2 + below(8);
    for height in [
        &mut settings.plot.height,
        &mut settings.wall.height,
        &mut settings.road.height,
    ] {
        *height = below(5).cast_signed();
    }
    settings.world.min_gen_height = -20;
    settings.world.max_gen_height = 30;
    settings.wall.place_top_block = below(2) == 0;
    settings
}

/// All schematics for these settings, the plot's three blocks high and the roads' two.
fn designs(settings: &AreaSettings, random: &mut Rng) -> Designs {
    let [size, road] = [settings.plot.size, settings.road.width].map(u32::cast_signed);
    Designs {
        sideroad: Some(clip([road, 2, size], random, Some([0.5, 1.0, 1.25]))),
        intersection: Some(clip([road, 2, road], random, None)),
        plot: Some(clip([size, 3, size], random, None)),
        ..Designs::default()
    }
}

fn filled(blank: &Blank, at: BlockPos) -> StateId {
    Filled::of(blank).at(at)
}

/// What is made for whole sections, each of them once.
struct Filled<'a> {
    blank: &'a Blank,
    sections: HashMap<SectionPos, SectionContent>,
}

impl<'a> Filled<'a> {
    fn of(blank: &'a Blank) -> Self {
        let sections = HashMap::new();
        Self { blank, sections }
    }

    fn at(&mut self, at: BlockPos) -> StateId {
        let content = self.sections.entry(at.section()).or_insert_with(|| {
            let mut new = SectionContent::keep(0);
            self.blank.fill(at.section(), &BlockSet::FULL, &mut new);
            new
        });
        content.blocks.get(at.index())
    }
}

#[test]
fn new_chunks_have_the_schematics_that_clearing_gives_back() {
    let tables = tables();
    let mut random = Rng::new(125);
    for _ in 0..30 {
        let settings = settings(&mut random);
        let designs = designs(&settings, &mut random);
        let blank = Blank::new("a", &settings, &tables).unwrap();
        let blank = blank.with_designs("a", &designs, &tables).unwrap();
        assert!(blank.has_contents() && blank.has_beings());
        let chunk = ChunkPos::new(random.below(9).cast_signed() - 4, 3);
        let mut blocks = vec![0; 64 * 256];
        blank.write(chunk, -32, &mut blocks);
        let mut contents = blank.contents(chunk);
        for (part, y) in blocks.chunks(16 * 256).zip(-2..) {
            let mut new = SectionContent::keep(y);
            blank.fill(chunk.section(y), &BlockSet::FULL, &mut new);
            let mut data = Vec::new();
            for only in contents.extract_if(.., |only| only.y == y) {
                assert_eq!(data, Vec::new());
                data = only.block_entities;
            }
            assert_eq!(data, new.block_entities);
            for (block, &state) in BlockIndex::all().zip(part) {
                // Without its data a sign waits for them.
                let has_data = data.iter().any(|entity| entity.block == block);
                let expected = if has_data {
                    0
                } else {
                    new.blocks.get(block).get().into()
                };
                assert_eq!(state, expected);
            }
        }
        assert!(contents.is_empty());
    }
}

#[test]
fn schematics_lie_on_every_side_as_the_specification_says() {
    let tables = tables();
    let mut random = Rng::new(126);
    let settings = AreaSettings::default();
    let designs = designs(&settings, &mut random);
    let blank = Blank::new("a", &settings, &tables).unwrap();
    let plain = Blank::new("a", &settings, &tables).unwrap();
    let blank = blank.with_designs("a", &designs, &tables).unwrap();
    let tile = |clip: &Option<Arc<Clipboard>>| {
        let held = HeldClipboard::new(Arc::clone(clip.as_ref().unwrap()));
        held.tile(&tables.states, Filter::default())
    };
    let [side, crossing, plot] =
        [&designs.sideroad, &designs.intersection, &designs.plot].map(tile);
    // Plots have 42 blocks, roads 7, and cell 1;1 begins with half a road.
    let grid = Grid::new(42, 7, None).unwrap();
    let corner = grid.plot(PlotId::new(1, 1)).min;
    let air = StateId::new(0).unwrap();
    let [mut blank, mut plain] = [&blank, &plain].map(Filled::of);
    for x in -8..60 {
        for z in -8..60 {
            let [u, v] = [x - corner[0], z - corner[1]].map(|at| at.rem_euclid(49));
            for y in 60..67 {
                let expected = match (u < 42, v < 42, y - 62) {
                    (_, _, ..0) => plain.at(BlockPos::new(x, y, z)),
                    (true, true, up @ 0..3) => state(&*plot, [u, up, v]),
                    (false, true, up @ 0..2) => state(&*side, [u - 42, up, v]),
                    // From the north, across the road: r - 1 - x of the file.
                    (true, false, up @ 0..2) => state(&*side, [6 - (v - 42), up, u]),
                    (false, false, up @ 0..2) => state(&*crossing, [u - 42, up, v - 42]),
                    _ => air,
                };
                let at = BlockPos::new(x, y, z);
                assert_eq!(blank.at(at), expected, "{at:?}");
            }
        }
    }
}

#[test]
fn a_claimed_wall_has_its_own_top_and_a_joined_road_no_schematic() {
    let tables = tables();
    let mut random = Rng::new(127);
    let settings = AreaSettings::default();
    let designs = designs(&settings, &mut random);
    let blank = Blank::new("a", &settings, &tables).unwrap();
    let blank = blank.with_designs("a", &designs, &tables).unwrap();
    let wall = BlockPos::new(3, 63, 20);
    assert_eq!(blank.cover(wall.x, wall.z), Cover::Wall);
    let top = |is_claimed| {
        let mut new = SectionContent::keep(3);
        blank.fill_top(is_claimed, wall.section(), &BlockSet::FULL, &mut new);
        new.blocks.get(wall.index())
    };
    assert_eq!(top(false), filled(&blank, wall));
    assert_eq!(top(true), tables.states.parse("sandstone_slab").unwrap());
    let road = BlockPos::new(0, 62, 20);
    let mut new = SectionContent::keep(3);
    blank.fill_as(Cover::Plot, road.section(), &BlockSet::FULL, &mut new);
    let grass = tables.states.parse("grass_block").unwrap();
    assert_eq!(new.blocks.get(road.index()), grass);
}

#[test]
fn beings_stand_where_the_road_is_turned_to_and_keep_their_ids() {
    let tables = tables();
    let settings = AreaSettings::default();
    let designs = designs(&settings, &mut Rng::new(128));
    let blank = Blank::new("a", &settings, &tables).unwrap();
    let blank = blank.with_designs("a", &designs, &tables).unwrap();
    let near = Plan {
        min: [0, 0],
        max: [48, 48],
    };
    let mut beings = blank.beings(&near, |at| {
        (0..49).contains(&at.x) && (0..49).contains(&at.z)
    });
    assert_eq!(
        beings,
        blank.beings(&near, |at| near.min[0] <= at.x
            && at.x < 49
            && (0..49).contains(&at.z))
    );
    beings.sort_by(|one, two| one.pos[0].total_cmp(&two.pos[0]));
    let places: Vec<_> = beings.iter().map(|being| being.pos).collect();
    // West of plot 1;1 the road's first block is -3, east of it 46. South of it the first column
    // of the file is the last row: 52. North of it that is row 3.
    assert_eq!(places, [[5.25, 63.0, 3.5], [46.5, 63.0, 5.25]]);
    assert!(beings.iter().all(is_from_design));
    assert_ne!(beings[0].uuid, beings[1].uuid);
}

#[test]
fn a_schematic_has_to_fit() {
    let tables = tables();
    let mut designs = designs(&AreaSettings::default(), &mut Rng::new(129));
    designs.intersection.clone_from(&designs.sideroad);
    let blank = Blank::new("a", &AreaSettings::default(), &tables).unwrap();
    let misfit = Misfit {
        name: "intersection",
        size: [7, 42],
        wanted: [7, 7],
    };
    let found = blank.with_designs("a", &designs, &tables).unwrap_err();
    assert_eq!(found, misfit);
}
