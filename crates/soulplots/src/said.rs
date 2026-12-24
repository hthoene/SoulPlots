//! What is remembered of a player as long as they are in the game.

use crate::menu::Shown;
use crate::travel::Latest;
use crate::visit::Felt;

/// See the module.
#[derive(Debug, Default)]
pub struct Own {
    /// Where they are being taken.
    pub trip: Latest,
    /// What the place they are at does to them.
    pub felt: Felt,
    /// The menu they have open.
    pub menu: Shown,
}
