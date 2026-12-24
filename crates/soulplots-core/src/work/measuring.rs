//! Measuring how much work is in a plot, for [`analysis`](crate::analysis).

use std::sync::{Arc, Mutex, PoisonError};

use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::common::state::{BlockId, Direction, Fact, StateId};
use souledit_core::common::tables::Tables;
use souledit_core::op::{ColumnOperation, Reach};
use souledit_core::world::OldWorld;
use soulkit::pos::{BlockBox, ChunkPos};

use super::repaint::HEIGHTS;
use super::site::{Scope, Site, around};
use crate::analysis::{Sums, Values};
use crate::blank::{Blank, Cover};
use crate::grid::Joins;
use crate::plot::Plot;
use crate::view::Area;

/// Columns of a chunk.
const COLUMNS: usize = 256;

/// Looks at all columns of a plot, those of its former road included. It changes nothing. Sides that lie in
/// another chunk are not counted, so that none has to be read for them.
#[derive(Debug)]
pub struct Measuring {
    site: Arc<Site>,
    blank: Arc<Blank>,
    tables: Tables,
    chunks: Vec<ChunkPos>,
    measured: Measured,
}

/// What was measured so far.
#[derive(Clone, Debug, Default)]
pub struct Measured(Arc<Mutex<Sums>>);

impl Measured {
    /// The values of the columns so far. Chunks that were never generated are left out.
    pub fn values(&self) -> Values {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
    }
}

/// What a column has.
#[derive(Clone, Debug, Default)]
struct Column {
    changes: u32,
    faces: u32,
    air: u32,
    states: Vec<StateId>,
    blocks: Vec<Option<BlockId>>,
}

impl Column {
    fn numbers(&self) -> [u32; 5] {
        let count = |length: usize| u32::try_from(length).unwrap_or(u32::MAX);
        [
            self.changes,
            self.faces,
            count(self.states.len()),
            self.air,
            count(self.blocks.len()),
        ]
    }
}

impl Measuring {
    /// The operation, and where it writes what it finds.
    pub fn new(area: &Area, plot: &Plot, blank: Arc<Blank>, tables: &Tables) -> (Self, Measured) {
        let lots = plot
            .lots()
            .iter()
            .map(|lot| (lot.id(), area.plots.joins(lot.id()).unwrap_or_default()));
        let site = Site::new(&area.plots, &lots.collect::<Vec<(_, Joins)>>());
        let chunks = site.chunks(Scope::Whole).into_iter();
        let measured = Measured::default();
        let measuring = Self {
            chunks: chunks.map(|[x, z]| ChunkPos::new(x, z)).collect(),
            site: Arc::new(site),
            blank,
            tables: tables.clone(),
            measured: measured.clone(),
        };
        (measuring, measured)
    }

    /// The blocks of the columns in a section, one layer after the other.
    fn count(
        &self,
        section: &SectionContent,
        ground: &SectionContent,
        within: &BlockSet,
        columns: &mut [Column],
    ) {
        let air = self.tables.states.with_fact(Fact::Air);
        // Most sections are air from bottom to top, or the ground nobody has touched.
        if let Some(state) = section.blocks.as_uniform()
            && air.contains(state)
            && ground.blocks.as_uniform() == Some(state)
        {
            for block in within.iter().take_while(|block| block.get() < COLUMNS) {
                let column = &mut columns[block.get()];
                column.air += 16;
                self.note(column, state);
            }
            return;
        }
        for block in within.iter() {
            let column = &mut columns[block.get() % COLUMNS];
            let state = section.blocks.get(block);
            column.changes += u32::from(state != ground.blocks.get(block));
            column.air += u32::from(air.contains(state));
            self.note(column, state);
        }
    }

    fn note(&self, column: &mut Column, state: StateId) {
        if column.states.contains(&state) {
            return;
        }
        column.states.push(state);
        let block = self.tables.states.id_of(state);
        if !column.blocks.contains(&block) {
            column.blocks.push(block);
        }
    }
}

impl ColumnOperation for Measuring {
    fn bounds(&self) -> BlockBox {
        let chunks = self.chunks.iter().map(|chunk| [chunk.x, chunk.z]);
        around(&chunks.collect(), HEIGHTS[0], HEIGHTS[1])
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        Some(self.chunks.clone())
    }

    fn reach(&self) -> Reach {
        Reach::NONE
    }

    fn compute(&self, at: ChunkPos, old: &dyn OldWorld, new: &mut [SectionContent]) {
        let columns = self.site.columns(at);
        let within = columns.pick(|column| column.is_inside && column.now == Cover::Plot);
        if within.is_empty() {
            return;
        }
        let air = self.tables.states.with_fact(Fact::Air);
        let mut found = vec![Column::default(); COLUMNS];
        let sections: Vec<_> = new
            .iter()
            .filter_map(|section| old.section(at.section(section.y)))
            .collect();
        let empty: Vec<BlockSet> = sections
            .iter()
            .map(|section| {
                let palette = section.blocks.palette();
                let is_air = |index: u16| {
                    let state = palette.get(usize::from(index));
                    state.is_some_and(|state| air.contains(*state))
                };
                match (section.blocks.as_uniform(), section.blocks.indices()) {
                    (None, Some(indices)) => BlockSet::from_indices(indices, is_air),
                    _ if is_air(0) => BlockSet::FULL,
                    _ => BlockSet::EMPTY,
                }
            })
            .collect();
        for (number, section) in sections.iter().enumerate() {
            let place = at.section(section.y);
            let mut ground = SectionContent::keep(section.y);
            self.blank.fill(place, &within, &mut ground);
            self.count(section, &ground, &within, &mut found);

            let own = &empty[number];
            let mut solid = within.clone();
            solid.subtract(own);
            if solid.is_empty() {
                continue;
            }
            for to in Direction::ALL {
                let from = to.opposite();
                let mut beside = own.stepped(from);
                let next = match to {
                    Direction::Up => empty.get(number + 1),
                    Direction::Down => number.checked_sub(1).and_then(|below| empty.get(below)),
                    _ => None,
                };
                if let Some(next) = next {
                    beside.unite(&next.leaving(from));
                }
                beside.intersect(&solid);
                for block in beside.iter() {
                    found[block.get() % COLUMNS].faces += 1;
                }
            }
        }
        let mut sums = Sums::default();
        for block in within.iter().take_while(|block| block.get() < COLUMNS) {
            sums.add(found[block.get()].numbers());
        }
        let mut all = self
            .measured
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        all.unite(&sums);
    }
}
