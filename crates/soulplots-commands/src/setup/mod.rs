//! Setting up areas: worlds of plots, and plots inside of other worlds.
//!
//! | File | For |
//! |---|---|
//! | `start` | `/plot setup`, which asks one question after the other |
//! | `create` | takes everything in one line, and two corners for an area inside of a world |
//! | `draft` | what somebody has answered so far |
//! | `make` | the check, the question and the making both end with |

mod draft;
mod make;
#[cfg(test)]
mod tests;

use crate::Command;

pub use draft::Draft;

soulkit::area! { Command: start, area, create, list, info, tp, regen }
