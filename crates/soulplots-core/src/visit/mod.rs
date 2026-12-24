//! Coming to a plot, being there and leaving it: who may, what holds there, and what is said.
//! Sections 7.4, 8 and 14.1 of the specification.
//!
//! | File | For |
//! |---|---|
//! | `at` | [`At`]: a block of a world, and the flags that hold there |
//! | `enter` | who may take a step onto another place, and who may stay where they are |
//! | `stay` | [`Stay`]: game mode, flying, time, weather, music, food and health |
//! | `said` | [`Said`]: greeting, farewell, title, and what the owners learn |
//! | `chat` | plot chat, and commands that do not work on a plot |
//! | `push` | the flag `forcefield` |

/// Hides from owners that somebody enters.
pub const UNSEEN_ENTRY: &str = "soulplots.flag.notify-enter.bypass";
/// Hides from owners that somebody leaves.
pub const UNSEEN_EXIT: &str = "soulplots.flag.notify-leave.bypass";
/// Uses commands that a plot blocks.
pub const ANY_COMMAND: &str = "soulplots.admin.interact.blockedcommands";
/// Talks to everybody where only plot chat is possible.
pub const FREE_CHAT: &str = "soulplots.admin.chat.bypass";
/// Hears how many comments on the own plot are new.
pub const COMMENTS: &str = "soulplots.comments.notifications.enabled";
/// The permissions above, which belong to no command and get past no refusal.
pub const NODES: [&str; 5] = [UNSEEN_ENTRY, UNSEEN_EXIT, ANY_COMMAND, FREE_CHAT, COMMENTS];

mod at;
mod chat;
mod enter;
mod push;
mod said;
mod stay;
#[cfg(test)]
mod tests;

pub use at::At;
pub use chat::{is_blocked, room};
pub use enter::{How, enter, may_stay};
pub use push::{Side, push, side};
pub use said::{Said, Title, said};
pub use stay::{Stay, stay};
