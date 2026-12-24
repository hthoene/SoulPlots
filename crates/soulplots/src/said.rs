//! What is remembered of a player as long as they are in the game.

use crate::menu::Shown;
use crate::travel::Latest;

/// See the module.
#[derive(Debug, Default)]
pub struct Own {
    /// Where they are being taken.
    pub trip: Latest,
    /// The menu they have open.
    pub menu: Shown,
}
