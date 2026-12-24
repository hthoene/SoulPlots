//! What SoulPlots tells other plugins. Whether somebody may do something at a place says
//! [`rights`](crate::rights).
//!
//! | File | For |
//! |---|---|
//! | `events` | SoulPlots' own events |
//! | `placeholders` | the values of `%soulplots_…%` |

mod events;
mod placeholders;

pub use events::Events;
pub use placeholders::{LastBiome, register};
