//! What plots cost, and which payments are under way.
//!
//! | File | For |
//! |---|---|
//! | `price` | [`Price`]: a number, or a formula with the number of plots somebody has |
//! | `ledger` | [`Ledger`]: each payment is written down before money moves |

mod ledger;
mod price;

pub use ledger::{FILE, Ledger, OPEN, Open, Payment};
pub use price::{Price, PriceError, Prices};
