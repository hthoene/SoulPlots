//! An area with many plots, for benchmarks and tests of memory: all places in the order of
//! `/plot auto`, every eighth plot joined with its neighbour.

use soulkit::pos::BlockPos;
use soulkit::testing::Rng;
use soulplots_core::flag::{self, Value};
use soulplots_core::grid::{Grid, Side, nth};
use soulplots_core::plot::{Plot, Role};
use soulplots_core::set::Plots;
use soulplots_core::view::{Area, AreaNo, View, WorldKey};

pub const KEY: WorldKey = WorldKey {
    index: 0,
    generation: 0,
};

/// The owner of the plot at a place in the order; each has two.
pub fn owner(place: u64) -> u128 {
    let mut random = Rng::new(place / 2);
    u128::from(random.next_u64()) << 64 | u128::from(place / 2)
}

/// A plot with three members and three flags.
#[allow(clippy::unwrap_used, reason = "a failure ends the benchmark or test")]
pub fn plot(place: u64) -> Plot {
    let mut random = Rng::new(!place);
    let mut plot = Plot::new(nth(place), owner(place), 0);
    for role in Role::ALL {
        let member = u128::from(random.next_u64()) << 64 | u128::from(random.next_u64());
        plot.members.put(member, role).unwrap();
    }
    for flag in [flag::PVP, flag::PVE, flag::VEHICLE_USE] {
        let is_on = random.below(2) == 0;
        assert!(plot.flags.set(flag, Value::Switch(is_on)));
    }
    plot
}

/// So many plots with three members and three flags each.
#[allow(clippy::unwrap_used, reason = "a failure ends the benchmark or test")]
pub fn plots(count: u64) -> Plots {
    let mut plots = Plots::new(Grid::new(42, 7, None).unwrap());
    for place in 0..count {
        plots.insert(plot(place)).unwrap();
    }
    plots
}

/// The same as an area of a loaded world, with some of them joined.
#[allow(clippy::unwrap_used, reason = "a failure ends the benchmark or test")]
pub fn view(count: u64) -> (View, AreaNo) {
    let mut plots = plots(count);
    for place in (0..count).step_by(8) {
        // At the outer edge there is no neighbour.
        let _ = plots.join(nth(place), Side::East);
    }
    let mut view = View::default();
    let area = view.insert(Area::new("plots", "plots", plots)).unwrap();
    view.load(KEY, "plots");
    (view, area)
}

/// So many random blocks within the claimed plots, or around 100 players who stand there.
pub fn places(plots: u64, count: usize, near_players: bool) -> Vec<BlockPos> {
    let mut random = Rng::new(2);
    let edge = u32::try_from(plots.isqrt() * 49).unwrap_or(u32::MAX);
    let mut within = |blocks: u32| random.below(blocks).cast_signed() - (blocks / 2).cast_signed();
    let players: Vec<_> = (0..100).map(|_| [within(edge), within(edge)]).collect();
    (0..count)
        .map(|at| {
            let [x, z] = if near_players {
                let [x, z] = players[at % players.len()];
                [x + within(64), z + within(64)]
            } else {
                [within(edge), within(edge)]
            };
            BlockPos::new(x, 64, z)
        })
        .collect()
}
