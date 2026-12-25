//! What other plugins can have done without anybody who types: claims, changes of what a plot has,
//! and works on its ground. They go through the same functions as the commands, so locks, border,
//! clusters and the plugins that are asked count for them as well; permissions do not, because no
//! player asks.
//!
//! | File | For |
//! |---|---|
//! | `by` | [`By`]: who calls, in place of a sender |
//! | `reply` | [`Reply`], and [`Refusal`] with its [`Word`] |
//! | `claim` | [`claim()`]: a plot for a player; [`limit()`]: how many they may have |
//! | `change` | [`change()`]: flags, people, name, home, owner |
//! | `work` | [`work()`]: an order that changes the ground |
//! | `behalf` | [`Behalf`]: a command in the name of a player who has allowed it |

mod behalf;
mod by;
mod change;
mod claim;
mod reply;
#[cfg(test)]
mod tests;
mod work;

pub use behalf::{Behalf, Said, Stopped};
pub use by::By;
pub use change::{Changed, Changes, change};
pub use claim::{Claim, Plots, claim, limit};
pub use reply::{Job, Refusal, Reply, Word};
pub use work::{Begun, Deed, Standing, standing, work};

/// The arguments of `/plot auto` and `/plot merge`.
pub use crate::claim::{Limit, Size};
pub use crate::flag::described;
pub use crate::merge::Way;
