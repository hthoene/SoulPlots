//! Works: what happens to the ground when plots are cleared, deleted, joined, unlinked or given
//! other blocks.
//!
//! | File | For |
//! |---|---|
//! | `list` | [`Works`]: those that are not done, part of the [`View`](crate::view::View) |
//! | `begin` | beginning them: changes the plots and notes the work in one step |
//! | `record` | a work as JSON |
//! | `job` | [`Job`]: what the engine has to do for a work |
//! | `site` | which columns belong to what, before and after |
//! | `repaint` | gives ground back what belongs there |
//! | `component` | [`Component`]s of a plot, and its biome |
//! | `sign` | signs of claimed plots |
//! | `blocks` | the blocks somebody names for a component |
//! | `losses` | [`Losses`]: counts what unlinking would destroy |
//! | `beings` | removes beings together with their ground |
//!
//! **A work may stop at any moment and is then done again from its start.** It is saved together
//! with the change of the plots, before the first block changes. What it writes depends only on its
//! record, the plots, the settings and blocks it does not change itself, so doing it twice gives
//! the same as doing it once. Until it is done, its plots are [locked](crate::view::Locks).
//!
//! **A work that is done is noted until the server has saved its chunks.** Until then a crash would
//! bring back some of them as they were. After it these chunks are done again.
//!
//! **A new work** is an [`Order`] with what it does in `job`; one that changes plots also gets a
//! method in `begin`.

mod begin;
mod beings;
mod blocks;
mod component;
mod job;
mod list;
mod losses;
mod record;
mod repaint;
mod sign;
mod site;
#[cfg(test)]
mod tests;

pub use begin::WorkError;
pub use blocks::{UnusableBlocks, parse_blocks, states_of};
pub use component::Component;
pub use job::{Job, Materials};
pub use list::{Order, Work, Works};
pub use losses::Losses;
pub use record::BadRecord;
pub use sign::SignText;
/// The blocks and biomes of a server.
pub use souledit_core::common::tables::Tables;
