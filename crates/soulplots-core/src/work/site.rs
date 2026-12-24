//! Where a work is: its plots with the roads and walls around them, as they were and as they are.

use std::array;
use std::collections::{BTreeSet, HashMap};

use souledit_core::common::section::BlockSet;
use soulkit::pos::{BlockBox, BlockIndex, BlockPos, ChunkPos};

use super::repaint::HEIGHTS;
use crate::blank::{Cover, columns};
use crate::grid::{Grid, Joins, Part, Plan, PlotId, Side};
use crate::set::Plots;

/// Columns along a chunk with one more on each side.
const WIDE: usize = 18;

/// The column belongs to a plot now, or did before the work.
const NOW: u8 = 1;
const WAS: u8 = 2;
/// That plot is one of the work.
const OURS: u8 = 4;
/// It has an owner now.
const CLAIMED: u8 = 8;
/// It lies in the area.
const IN: u8 = 16;

/// The cells of a work and those around them.
#[derive(Debug)]
pub(super) struct Site {
    grid: Grid,
    cells: HashMap<PlotId, Cell>,
    lots: Vec<PlotId>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    was: Joins,
    now: Joins,
    is_claimed: bool,
    is_ours: bool,
}

/// Which columns a work changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    /// All of its plots and their walls.
    Whole,
    /// What belongs to something else than before, such as the road between joined plots.
    Changed,
    /// Only the tops of the walls.
    Walls,
    /// Nothing but signs.
    Signs,
    /// Everything in the area.
    Area,
}

/// A column of blocks.
#[derive(Clone, Copy, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each says something of its own about the column"
)]
pub(super) struct Column {
    pub was: Cover,
    pub now: Cover,
    /// In a plot of the work, before or after it.
    pub is_inside: bool,
    /// Next to a column inside.
    pub is_beside: bool,
    /// Next to a plot that has an owner now.
    pub is_claimed: bool,
    /// In a plot and next to a column outside of all plots.
    pub is_edge: bool,
    /// In the area. Nothing is ever changed outside of it.
    pub is_in_area: bool,
}

/// The columns of a chunk, x first.
pub(super) struct Columns([Column; 256]);

impl Columns {
    pub fn of(&self, at: BlockPos) -> Column {
        self.0[BlockIndex::at(at.x, 0, at.z).get() % self.0.len()]
    }

    /// Those that `is_in` takes, as blocks of any section of the chunk.
    pub fn pick(&self, is_in: impl Fn(&Column) -> bool) -> BlockSet {
        columns(|at| is_in(&self.0[at]))
    }
}

impl Site {
    /// The site of a work on these ids. With them stands which parts of the road around them
    /// belonged to them before the work; what does now, `plots` says.
    pub fn new(plots: &Plots, lots: &[(PlotId, Joins)]) -> Self {
        let mut cells = HashMap::new();
        for &(id, _) in lots {
            for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
                let id = PlotId::new(id.x.saturating_add(x), id.z.saturating_add(z));
                cells.entry(id).or_insert_with(|| {
                    let now = plots.joins(id);
                    Cell {
                        was: now.unwrap_or_default(),
                        now: now.unwrap_or_default(),
                        is_claimed: now.is_some(),
                        is_ours: false,
                    }
                });
            }
        }
        for &(id, was) in lots {
            let cell = cells.entry(id).or_default();
            (cell.was, cell.is_ours) = (was, true);
        }
        Self {
            grid: *plots.grid(),
            cells,
            lots: lots.iter().map(|&(id, _)| id).collect(),
        }
    }

    pub const fn grid(&self) -> &Grid {
        &self.grid
    }

    /// The box around its plots, from the lowest layer to the highest one.
    pub fn ground(&self) -> BlockBox {
        let plans = self.lots.iter().map(|&id| self.grid.plot(id));
        let boxes = plans.map(|Plan { min, max }| {
            BlockBox::new(
                BlockPos::new(min[0], HEIGHTS[0], min[1]),
                BlockPos::new(max[0], HEIGHTS[1], max[1]),
            )
        });
        let nowhere = BlockPos::new(0, 0, 0);
        boxes
            .reduce(|one, two| one.union(&two))
            .unwrap_or_else(|| BlockBox::new(nowhere, nowhere))
    }

    fn cell(&self, id: PlotId) -> Cell {
        self.cells.get(&id).copied().unwrap_or_default()
    }

    /// What a column is, as bits.
    fn look(&self, x: i32, z: i32, last: &mut Option<(PlotId, Cell)>) -> u8 {
        let Some((id, part)) = self.grid.find(x, z) else {
            return 0;
        };
        let cell = match *last {
            Some((known, cell)) if known == id => cell,
            _ => self.cell(id),
        };
        *last = Some((id, cell));
        let (is_now, was) = (cell.now.has(part), cell.was.has(part));
        let bit = |is_set: bool, bit: u8| if is_set { bit } else { 0 };
        IN | bit(is_now, NOW)
            | bit(was, WAS)
            | bit(cell.is_ours && (is_now || was), OURS)
            | bit(cell.is_claimed && is_now, CLAIMED)
    }

    /// One column.
    pub fn column(&self, x: i32, z: i32) -> Column {
        let mut last = None;
        column(array::from_fn(|at| {
            let [dx, dz] = [at % 3, at / 3].map(|step| step.cast_signed_i32() - 1);
            self.look(x.saturating_add(dx), z.saturating_add(dz), &mut last)
        }))
    }

    /// The columns of a chunk.
    pub fn columns(&self, chunk: ChunkPos) -> Columns {
        let first = chunk.section(0).bounds().min();
        let mut last = None;
        let wide: [u8; WIDE * WIDE] = array::from_fn(|at| {
            let [x, z] = [at % WIDE, at / WIDE].map(|step| step.cast_signed_i32() - 1);
            let (x, z) = (first.x.saturating_add(x), first.z.saturating_add(z));
            self.look(x, z, &mut last)
        });
        Columns(array::from_fn(|at| {
            let corner = at / 16 * WIDE + at % 16;
            column(array::from_fn(|at| wide[corner + at / 3 * WIDE + at % 3]))
        }))
    }

    /// The parts of the plots of the work, before or after it, that lie in its scope.
    fn plans(&self, scope: Scope) -> impl Iterator<Item = Plan> {
        let sides = Side::ALL.into_iter();
        let parts = sides.flat_map(|side| [Part::Side(side), Part::Corner(side)]);
        let parts: Vec<Part> = parts.chain([Part::Plot]).collect();
        self.lots.iter().flat_map(move |&id| {
            let cell = self.cell(id);
            let wanted = move |part: &Part| match scope {
                Scope::Changed => cell.was.has(*part) != cell.now.has(*part),
                Scope::Whole | Scope::Walls => cell.was.has(*part) || cell.now.has(*part),
                Scope::Signs | Scope::Area => false,
            };
            let parts: Vec<Part> = parts.iter().copied().filter(wanted).collect();
            parts
                .into_iter()
                .filter_map(move |part| self.grid.part(id, part))
        })
    }

    /// The blocks of the area; `None` if it has no end.
    pub fn extent(&self) -> Option<Plan> {
        self.grid.extent()
    }

    /// The chunks in the scope of the work, walls included.
    pub fn chunks(&self, scope: Scope) -> BTreeSet<[i32; 2]> {
        let mut chunks = BTreeSet::new();
        let mut put = |plan: Plan| {
            let chunk = |at: i32| at >> 4;
            for x in chunk(plan.min[0])..=chunk(plan.max[0]) {
                chunks.extend((chunk(plan.min[1])..=chunk(plan.max[1])).map(|z| [x, z]));
            }
        };
        for plan in self.plans(scope) {
            let wide = Plan {
                min: plan.min.map(|at| at.saturating_sub(1)),
                max: plan.max.map(|at| at.saturating_add(1)),
            };
            if scope != Scope::Walls {
                put(wide);
                continue;
            }
            let Plan { min, max } = wide;
            for (from, to) in [
                (min, [max[0], min[1]]),
                (min, [min[0], max[1]]),
                ([max[0], min[1]], max),
                ([min[0], max[1]], max),
            ] {
                put(Plan { min: from, max: to });
            }
        }
        chunks
    }

    /// How many columns lie in its scope, about.
    pub fn count(&self, scope: Scope) -> u64 {
        let all = self.extent().filter(|_| scope == Scope::Area);
        let plans = self.plans(scope).chain(all).map(|plan| {
            let [x, z] = [0, 1].map(|axis| u64::from(plan.max[axis].abs_diff(plan.min[axis])) + 1);
            if scope == Scope::Walls {
                2 * (x + z)
            } else {
                x * z
            }
        });
        plans.sum()
    }
}

/// A box around these chunks, from one height to another.
pub(super) fn around(chunks: &BTreeSet<[i32; 2]>, low: i32, high: i32) -> BlockBox {
    let boxes = chunks.iter().map(|&[x, z]| {
        let bounds = ChunkPos::new(x, z).section(0).bounds();
        let (min, max) = (bounds.min(), bounds.max());
        BlockBox::new(
            BlockPos::new(min.x, low, min.z),
            BlockPos::new(max.x, high, max.z),
        )
    });
    let nowhere = BlockPos::new(0, low, 0);
    boxes
        .reduce(|one, two| one.union(&two))
        .unwrap_or_else(|| BlockBox::new(nowhere, nowhere))
}

/// A column from the bits of itself and those around it, itself in the middle.
fn column(around: [u8; 9]) -> Column {
    let own = around[4];
    if own & IN == 0 {
        return Column {
            was: Cover::Road,
            now: Cover::Road,
            is_inside: false,
            is_beside: false,
            is_claimed: false,
            is_edge: false,
            is_in_area: false,
        };
    }
    let others = around.iter().enumerate().filter(|&(at, _)| at != 4);
    let others = others.map(|(_, bits)| *bits);
    let any = others.clone().fold(0, |all, bits| all | bits);
    let every = others.fold(u8::MAX, |all, bits| all & bits);
    let cover = |bit: u8| {
        if own & bit != 0 {
            Cover::Plot
        } else if any & bit != 0 {
            Cover::Wall
        } else {
            Cover::Road
        }
    };
    Column {
        was: cover(WAS),
        now: cover(NOW),
        is_inside: own & OURS != 0,
        is_beside: any & OURS != 0,
        is_claimed: any & CLAIMED != 0,
        is_edge: own & NOW != 0 && every & NOW == 0,
        is_in_area: true,
    }
}

/// Steps within a chunk are small.
trait Step {
    fn cast_signed_i32(self) -> i32;
}

impl Step for usize {
    fn cast_signed_i32(self) -> i32 {
        i32::try_from(self).unwrap_or(0)
    }
}
