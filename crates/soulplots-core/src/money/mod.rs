//! What plots cost: a [`Price`] is a number, or a formula with the number of plots somebody has.

mod before;
mod price;

pub use before::{Before, take};
pub use price::{Price, PriceError, Prices};
