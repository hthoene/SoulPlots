//! Which flag permits which action, as sections 5 to 7 of the specification have it.
//!
//! | File | For |
//! |---|---|
//! | `kinds` | [`Rule`]: what a rule is made of |
//! | `list` | [`of`]: the rule of each action |
//!
//! With a new action of the shared protection nothing compiles until `list` says what it means
//! here. A rule names flags; how they are weighed against tiers, roads and borders is the same for
//! all and stands in [`decide`](crate::decide).

mod kinds;
mod list;

pub use kinds::{Deed, Guests, Only, Rule, Way};
pub use list::{THROW, of};
