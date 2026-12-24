//! The one function that decides, as section 4.2 of the specification describes it.
//!
//! | File | For |
//! |---|---|
//! | `judge` | the order of the questions for one place |
//! | `ground` | [`Protection`]: answers the questions of [`soulkit_protect`] with it |
//! | `area` | how far a tool may edit a whole box |
//! | `why` | [`Why`] not, and which permission gets past it |
//! | `text` | the same in words |
//!
//! ```
//! use soulkit::pos::BlockPos;
//! use soulkit_protect::{Action, Case, Subject, What, ask};
//! use soulplots_core::decide::{Protection, Why};
//! use soulplots_core::grid::{Grid, PlotId};
//! use soulplots_core::plot::Plot;
//! use soulplots_core::set::Plots;
//! use soulplots_core::view::{Area, View, WorldKey};
//!
//! let mut plots = Plots::new(Grid::new(42, 7, None).unwrap());
//! let plot = plots.insert(Plot::new(PlotId::new(1, 1), 7, 0)).unwrap();
//! let mut view = View::default();
//! view.insert(Area::new("plotworld", "plotworld", plots)).unwrap();
//! let key = WorldKey { index: 0, generation: 0 };
//! view.load(key, "plotworld");
//!
//! let nobody = |_| false;
//! let ground = Protection::new(&view, key, &nobody).unwrap();
//! let ask = |player, x| {
//!     let mut case = Case::new(Action::Break, What::Nothing);
//!     ask::all(&ground, &mut case, &[BlockPos::new(x, 64, 10)], || Subject::Player(player))
//! };
//! assert_eq!(ask(7, 10), Ok(()));
//! assert!(matches!(ask(8, 10), Err(Why::NotYours { plot: at, .. }) if at == plot));
//! assert_eq!(ask(7, 0), Err(Why::Road));
//! ```

mod area;
mod ground;
mod judge;
#[cfg(test)]
mod situations;
#[cfg(test)]
mod tests;
mod text;
mod why;

pub use area::{Reach, Tool};
pub use ground::{Near, Protection};
pub use why::{Pass, Whose, Why};
