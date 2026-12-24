//! Comparing an area somebody else has generated with the ground its settings give. If they differ,
//! giving up a plot would leave a hole or a hill among the old ones.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use souledit_core::common::state::StateId;
use soulkit::pos::{BlockPos, ChunkPos};

use crate::blank::{Blank, Cover};
use crate::grid::{Plan, PlotId};
use crate::set::{Place, Plots};
use crate::view::Area;

/// Enough to know it.
const CHUNKS: usize = 64;
/// Of a hundred columns of a road so many may have been changed since. Players cannot build there.
const ROAD: u64 = 5;
/// The same for walls, where narrow roads have nothing else: players give them other blocks.
const WALL: u64 = 50;

/// Compares roads and walls in some chunks around claimed plots.
#[derive(Debug)]
pub struct Likeness {
    plots: Plots,
    blank: Arc<Blank>,
    chunks: Vec<ChunkPos>,
    compared: Compared,
}

/// What has been compared so far: columns, and those that differ.
#[derive(Debug, Default)]
struct Compared {
    road: [AtomicU64; 2],
    wall: [AtomicU64; 2],
}

impl Likeness {
    /// Nothing is compared yet.
    pub fn new(area: &Area, blank: Arc<Blank>) -> Self {
        let (plots, grid) = (&area.plots, area.plots.grid());
        let step = plots.len().div_ceil(CHUNKS).max(1);
        let claimed = plots.iter().step_by(step).map(|(_, plot)| plot.id());
        // Somebody may have left all plots.
        let extent = grid.extent();
        let from = extent.map_or(PlotId::new(-1, -1), |_| grid.limits().min);
        let first = (0..3).flat_map(|x| (0..3).map(move |z| PlotId::new(from.x + x, from.z + z)));
        let ids = claimed.chain(first.filter(|id| grid.limits().has(*id)));
        // The original leaves chunks at the edge of an area inside of a world as they were.
        let is_inside = |&(x, z): &(i32, i32)| {
            extent.is_none_or(|Plan { min, max }| {
                let chunk = ChunkPos::new(x, z).section(0).bounds();
                let (first, last) = (chunk.min(), chunk.max());
                min[0] <= first.x && min[1] <= first.z && last.x <= max[0] && last.z <= max[1]
            })
        };
        let chunks: BTreeSet<_> = ids
            .map(|id| {
                let [x, z] = grid.whole_cell(id).min;
                (x >> 4, z >> 4)
            })
            .filter(is_inside)
            .take(CHUNKS)
            .collect();
        Self {
            plots: plots.clone(),
            chunks: chunks.iter().map(|&(x, z)| ChunkPos::new(x, z)).collect(),
            blank,
            compared: Compared::default(),
        }
    }

    /// Where to look.
    pub fn chunks(&self) -> &[ChunkPos] {
        &self.chunks
    }

    /// Compares a chunk; `block` says what stands where, `None` if that is not known.
    pub fn look(&self, chunk: ChunkPos, block: impl Fn(BlockPos) -> Option<StateId>) {
        let first = chunk.section(0).bounds().min();
        for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (first.x + x, first.z + z))) {
            let Some((top, is_wall)) = self.top(x, z) else {
                continue;
            };
            let counts = if is_wall {
                &self.compared.wall
            } else {
                &self.compared.road
            };
            let at = |up: i32| BlockPos::new(x, top + up, z);
            let own = |up: i32| self.blank.state(at(up));
            let [Some(below), Some(highest), Some(above)] = [-1, 0, 1].map(|up| block(at(up)))
            else {
                continue;
            };
            // What goes on further up was higher. Anything else may lie there, such as snow.
            let is_buried = above == highest && above != own(1);
            let is_other = is_buried || highest != own(0) || below != own(-1);
            counts[0].fetch_add(1, Ordering::Relaxed);
            counts[1].fetch_add(u64::from(is_other), Ordering::Relaxed);
        }
    }

    /// Whether the ground is the same, as far as it was compared. Nothing differs where nothing was
    /// generated.
    pub fn is_alike(&self) -> bool {
        let [road, wall] = [&self.compared.road, &self.compared.wall]
            .map(|counts| counts.each_ref().map(|count| count.load(Ordering::Relaxed)));
        let fits = |[all, other]: [u64; 2], most: u64| other * 100 <= all * most;
        if road[0] > 0 {
            fits(road, ROAD)
        } else {
            fits(wall, WALL)
        }
    }

    /// The highest layer of a column to compare, and whether it is a wall; `None` if it belongs to a
    /// plot. What lies on a wall shows whether somebody owns the plot, so it does not count.
    fn top(&self, x: i32, z: i32) -> Option<(i32, bool)> {
        if self.plots.place(x, z) != Place::Road {
            return None;
        }
        match self.blank.cover(x, z) {
            Cover::Plot => None,
            Cover::Road => Some((self.blank.surface(x, z), false)),
            Cover::Wall => Some((self.blank.levels().wall, true)),
        }
    }
}
