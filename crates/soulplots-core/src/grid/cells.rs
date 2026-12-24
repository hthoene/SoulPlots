//! The arithmetic of a grid, as section 3.2 of the specification has it.

use std::array;

use soulkit::pos::{BlockBox, BlockPos};

use super::id::EDGE;
use super::{Part, PlotId, Side};

/// The largest side of a plot and width of a road.
pub const MAX_SIZE: u32 = 1_000_000;

/// How the cells of an area lie: cell 1;1 begins at block 0, 0, or at the area's offset. A cell
/// holds a plot and its half of the road around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// Along x and z, as everything with two numbers here.
    size: [i32; 2],
    road: i32,
    /// From one cell to the next.
    cell: [i32; 2],
    /// The plot's first block in its cell.
    first: i32,
    /// Where cell 1;1 begins in x and z.
    offset: [i32; 2],
    limits: Limits,
}

/// The lowest and the highest id of an area, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The lowest numbers.
    pub min: PlotId,
    /// The highest numbers.
    pub max: PlotId,
}

/// The ground plan of something: its first and last block in x and z, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The lowest x and z.
    pub min: [i32; 2],
    /// The highest x and z.
    pub max: [i32; 2],
}

/// Why there is no such grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridError {
    /// A plot has 1 to [`MAX_SIZE`] blocks along a side.
    Size,
    /// A road has at most [`MAX_SIZE`] blocks across.
    Road,
    /// No plot lies between these ids, or none inside the world.
    Limits,
    /// Cell 1;1 begins inside the world.
    Offset,
}

impl Limits {
    /// Those of the rectangle with these two at opposite corners.
    pub fn between(one: PlotId, other: PlotId) -> Self {
        Self {
            min: PlotId::new(one.x.min(other.x), one.z.min(other.z)),
            max: PlotId::new(one.x.max(other.x), one.z.max(other.z)),
        }
    }

    /// Whether an id lies between both these and the others.
    pub const fn meets(&self, other: &Self) -> bool {
        self.min.x <= other.max.x
            && other.min.x <= self.max.x
            && self.min.z <= other.max.z
            && other.min.z <= self.max.z
    }

    /// Those of the ids both have; `None` if there are none.
    pub fn common(&self, other: &Self) -> Option<Self> {
        self.meets(other).then(|| Self {
            min: PlotId::new(self.min.x.max(other.min.x), self.min.z.max(other.min.z)),
            max: PlotId::new(self.max.x.min(other.max.x), self.max.z.min(other.max.z)),
        })
    }

    /// How many ids lie between them.
    pub fn count(&self) -> u64 {
        let along = |from: i32, to: i32| u64::from(to.abs_diff(from)) + 1;
        along(self.min.x, self.max.x).saturating_mul(along(self.min.z, self.max.z))
    }

    /// Whether this id lies between them.
    #[inline]
    pub const fn has(&self, id: PlotId) -> bool {
        self.min.x <= id.x && id.x <= self.max.x && self.min.z <= id.z && id.z <= self.max.z
    }
}

impl Plan {
    /// Whether both have blocks in common.
    pub const fn meets(&self, other: &Self) -> bool {
        self.min[0] <= other.max[0]
            && other.min[0] <= self.max[0]
            && self.min[1] <= other.max[1]
            && other.min[1] <= self.max[1]
    }

    /// The same from one height to another.
    pub fn between(&self, low: i32, high: i32) -> BlockBox {
        BlockBox::new(
            BlockPos::new(self.min[0], low, self.min[1]),
            BlockPos::new(self.max[0], high, self.max[1]),
        )
    }
}

impl Grid {
    /// A grid of plots with `size` blocks along each side and roads of `road` blocks. Without
    /// limits it fills the world.
    pub fn new(size: u32, road: u32, limits: Option<Limits>) -> Result<Self, GridError> {
        Self::at([0, 0], size, road, limits)
    }

    /// The same with cell 1;1 beginning at this block.
    pub fn at(
        offset: [i32; 2],
        size: u32,
        road: u32,
        limits: Option<Limits>,
    ) -> Result<Self, GridError> {
        Self::of_sides(offset, [size; 2], road, limits)
    }

    /// The same with plots that need not be as long along z as along x.
    #[allow(clippy::cast_possible_wrap, reason = "checked to be small")]
    pub fn of_sides(
        offset: [i32; 2],
        size: [u32; 2],
        road: u32,
        limits: Option<Limits>,
    ) -> Result<Self, GridError> {
        if size.iter().any(|side| !(1..=MAX_SIZE).contains(side)) {
            return Err(GridError::Size);
        }
        if road > MAX_SIZE {
            return Err(GridError::Road);
        }
        if offset.iter().any(|at| !(-EDGE..=EDGE).contains(at)) {
            return Err(GridError::Offset);
        }
        let (size, road) = (size.map(|side| side as i32), road as i32);
        let cell = size.map(|side| side + road);
        // Within these no coordinate of a cell leaves the numbers there are.
        let min = [0, 1].map(|axis| (-(EDGE + offset[axis]) / cell[axis] - 1).max(-EDGE - 1));
        let max = [0, 1].map(|axis| ((EDGE - offset[axis]) / cell[axis] + 1).min(EDGE + 1));
        let world = Limits {
            min: PlotId::new(min[0], min[1]),
            max: PlotId::new(max[0], max[1]),
        };
        let limits = limits.map_or(world, |own| Limits {
            min: PlotId::new(own.min.x.max(min[0]), own.min.z.max(min[1])),
            max: PlotId::new(own.max.x.min(max[0]), own.max.z.min(max[1])),
        });
        if limits.min.x > limits.max.x || limits.min.z > limits.max.z {
            return Err(GridError::Limits);
        }
        Ok(Self {
            size,
            road,
            cell,
            first: (road + 1) / 2,
            offset,
            limits,
        })
    }

    /// Blocks along the sides of a plot, in x and z.
    pub const fn size(&self) -> [i32; 2] {
        self.size
    }

    /// Blocks across a road.
    pub const fn road(&self) -> i32 {
        self.road
    }

    /// Blocks from one cell to the next, in x and z.
    pub const fn cell(&self) -> [i32; 2] {
        self.cell
    }

    /// The blocks of all cells, half the road around the outermost plots included. `None` if some
    /// lie beyond the numbers there are.
    pub fn extent(&self) -> Option<Plan> {
        let Limits { min, max } = self.limits;
        let ends = [[min.x, max.x], [min.z, max.z]];
        let cells = self.offset.into_iter().zip(self.cell);
        let is_near = ends.iter().zip(cells).all(|([min, max], (offset, cell))| {
            let cell = i64::from(cell);
            let begins = (i64::from(*min) - 1) * cell + i64::from(offset);
            let ends = i64::from(*max) * cell + i64::from(offset);
            begins >= -i64::from(EDGE) && ends <= i64::from(EDGE)
        });
        is_near.then(|| Plan {
            min: self.whole_cell(min).min,
            max: self.whole_cell(max).max,
        })
    }

    /// The block at which cell 1;1 begins.
    pub const fn offset(&self) -> [i32; 2] {
        self.offset
    }

    /// Which ids there are.
    pub const fn limits(&self) -> &Limits {
        &self.limits
    }

    /// The cell a block lies in, and in which part of it. `None` outside of the area.
    #[inline]
    pub const fn find(&self, x: i32, z: i32) -> Option<(PlotId, Part)> {
        let x = x.saturating_sub(self.offset[0]);
        let z = z.saturating_sub(self.offset[1]);
        let id = PlotId::new(
            x.div_euclid(self.cell[0]).saturating_add(1),
            z.div_euclid(self.cell[1]).saturating_add(1),
        );
        if !self.limits.has(id) {
            return None;
        }
        let part = match (
            self.along(0, x.rem_euclid(self.cell[0])),
            self.along(1, z.rem_euclid(self.cell[1])),
        ) {
            (0, 0) => Part::Plot,
            (0, ..0) => Part::Side(Side::North),
            (0, _) => Part::Side(Side::South),
            (..0, 0) => Part::Side(Side::West),
            (_, 0) => Part::Side(Side::East),
            (..0, ..0) => Part::Corner(Side::West),
            (..0, _) => Part::Corner(Side::South),
            (_, ..0) => Part::Corner(Side::North),
            _ => Part::Corner(Side::East),
        };
        Some((id, part))
    }

    /// Whether two blocks lie in the plot of the same cell, wherever the area ends. For blocks close
    /// to each other this is much faster than finding both.
    #[inline]
    pub fn is_one_plot(&self, one: [i32; 2], other: [i32; 2]) -> bool {
        let first = i64::from(self.first);
        [0, 1].into_iter().all(|axis| {
            let [one, other] = [one, other].map(|at| at[axis].saturating_sub(self.offset[axis]));
            let inside = first..first + i64::from(self.size[axis]);
            let in_cell = i64::from(one.rem_euclid(self.cell[axis]));
            let moved = in_cell + i64::from(other) - i64::from(one);
            inside.contains(&in_cell) && inside.contains(&moved)
        })
    }

    /// How far a block of a cell is from the plot along one axis: below 0 before it, 0 inside.
    #[inline]
    const fn along(&self, axis: usize, in_cell: i32) -> i32 {
        let last = self.first + self.size[axis] - 1;
        if in_cell < self.first {
            in_cell - self.first
        } else if in_cell > last {
            in_cell - last
        } else {
            0
        }
    }

    /// How many blocks a coordinate in x (axis 0) or z (axis 1) is away from the nearest plot of its
    /// cell along that axis; 0 inside of it.
    #[inline]
    pub const fn from_plot(&self, axis: usize, at: i32) -> i32 {
        let at = at.saturating_sub(self.offset[axis]);
        self.along(axis, at.rem_euclid(self.cell[axis])).abs()
    }

    /// Whether a block's column is wall: the road's outermost line around a plot. Says nothing
    /// about merged plots.
    pub const fn is_wall(&self, x: i32, z: i32) -> bool {
        let (x, z) = (self.from_plot(0, x), self.from_plot(1, z));
        (x == 1 && z <= 1) || (z == 1 && x == 0)
    }

    /// The blocks of a plot, without road and wall. The id has to lie within the limits.
    pub const fn plot(&self, id: PlotId) -> Plan {
        let Plan { min: [x, z], .. } = self.whole_cell(id);
        let min = [x.saturating_add(self.first), z.saturating_add(self.first)];
        Plan {
            min,
            max: [
                min[0].saturating_add(self.size[0] - 1),
                min[1].saturating_add(self.size[1] - 1),
            ],
        }
    }

    /// How far the cell of a plot reaches from the middle of the world, in blocks.
    pub fn reach(&self, id: PlotId) -> i32 {
        let Plan { min, max } = self.whole_cell(id);
        let ends = [min, max.map(|last| last.saturating_add(1))];
        let far = ends.as_flattened().iter().map(|end| end.saturating_abs());
        far.max().unwrap_or(0)
    }

    /// The blocks of a plot and its half of the road. The id has to lie within the limits.
    pub const fn whole_cell(&self, id: PlotId) -> Plan {
        let min = [
            id.x.saturating_sub(1)
                .saturating_mul(self.cell[0])
                .saturating_add(self.offset[0]),
            id.z.saturating_sub(1)
                .saturating_mul(self.cell[1])
                .saturating_add(self.offset[1]),
        ];
        Plan {
            min,
            max: [
                min[0].saturating_add(self.cell[0] - 1),
                min[1].saturating_add(self.cell[1] - 1),
            ],
        }
    }

    /// The blocks of a part of a cell; `None` if the road is too narrow for it. The id has to lie
    /// within the limits.
    pub fn part(&self, id: PlotId, part: Part) -> Option<Plan> {
        let (cell, plot) = (self.whole_cell(id), self.plot(id));
        // Before the plot, along it, behind it.
        let along = |axis: usize, step: i32| match step {
            ..0 => [cell.min[axis], plot.min[axis].saturating_sub(1)],
            0 => [plot.min[axis], plot.max[axis]],
            _ => [plot.max[axis].saturating_add(1), cell.max[axis]],
        };
        let steps = match part {
            Part::Plot => [0, 0],
            Part::Side(side) => side.step(),
            Part::Corner(side) => {
                let (one, two) = (side.step(), side.clockwise().step());
                [one[0] + two[0], one[1] + two[1]]
            }
        };
        let (x, z) = (along(0, steps[0]), along(1, steps[1]));
        (x[0] <= x[1] && z[0] <= z[1]).then_some(Plan {
            min: [x[0], z[0]],
            max: [x[1], z[1]],
        })
    }

    /// The ids whose whole plot lies in a plan; `None` if there are none.
    pub fn within(&self, plan: &Plan) -> Option<Limits> {
        let plan = Plan {
            min: array::from_fn(|axis| plan.min[axis].saturating_sub(self.offset[axis])),
            max: array::from_fn(|axis| plan.max[axis].saturating_sub(self.offset[axis])),
        };
        // A cell further back or on if the plot lies beyond the edge.
        let from = |axis: usize| {
            let at = plan.min[axis].saturating_sub(self.first + 1);
            at.div_euclid(self.cell[axis]) + 2
        };
        let to = |axis: usize| {
            let last = self.first + self.size[axis] - 1;
            let at = plan.max[axis].saturating_sub(last);
            at.div_euclid(self.cell[axis]).saturating_add(1)
        };
        let ids = Limits {
            min: PlotId::new(
                from(0).max(self.limits.min.x),
                from(1).max(self.limits.min.z),
            ),
            max: PlotId::new(to(0).min(self.limits.max.x), to(1).min(self.limits.max.z)),
        };
        (ids.min.x <= ids.max.x && ids.min.z <= ids.max.z).then_some(ids)
    }

    /// The block in the middle of a plot in x and z, with an even size the lower one of two.
    pub const fn middle(&self, id: PlotId) -> [i32; 2] {
        let [x, z] = self.plot(id).min;
        [
            x.saturating_add((self.size[0] - 1) / 2),
            z.saturating_add((self.size[1] - 1) / 2),
        ]
    }

    /// The cells a box touches; `None` if it lies outside of the area.
    pub fn cells(&self, within: &BlockBox) -> Option<Limits> {
        let id = |at: BlockPos| {
            PlotId::new(
                at.x.saturating_sub(self.offset[0])
                    .div_euclid(self.cell[0])
                    .saturating_add(1),
                at.z.saturating_sub(self.offset[1])
                    .div_euclid(self.cell[1])
                    .saturating_add(1),
            )
        };
        let (min, max) = (id(within.min()), id(within.max()));
        let cells = Limits {
            min: PlotId::new(min.x.max(self.limits.min.x), min.z.max(self.limits.min.z)),
            max: PlotId::new(max.x.min(self.limits.max.x), max.z.min(self.limits.max.z)),
        };
        (cells.min.x <= cells.max.x && cells.min.z <= cells.max.z).then_some(cells)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Per size and road: the plot's first and last block in its cell, and the two walls.
    #[test]
    fn plots_and_walls_lie_where_they_were_observed() {
        for (size, road, plot, walls) in [
            (42, 7, [4, 45], vec![3, 46]),
            (20, 6, [3, 22], vec![2, 23]),
            (20, 3, [2, 21], vec![1, 22]),
            (20, 2, [1, 20], vec![0, 21]),
            (20, 1, [1, 20], vec![0]),
            (20, 0, [0, 19], vec![]),
        ] {
            let grid = Grid::new(size, road, None).unwrap();
            let [cell, _] = grid.cell();
            for (id, start) in [(1, 0), (0, -cell), (-3, -4 * cell), (5, 4 * cell)] {
                let id = PlotId::new(id, id);
                let area = grid.plot(id);
                assert_eq!(area.min, [start + plot[0]; 2]);
                assert_eq!(area.max, [start + plot[1]; 2]);
                let inside = start + plot[0];
                let found: Vec<i32> = (0..cell)
                    .filter(|n| grid.is_wall(start + n, inside))
                    .collect();
                assert_eq!(found, walls, "{size} and {road}");
                for n in 0..cell {
                    let part = match n {
                        n if n < plot[0] => Part::Side(Side::West),
                        n if n > plot[1] => Part::Side(Side::East),
                        _ => Part::Plot,
                    };
                    assert_eq!(grid.find(start + n, inside), Some((id, part)));
                }
            }
        }
    }

    /// The original's partial area with plots of 16 and roads of 5, whose first corner was put at
    /// 1000, has 997 as its offset.
    #[test]
    fn a_grid_can_begin_anywhere() {
        let plain = Grid::new(16, 5, None).unwrap();
        let grid = Grid::at([997, -3], 16, 5, None).unwrap();
        assert_eq!(grid.plot(PlotId::new(1, 1)).min, [1000, 0]);
        for (x, z) in (-50..50).flat_map(|x| (-50..50).map(move |z| (x, z))) {
            let (there_x, there_z) = (x + 997, z - 3);
            let found = grid.find(there_x, there_z);
            assert_eq!(found, plain.find(x, z));
            assert_eq!(grid.is_wall(there_x, there_z), plain.is_wall(x, z));
            let ends = |by: [i32; 2]| [[x + by[0], z + by[1]], [20 + by[0], 5 + by[1]]];
            let ([one, other], [there, far]) = (ends([0, 0]), ends([997, -3]));
            assert_eq!(grid.is_one_plot(there, far), plain.is_one_plot(one, other));
            let cell = grid.whole_cell(found.unwrap().0);
            assert!(cell.min[0] <= there_x && there_x <= cell.max[0]);
        }
        let plan = Plan {
            min: [997, -3],
            max: [1038, 17],
        };
        let ids = grid.within(&plan).unwrap();
        assert_eq!((ids.min, ids.max), (PlotId::new(1, 1), PlotId::new(2, 1)));
        let far = Grid::at([EDGE, -EDGE], 16, 5, None).unwrap();
        assert!(far.find(-EDGE, EDGE).is_some() && far.find(EDGE, -EDGE).is_some());
        assert_eq!(Grid::at([EDGE + 1, 0], 16, 5, None), Err(GridError::Offset));
    }

    #[test]
    fn crossings_are_told_apart() {
        let grid = Grid::new(20, 6, None).unwrap();
        for (x, z, side) in [
            (0, 0, Side::West),
            (25, 0, Side::North),
            (25, 25, Side::East),
            (0, 25, Side::South),
        ] {
            let found = grid.find(x, z).map(|(_, part)| part);
            assert_eq!(found, Some(Part::Corner(side)));
        }
        assert!(grid.is_wall(2, 2) && !grid.is_wall(1, 2) && !grid.is_wall(3, 3));
    }

    #[test]
    fn an_area_ends_at_its_limits() {
        let limits = Limits {
            min: PlotId::new(1, 1),
            max: PlotId::new(2, 3),
        };
        let grid = Grid::new(10, 0, Some(limits)).unwrap();
        assert!(grid.find(0, 0).is_some() && grid.find(19, 29).is_some());
        assert!(grid.find(-1, 0).is_none() && grid.find(20, 0).is_none());
        let around = |x, z| {
            let at = BlockPos::new(x, 0, z);
            grid.cells(&BlockBox::new(at, at.offset([5, 0, 5])))
        };
        assert_eq!(around(-6, 0), None);
        assert_eq!(around(-5, 0).map(|cells| cells.max), Some(limits.min));
        let nothing = Limits {
            min: limits.max,
            max: limits.min,
        };
        assert_eq!(Grid::new(10, 0, Some(nothing)), Err(GridError::Limits));
        assert_eq!(Grid::new(0, 0, None), Err(GridError::Size));
    }

    #[test]
    fn only_whole_plots_lie_within_a_plan() {
        let grid = Grid::new(10, 4, None).unwrap();
        for edge in 0..60 {
            let plan = Plan {
                min: [-edge, -30],
                max: [edge, 30],
            };
            let is_in = |id: PlotId| {
                let plot = grid.plot(id);
                let is_in = |n: usize| plan.min[n] <= plot.min[n] && plot.max[n] <= plan.max[n];
                is_in(0) && is_in(1)
            };
            let within = grid.within(&plan);
            for (x, z) in (-6..=6).flat_map(|x| (-6..=6).map(move |z| (x, z))) {
                let id = PlotId::new(x, z);
                let found = within.is_some_and(|ids| ids.has(id));
                assert_eq!(found, is_in(id), "{id} within {edge}");
            }
        }
        let world = Plan {
            min: [i32::MIN; 2],
            max: [i32::MAX; 2],
        };
        assert_eq!(grid.within(&world), Some(*grid.limits()));
    }

    #[test]
    fn no_block_is_too_far_away() {
        for (size, road) in [(1, 0), (42, 7), (MAX_SIZE, MAX_SIZE)] {
            let grid = Grid::new(size, road, None).unwrap();
            for x in [i32::MIN, -EDGE, EDGE, i32::MAX] {
                if let Some((id, _)) = grid.find(x, x) {
                    let cell = grid.whole_cell(id);
                    assert!(cell.min[0] <= x && x <= cell.max[0]);
                }
            }
            assert!(grid.find(EDGE, -EDGE).is_some());
        }
    }
}
