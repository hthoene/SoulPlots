//! Making roads anew, whatever stands there.

use std::collections::BTreeSet;
use std::sync::Arc;

use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::engine::RecordError;
use souledit_core::op::{ColumnOperation, EntityOperation, Reach, Within};
use souledit_core::world::{Entity, OldWorld};
use soulkit::pos::{BlockBox, BlockPos, ChunkPos};

use super::repaint::HEIGHTS;
use super::sign::Signs;
use super::site::{Column, Site, around};
use crate::blank::{Blank, Cover, columns, is_from_design, layers};
use crate::grid::{Grid, Joins, Plan, PlotId};
use crate::set::Plots;

/// Closer than this to a being of a schematic there is none beside it: it is the one the schematic
/// was made of.
const SAME: f64 = 0.01;

/// Writes the roads and walls of a part of the world as new ones. Roads between joined plots belong
/// to them and stay.
#[derive(Clone, Debug)]
pub(super) struct Roads {
    site: Arc<Site>,
    blank: Arc<Blank>,
    part: Plan,
    /// The highest layer that is written.
    top: i32,
    signs: Arc<Signs>,
    /// Only in these chunks; `None` for all.
    only: Option<BTreeSet<[i32; 2]>>,
}

/// The beings of schematics on these roads: the old ones go, new ones come.
#[derive(Debug)]
pub(super) struct RoadBeings {
    pub roads: Roads,
    pub found: Vec<Entity>,
}

/// The claimed ids in a part of the world and next to it.
pub(super) fn lots_near(plots: &Plots, part: &Plan) -> Vec<(PlotId, Joins)> {
    let grid = plots.grid();
    let within = part.between(0, 0);
    let Some(cells) = grid.cells(&within) else {
        return Vec::new();
    };
    let along = |low: i32, high: i32| low.saturating_sub(1)..=high.saturating_add(1);
    let ids = along(cells.min.x, cells.max.x)
        .flat_map(|x| along(cells.min.z, cells.max.z).map(move |z| PlotId::new(x, z)));
    ids.filter_map(|id| Some((id, plots.joins(id)?))).collect()
}

/// The roads east and south of a plot, with their crossing. The plot itself lies between them.
pub fn roads_beside(grid: &Grid, id: PlotId) -> Plan {
    let mut part = grid.plot(id);
    part.max = part.max.map(|at| at.saturating_add(grid.road()));
    part
}

/// Whether a column is a road or wall of the area. Beyond its end nothing is one.
fn is_road(column: Column) -> bool {
    column.is_in_area && column.now != Cover::Plot
}

impl Roads {
    /// `height` is how many layers of air come above the ground; `None` for all of them.
    pub fn new(
        site: Arc<Site>,
        blank: Arc<Blank>,
        part: Plan,
        height: Option<u32>,
        signs: Signs,
        only: Option<BTreeSet<[i32; 2]>>,
    ) -> Self {
        let top = height.map_or(HEIGHTS[1], |height| {
            blank.roads_to().saturating_add_unsigned(height)
        });
        Self {
            site,
            blank,
            part,
            top,
            signs: Arc::new(signs),
            only,
        }
    }

    /// Whether there is anything for [`RoadBeings`] to do.
    pub fn has_beings(&self) -> bool {
        self.blank.has_beings()
    }

    /// How many blocks are written, about.
    pub fn size(&self) -> u64 {
        let [x, z] =
            [0, 1].map(|axis| u64::from(self.part.max[axis].abs_diff(self.part.min[axis])) + 1);
        let height = u64::from(self.top.abs_diff(self.blank.heights()[0])) + 1;
        x.saturating_mul(z).saturating_mul(height)
    }

    fn has(&self, at: BlockPos) -> bool {
        let Plan { min, max } = self.part;
        (min[0]..=max[0]).contains(&at.x) && (min[1]..=max[1]).contains(&at.z)
    }

    /// Whether a block belongs to a road that is made anew.
    fn is_road(&self, at: BlockPos) -> bool {
        let chunk = at.section().chunk();
        let is_asked = |only: &BTreeSet<_>| only.contains(&[chunk.x, chunk.z]);
        self.only.as_ref().is_none_or(is_asked)
            && self.has(at)
            && is_road(self.site.column(at.x, at.z))
    }
}

impl ColumnOperation for Roads {
    fn bounds(&self) -> BlockBox {
        self.part.between(self.blank.heights()[0], self.top)
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let mut chunks: Vec<_> = self.bounds().chunks().collect();
        if let Some(only) = &self.only {
            chunks.retain(|chunk| only.contains(&[chunk.x, chunk.z]));
        }
        let (grid, extent) = (self.site.grid(), self.site.extent());
        chunks.retain(|chunk| {
            // Most chunks of large plots have no road at all.
            let bounds = chunk.section(0).bounds();
            let (first, last) = (bounds.min(), bounds.max());
            if let Some(Plan { min, max }) = extent
                && (last.x < min[0] || last.z < min[1] || first.x > max[0] || first.z > max[1])
            {
                return false;
            }
            let is_road =
                |axis, from: i32| (0..16).any(|step| grid.from_plot(axis, from + step) != 0);
            is_road(0, first.x) || is_road(1, first.z)
        });
        Some(chunks)
    }

    fn reach(&self) -> Reach {
        Reach::NONE
    }

    fn compute(&self, at: ChunkPos, old: &dyn OldWorld, new: &mut [SectionContent]) {
        let all = self.site.columns(at);
        let first = at.section(0).bounds().min();
        let part = columns(|column| {
            let [x, z] = [column % 16, column / 16].map(|step| i32::try_from(step).unwrap_or(0));
            self.has(first.offset([x, 0, z]))
        });
        let within = |mut set: BlockSet| {
            set.intersect(&part);
            set
        };
        let covers = [Cover::Wall, Cover::Road].map(|cover| {
            let is_it = |column: &Column| is_road(*column) && column.now == cover;
            (cover, within(all.pick(is_it)))
        });
        let claimed = within(all.pick(|column| column.now == Cover::Wall && column.is_claimed));
        for section in &mut *new {
            let place = at.section(section.y);
            let heights = layers(place, i32::MIN, self.top);
            for (cover, set) in &covers {
                let mut set = set.clone();
                set.intersect(&heights);
                self.blank.fill_as(*cover, place, &set, section);
            }
            self.blank.fill_top(true, place, &claimed, section);
        }
        self.signs.put(at, &all, &self.blank, old, new);
    }
}

impl EntityOperation for RoadBeings {
    fn within(&self) -> Within {
        let chunks = self.roads.chunks().unwrap_or_default();
        let chunks = chunks.iter().map(|chunk| [chunk.x, chunk.z]).collect();
        Within::Blocks(around(&chunks, HEIGHTS[0], HEIGHTS[1]))
    }

    fn found(&mut self, entities: Vec<Entity>) {
        self.found = entities;
        self.found.retain(|being| self.roads.is_road(being.block()));
    }

    fn removed(&mut self) -> Result<Vec<Entity>, RecordError> {
        let (gone, stays) = std::mem::take(&mut self.found)
            .into_iter()
            .partition(is_from_design);
        self.found = stays;
        Ok(gone)
    }

    fn added(&mut self) -> Result<Vec<Entity>, RecordError> {
        let roads = &self.roads;
        let mut beings = roads.blank.beings(&roads.part, |at| roads.is_road(at));
        beings.retain(|being| {
            let is_same = |other: &Entity| {
                let mut far = being.pos.iter().zip(&other.pos);
                far.all(|(one, two)| (one - two).abs() < SAME)
            };
            !self.found.iter().any(is_same)
        });
        Ok(beings)
    }
}
