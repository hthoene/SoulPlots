//! From a block to its cell, and back.
//!
//! | File | For |
//! |---|---|
//! | `id` | [`PlotId`], [`Side`], and [`Part`]: which part of a cell |
//! | `cells` | [`Grid`]: sizes, limits, the arithmetic between blocks and cells |
//! | `rings` | the order in which free plots are given away |
//!
//! ```
//! use soulplots_core::grid::{Grid, Part, PlotId, Side};
//!
//! let grid = Grid::new(42, 7, None).unwrap();
//! let id = PlotId::parse("1;1").unwrap();
//! assert_eq!(grid.plot(id).min, [4, 4]);
//! assert_eq!(grid.find(4, 45), Some((id, Part::Plot)));
//! assert_eq!(grid.find(4, 46), Some((id, Part::Side(Side::South))));
//! assert!(grid.is_wall(4, 46) && !grid.is_wall(4, 47));
//! ```

mod cells;
mod id;
mod rings;

pub use cells::{Grid, GridError, Limits, MAX_SIZE, Plan};
pub use id::{Joins, Part, PlotId, Side, Sides};
pub(crate) use rings::runs;
pub use rings::{nth, number};
