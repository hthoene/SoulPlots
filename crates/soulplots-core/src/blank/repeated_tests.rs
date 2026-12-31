//! The description of a cell, read as the server reads it.

use serde_json::Value;
use souledit_core::common::state::StateId;
use soulkit::pos::{BlockPos, ChunkPos};
use soulkit::testing::Rng;

use super::repeated::Mix;
use super::*;
use crate::settings::AreaSettings;

fn scramble(value: u64) -> u64 {
    let value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// The block the server puts at a place, by its documentation; `None` for air.
fn at(description: &Value, lowest: i32, place: BlockPos) -> Option<String> {
    let number = |value: &Value| value.as_i64().unwrap();
    let along = |axis: usize, at: i32| {
        let from = i64::from(at) - number(&description["offset"][axis]);
        from.rem_euclid(number(&description["size"][axis]))
    };
    let (mut x, mut z) = (along(0, place.x), along(1, place.z));
    let mut rows = description["rows"].as_array().unwrap().iter();
    let row = rows.find(|row| {
        z -= number(&row["repeat"]);
        z < 0
    });
    let mut columns = row.unwrap()["columns"].as_array().unwrap().iter();
    let column = columns.find(|part| {
        x -= number(&part[0]);
        x < 0
    });
    let column = usize::try_from(number(&column.unwrap()[1])).unwrap();
    let mut height = i64::from(place.y) - i64::from(lowest);
    let mut layers = description["columns"][column]["layers"]
        .as_array()
        .unwrap()
        .iter();
    let layer = layers.find(|layer| {
        height -= number(&layer["height"]);
        height < 0
    })?;
    if let Some(block) = layer["block"].as_str() {
        return Some(block.to_owned());
    }
    let mix = layer["mix"].as_array().unwrap();
    let total: i64 = mix.iter().map(|part| number(&part[1])).sum();
    let mut hash = scramble(number(&layer["seed"]).cast_unsigned());
    for at in [place.x, place.z, place.y] {
        hash = scramble(hash ^ i64::from(at).cast_unsigned());
    }
    let mut left = (((hash >> 32) * total.cast_unsigned()) >> 32).cast_signed();
    let mut mix = mix.iter();
    let block = mix.find(|part| {
        left -= number(&part[1]);
        left < 0
    });
    Some(block.unwrap()[0].as_str().unwrap().to_owned())
}

#[test]
fn a_mixture_picks_as_the_server_documents_it() {
    // The examples of the documentation, by the numbers of the three blocks.
    let pick = |seed: i64, place: [i32; 3]| {
        let shares = [(1, 50.0), (2, 30.0), (3, 20.0)];
        let shares = shares.map(|(id, share)| (StateId::new(id).unwrap(), share));
        let mix = Mix::new(seed.cast_unsigned(), &shares);
        mix.at(BlockPos::new(place[0], place[1], place[2])).get()
    };
    assert_eq!(pick(7, [0, 0, 0]), 1);
    assert_eq!(pick(7, [1, 0, 0]), 1);
    assert_eq!(pick(7, [0, 8, 0]), 2);
    assert_eq!(pick(7, [-1, -53, -1]), 3);
    assert_eq!(pick(7, [29_999_999, 200, -29_999_999]), 1);
    assert_eq!(pick(-3, [100, 64, -250]), 3);
}

#[test]
fn the_server_makes_the_ground_that_clearing_gives_back() {
    let tables = tables();
    let mut random = Rng::new(138);
    for round in 0..40 {
        let mut settings = AreaSettings::default();
        let mut below = |end: u32| random.below(end);
        settings.plot.size = 2 + below(30);
        settings.road.width = below(9);
        settings.plot.height = -60 + below(70).cast_signed();
        settings.wall.height = -60 + below(70).cast_signed();
        settings.road.height = -60 + below(70).cast_signed();
        settings.wall.place_top_block = below(2) == 0;
        settings.plot.bedrock = below(2) == 0;
        "stone:70,andesite:30".clone_into(&mut settings.plot.filling);
        "33.3%andesite,stone_slab,1.5%stone".clone_into(&mut settings.road.block);
        let mut blank = Blank::mixed("a", &settings, &tables, Mixing::Server).unwrap();
        if round % 2 == 0 && settings.road.width > 1 {
            let [wide, long] = blank.grid().size();
            let road = blank.grid().road();
            let designs = Designs {
                sideroad: Some(clip([road, 5, long], &mut random, None)),
                plot: (round % 4 == 0).then(|| clip([wide, 3, long], &mut random, None)),
                ..Designs::default()
            };
            blank = blank.with_designs("a", &designs, &tables).unwrap();
        }
        let lowest = settings.world.min_gen_height - 7;
        let text = blank.describe(lowest, &tables).unwrap();
        let description: Value = serde_json::from_str(&text).unwrap();
        let mut below = |end: u32| random.below(end).cast_signed();
        let chunk = ChunkPos::new(below(200) - 100, below(200) - 100);
        let mut blocks = vec![0; 100 * 256];
        blank.write(chunk, lowest, &mut blocks);
        let corner = chunk.section(0).bounds().min();
        for (number, state) in (0..).zip(blocks) {
            let place = corner.offset([number % 16, number / 256 + lowest, number / 16 % 16]);
            let expected = tables.states.text(StateId::new(state).unwrap()).to_string();
            let found = at(&description, lowest, place);
            let found = found.unwrap_or_else(|| "minecraft:air".to_owned());
            assert_eq!(found, expected, "round {round} at {place:?}");
        }
    }
}

#[test]
fn what_the_server_cannot_repeat_is_refused() {
    let tables = tables();
    let mut settings = AreaSettings::default();
    settings.plot.size = 1018;
    settings.road.width = 7;
    let blank = Blank::mixed("a", &settings, &tables, Mixing::Server).unwrap();
    assert_eq!(blank.describe(-64, &tables), Err(Unrepeatable::Wide));
    settings.plot.size = 1017;
    let blank = Blank::mixed("a", &settings, &tables, Mixing::Server).unwrap();
    assert!(blank.describe(-64, &tables).unwrap().len() < 4096);
}
