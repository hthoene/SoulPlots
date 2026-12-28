//! Making the ground anew that nobody owns, whatever stands there.

use std::collections::BTreeSet;
use std::sync::Arc;

use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::common::shared::Failure;
use souledit_core::engine::RecordError;
use souledit_core::op::{ColumnOperation, EntityOperation, Reach, Within};
use souledit_core::world::{Entity, OldWorld};
use soulkit::pos::{BlockBox, BlockPos, ChunkPos};

use super::natural::Ground;
use super::repaint::HEIGHTS;
use super::roads::lots_near;
use super::site::Site;
use crate::blank::{Cover, columns};
use crate::grid::{Grid, Plan, PlotId};
use crate::set::Plots;

/// The wall of a claimed plot and its sign lie so far outside of it.
const BESIDE: i32 = 2;

/// Writes plots, roads and walls without an owner in a part of the world as new ones.
#[derive(Clone, Debug)]
pub(super) struct Unowned {
    site: Arc<Site>,
    ground: Arc<Ground>,
    part: Plan,
    /// What belongs to plots that were claimed when it began, and stays.
    owned: Arc<[Plan]>,
    /// Only in these chunks; `None` for all.
    only: Option<BTreeSet<[i32; 2]>>,
}

/// All beings but players go from this ground, and those of schematics come.
#[derive(Debug)]
pub(super) struct UnownedBeings {
    pub ground: Unowned,
    pub found: Vec<Entity>,
}

/// The blocks that belong to a claimed plot: its cell, and at narrow roads its walls and sign.
pub(super) fn owned(grid: &Grid, id: PlotId) -> Plan {
    let (cell, plot) = (grid.whole_cell(id), grid.plot(id));
    Plan {
        min: [0, 1].map(|axis| cell.min[axis].min(plot.min[axis].saturating_sub(BESIDE))),
        max: [0, 1].map(|axis| cell.max[axis].max(plot.max[axis].saturating_add(BESIDE))),
    }
}

fn has(plan: &Plan, x: i32, z: i32) -> bool {
    let Plan { min, max } = plan;
    (min[0]..=max[0]).contains(&x) && (min[1]..=max[1]).contains(&z)
}

impl Unowned {
    pub fn new(
        plots: &Plots,
        ground: Arc<Ground>,
        part: Plan,
        stays: &dyn Fn(PlotId) -> bool,
        only: Option<BTreeSet<[i32; 2]>>,
    ) -> Self {
        let lots = lots_near(plots, &part);
        let owned = lots
            .iter()
            .filter(|&&(id, _)| stays(id))
            .map(|&(id, _)| owned(plots.grid(), id));
        Self {
            owned: owned.collect(),
            site: Arc::new(Site::new(plots, &lots)),
            ground,
            part,
            only,
        }
    }

    /// How many blocks are written at most.
    pub fn size(&self) -> u64 {
        let along = |axis: usize| u64::from(self.part.max[axis].abs_diff(self.part.min[axis])) + 1;
        along(0) * along(1) * super::job::height(self.ground.blank(), HEIGHTS)
    }

    fn is_asked(&self, chunk: ChunkPos) -> bool {
        let only = self.only.as_ref();
        only.is_none_or(|only| only.contains(&[chunk.x, chunk.z]))
    }

    /// Whether a block belongs to nobody.
    fn is_free(&self, at: BlockPos) -> bool {
        self.is_asked(at.section().chunk())
            && has(&self.part, at.x, at.z)
            && !self.owned.iter().any(|plan| has(plan, at.x, at.z))
    }

    /// The columns of a chunk that belong to nobody, as blocks of any of its sections.
    pub fn free(&self, chunk: ChunkPos) -> BlockSet {
        let bounds = chunk.section(0).bounds();
        let (first, last) = (bounds.min(), bounds.max());
        let all = Plan {
            min: [first.x, first.z],
            max: [last.x, last.z],
        };
        let near: Vec<_> = self.owned.iter().filter(|plan| plan.meets(&all)).collect();
        columns(|column| {
            let [x, z] = [column % 16, column / 16].map(|step| i32::try_from(step).unwrap_or(0));
            let (x, z) = (first.x + x, first.z + z);
            has(&self.part, x, z) && !near.iter().any(|plan| has(plan, x, z))
        })
    }
}

impl ColumnOperation for Unowned {
    fn bounds(&self) -> BlockBox {
        self.part.between(HEIGHTS[0], HEIGHTS[1])
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let mut chunks: Vec<_> = self.part.between(0, 0).chunks().collect();
        chunks.retain(|&chunk| self.is_asked(chunk) && !self.free(chunk).is_empty());
        Some(chunks)
    }

    fn reach(&self) -> Reach {
        Reach {
            biomes: true,
            ..Reach::NONE
        }
    }

    fn failure(&self) -> Option<&Failure> {
        self.ground.failure()
    }

    fn compute(&self, at: ChunkPos, _: &dyn OldWorld, new: &mut [SectionContent]) {
        let (all, free) = (self.site.columns(at), self.free(at));
        let covers = Cover::ALL.map(|cover| {
            let mut set = all.pick(|column| column.is_in_area && column.now == cover);
            set.intersect(&free);
            (cover, set)
        });
        self.ground.lay(at, &covers, new);
        if !self.ground.has_roads() {
            return;
        }
        for section in &mut *new {
            let place = at.section(section.y);
            for (_, set) in covers.iter().filter(|(cover, _)| *cover == Cover::Wall) {
                self.ground.blank().fill_wall(false, place, set, section);
            }
        }
    }
}

impl EntityOperation for UnownedBeings {
    fn within(&self) -> Within {
        Within::Blocks(self.ground.bounds())
    }

    fn found(&mut self, entities: Vec<Entity>) {
        self.found = entities;
    }

    fn removed(&mut self) -> Result<Vec<Entity>, RecordError> {
        let mut found = std::mem::take(&mut self.found);
        found.retain(|being| self.ground.is_free(being.block()));
        Ok(found)
    }

    fn added(&mut self) -> Result<Vec<Entity>, RecordError> {
        let Unowned { part, ground, .. } = &self.ground;
        Ok(ground.blank().beings(part, |at| self.ground.is_free(at)))
    }
}
