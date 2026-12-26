//! All plots on the disk: `plots.log` and its daily copies.
//!
//! | File | For |
//! |---|---|
//! | `keep` | [`Store`]: the present [`View`](crate::view::View) and its file, changing and saving |
//! | `disk` | the file: adding a line, tidying up, copies |
//! | `load` | reading the file into areas, and what is done with a damaged one |
//! | `line` | one line: things with their new content and a checksum |
//! | `record` | a plot as JSON |
//! | `fault` | what can be wrong |
//! | `belongs` | which world plots belong to, and putting those of another one aside |
//! | `day` | the date in the name of a copy |
//! | `extra` | what an admin asks for: another copy, a readable file, comparing file and memory |
//!
//! **Nobody has to say what has changed.** The disk remembers the view it has written last and
//! compares it with the present one, which is quick because both share what is the same. All that
//! differs goes into one line, so a merge or a sale is there as a whole or not at all.
//!
//! **What belongs into the same line** as a change of plots, such as the work that follows it, has
//! to be part of the view, and gets a kind of its own in `disk`.

mod belongs;
mod day;
mod disk;
mod extra;
mod fault;
mod keep;
mod line;
mod load;
mod record;
#[cfg(test)]
mod tests;

pub use belongs::Exchanged;
pub use extra::Checked;
use fault::Fault;
pub use keep::{Closed, Store, Written};
pub use load::{Plan, Planned};
pub(crate) use record::HomeRecord;

/// The file with all plots.
pub const FILE: &str = "plots.log";
/// The folder of its daily copies.
pub const COPIES: &str = "copies";
/// The folder of readable files with all plots.
pub const EXPORTS: &str = "exports";

/// The kinds of things in the file.
mod kind {
    /// How the file is to be read. Its only thing is `version`.
    pub const FORMAT: &str = "format";
    /// The ground plan of areas, so that a closed one is known even if its settings are not.
    pub const AREAS: &str = "areas";
    /// Plots by area and base id, `plotworld;1;1`.
    pub const PLOTS: &str = "plots";
    /// What is still to do on the ground, by number.
    pub const WORKS: &str = "works";
    /// The orders of other plugins that are over, by the numbers of their works.
    pub const ORDERS: &str = "orders";
    /// The payments whose purpose stands in the file, by number. The content says nothing.
    pub const PAYMENTS: &str = "payments";
    /// Clusters by area and name, `plotworld;market`.
    pub const CLUSTERS: &str = "clusters";
    /// The identity of the world an area lies in, as a UUID, so that a new world of the same name
    /// does not get its plots.
    pub const IDENTITIES: &str = "identities";
}
