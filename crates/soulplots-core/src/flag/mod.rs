//! Flags: what holds on a plot besides who belongs to it. Section 7 of the specification.
//!
//! | File | For |
//! |---|---|
//! | `list` | [`Flag`] and what is known about each one |
//! | `guests`, `everybody`, `visit`, `about` | the flags themselves |
//! | `value` | [`Kind`]s of values, reading and writing them |
//! | `blocks` | [`BlockList`], the value of `break`, `place` and `use` |
//! | `set` | [`FlagSet`], one bit for each flag |
//! | `table` | [`Flags`] of one plot, and the [`Defaults`] of an area |
//! | `foreign` | [`ForeignFlags`]: what other plugins describe |
//!
//! **A new flag is one entry** in the file of its section. Its number, its constant and its place
//! in [`Flag::all`] come from that; reading, writing and suggestions from its [`Kind`].
//!
//! ```
//! use soulplots_core::flag::{self, Defaults, Flag, Flags, Reading, Value};
//!
//! let pvp = Flag::find("PvP").unwrap();
//! assert_eq!(pvp, flag::PVP);
//!
//! let mut flags = Flags::default();
//! let yes = Value::parse(pvp.kind(), "true", &Reading::default()).unwrap();
//! assert!(flags.set(pvp, yes));
//!
//! // What a plot does not say, its area does, and in the end the flag itself.
//! let area = Defaults::default();
//! assert!(area.is_on(&flags, flag::PVP) && !area.is_on(&Flags::default(), flag::PVP));
//! assert!(area.is_on(&flags, flag::LEAF_DECAY));
//! ```

mod about;
mod blocks;
mod everybody;
mod foreign;
mod guests;
mod list;
mod set;
mod table;
mod value;
mod visit;

pub use about::*;
pub use blocks::BlockList;
pub use everybody::*;
pub use foreign::{Foreign, ForeignFlags, MAX_BYTES, MAX_FLAGS, MAX_NAME, NoFlag};
pub use guests::*;
pub use list::{Concerns, Flag};
pub use set::FlagSet;
pub use table::{Defaults, Flags, Unread};
pub use value::{Decimal, Kind, MAX_ENTRIES, Reading, Value, Wrong};
pub use visit::*;

/// The blocks of a server, by which lists of blocks are read.
pub use souledit_core::common::state::StateTable;
