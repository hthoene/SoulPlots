//! Works: what happens to the ground when plots are cleared, deleted, joined, unlinked or given
//! other blocks.
//!
//! | File | For |
//! |---|---|
//! | `list` | [`Works`]: those that are not done, part of the [`View`](crate::view::View) |
//! | `begin` | beginning them: changes the plots and notes the work in one step |
//! | `transfer` | the same for copying, moving, swapping and for backups |
//! | `condense` | [`Condensed`]: moves plots far out nearer to the middle, one after another |
//! | `record` | a work as JSON |
//! | `job` | [`Job`]: what the engine has to do for a work |
//! | `site` | which columns belong to what, before and after |
//! | `repaint` | gives ground back what belongs there |
//! | `natural` | untouched ground with something of the landscape, which is generated first |
//! | `component` | [`Component`]s of a plot, and its biome |
//! | `sign` | signs of claimed plots |
//! | `blocks` | the blocks somebody names for a component |
//! | `pasting` | puts a schematic on plots |
//! | `roads` | makes roads and walls anew |
//! | `trim` | [`Spare`]: the chunks of a world no plot needs, so that they can go |
//! | `unowned` | makes all ground nobody owns anew |
//! | `shape` | the blocks of a plot, to copy them |
//! | `losses` | [`Losses`]: counts what unlinking would destroy |
//! | `measuring` | [`Measuring`]: how much work is in a plot |
//! | `likeness` | [`Likeness`]: whether the ground is the one the settings would generate |
//! | `arrival` | [`Comparison`]: what a crash has taken from a plot that came from a file |
//! | `beings` | removes beings together with their ground |
//! | `kept` | [`Kept`]: ground in a file |
//! | `saving` | writes ground down |
//! | `laying` | puts ground from a file on plots, with its beings |
//!
//! **A work may stop at any moment and is then done again from its start.** It is saved together
//! with the change of the plots, before the first block changes. What it writes depends only on its
//! record, the plots, the settings and blocks it does not change itself, so doing it twice gives
//! the same as doing it once. Until it is done, its plots are [locked](crate::view::Locks).
//!
//! **Some works need ground from before they began,** to put it elsewhere or as a backup. They have two
//! parts: the first one writes it down and changes nothing, the second one takes it from the file.
//! Between them the work is noted as [prepared](Work::is_prepared).
//!
//! **A work that is done is noted until the server has its chunks on the disk.** Until then a crash would
//! bring back some of them as they were. After it these chunks are done again: each one that is done
//! says so itself, in data the server saves with its blocks.
//!
//! **A new work** is an [`Order`] with what it does in `job`; one that changes plots also gets a
//! method in `begin`.

mod arrival;
mod begin;
mod beings;
mod blocks;
mod component;
mod condense;
mod ended;
mod job;
mod kept;
mod laying;
mod likeness;
mod list;
mod losses;
mod measuring;
mod natural;
mod pasting;
mod record;
mod repaint;
mod roads;
mod saving;
mod shape;
mod sign;
mod site;
#[cfg(test)]
mod tests;
mod transfer;
mod trim;
mod unowned;

pub use arrival::{Comparison, Missing};
pub use begin::WorkError;
pub use blocks::{UnusableBlocks, parse_blocks, states_of, states_with_data};
pub use component::Component;
pub use condense::{Condensed, Next, Outside};
pub use ended::Ended;
pub use job::{Job, JobError, Materials, OpenKept, Part, Which};
pub use kept::{Keeper, Kept};
pub use likeness::Likeness;
pub use list::{Chunks, Order, Ordered, Place, Stage, Work, Works};
pub use losses::Losses;
pub use measuring::{Measured, Measuring};
pub use natural::Wanted;
pub use record::BadRecord;
pub use roads::roads_beside;
pub use shape::PlotShape;
pub use sign::{SignLine, SignText};
/// The blocks and biomes of a server.
pub use souledit_core::common::tables::Tables;
pub use transfer::{Asked, shape_at};
pub use trim::Spare;
