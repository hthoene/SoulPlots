//! Taking over the data of `PlotSquared`, whose place this plugin takes. File formats and names only;
//! section 9 of the architecture.
//!
//! | File | For |
//! |---|---|
//! | `folder` | [`Old`]: the old folder, which is only read |
//! | `options` | its settings and areas as ours |
//! | `sqlite` | [`Database`]: whole tables of an `SQLite` file |
//! | `presets` | the entries of its menu for components |
//! | `plots` | its tables as plots, clusters, and what is kept of players |
//! | `lost` | [`Losses`]: what cannot be taken over |
//! | `plan` | [`Plan`]: all of that together, before anything changes |
//! | `staged` | [`Staged`]: what waits for the next start, safe from crashes |

mod folder;
mod lost;
mod options;
mod plan;
mod plots;
mod presets;
mod sqlite;
mod staged;
#[cfg(test)]
mod tests;

pub use folder::{Old, find};
pub use lost::{Losses, Lost};
pub use plan::{NewArea, NewBackup, Now, Plan};
pub use sqlite::{Cell, Database};
pub use staged::{Staged, merge, unchecked};
