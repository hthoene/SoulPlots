//! What SoulPlots knows about all areas at one moment.
//!
//! The present [`View`] lies in a [`State`](soulkit_protect::State). A handler reads it once per
//! event and so sees the same plots and rules to the end. A change copies it, which costs next to
//! nothing, and changes the copy:
//!
//! ```
//! use soulkit_protect::State;
//! use soulplots_core::grid::{Grid, PlotId};
//! use soulplots_core::plot::Plot;
//! use soulplots_core::set::Plots;
//! use soulplots_core::view::{Area, View};
//!
//! let mut view = View::default();
//! let plots = Plots::new(Grid::new(42, 7, None).unwrap());
//! let area = view.insert(Area::new("plotworld", "plotworld", plots)).unwrap();
//! let state = State::new(view);
//!
//! let claimed = state.change(&(), |view| {
//!     let mut next = view.clone();
//!     let area = next.area_mut(area).ok_or("the area is gone")?;
//!     let plot = area.plots.insert(Plot::new(PlotId::new(0, 0), 7, 0));
//!     let plot = plot.map_err(|_| "the plot is taken")?;
//!     Ok::<_, &str>((next, plot))
//! });
//! assert!(claimed.is_ok());
//! ```
//!
//! | File | For |
//! |---|---|
//! | `areas` | [`View`], [`Area`]: which areas there are, and in which loaded worlds |
//! | `acting` | [`Acting`]: what holds for machines and mobs everywhere, and what is on at a place |
//! | `rules` | [`Rules`] of an area |
//! | `arrival` | [`Arrival`]: where visitors arrive at its plots |
//! | `cluster` | [`Cluster`]: plots only invited players may claim |
//! | `locks` | [`Locks`]: where work runs |
//! | `needs` | [`Needs`]: what the areas want to hear of |
//! | `tags` | [`Stale`]: lists of blocks whose tags have others since data packs were reloaded |

mod acting;
mod areas;
mod arrival;
mod cluster;
mod locks;
mod needs;
mod rules;
mod tags;

pub use acting::{Acting, Litter, PerChunk, Spares, Thing};
pub use areas::{Area, AreaNo, Here, Identified, NameTaken, View, WorldKey};
pub use arrival::Arrival;
pub use cluster::{Cluster, ClusterError};
pub use locks::{Locked, Locks, WorkNo};
pub use needs::Needs;
pub use rules::{Chat, OnClaim, Origins, Rules, Strict, Terrain};
pub use tags::Stale;
