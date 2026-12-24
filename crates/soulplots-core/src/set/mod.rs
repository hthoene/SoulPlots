//! All plots of an area at one moment. A copy costs next to nothing and shares everything with the
//! original; a change copies only the few small pieces it touches.
//!
//! | File | For |
//! |---|---|
//! | `plots` | [`Plots`]: finding plots, by block, id, owner and name; the next free one |
//! | `changes` | claiming, changing, joining, unlinking, giving up |
//! | `diff` | what differs between two moments, for whoever writes it down |
//! | `cells` | the table from an id to its plot and the road around it |
//! | `index` | plots by owner and by name |
//! | `free` | which places in the order of `/plot auto` are taken |
//! | `counts` | which flags are set anywhere |
//! | `tree` | a list whose copies share everything but what is changed |
//!
//! ```
//! use soulplots_core::grid::{Grid, PlotId, Side};
//! use soulplots_core::plot::Plot;
//! use soulplots_core::set::{Place, Plots};
//!
//! let mut plots = Plots::new(Grid::new(42, 7, None).unwrap());
//! let (one, two) = (PlotId::new(1, 1), PlotId::new(2, 1));
//! let first = plots.insert(Plot::new(one, 7, 0)).unwrap();
//! plots.insert(Plot::new(two, 7, 0)).unwrap();
//! assert_eq!(plots.place(47, 10), Place::Road);
//!
//! let before = plots.clone();
//! plots.join(one, Side::East).unwrap();
//! assert_eq!(plots.place(47, 10), Place::Plot(first));
//! assert_eq!(before.place(47, 10), Place::Road);
//! ```

mod cells;
mod changes;
mod counts;
mod diff;
mod free;
mod index;
mod plots;
mod tree;

pub use changes::{ChangeError, Joined};
pub use diff::Changed;
pub use plots::{Place, PlotNo, Plots};
