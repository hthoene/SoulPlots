//! What is remembered of a player as long as they are in the game.

use std::sync::Mutex;

use soulplots_commands::Draft;

use crate::menu::Shown;
use crate::travel::Latest;

/// See the module.
#[derive(Debug, Default)]
pub struct Own {
    /// Where they are being taken.
    pub trip: Latest,
    /// The menu they have open.
    pub menu: Shown,
    /// What they have said about an area they want to have.
    pub draft: Mutex<Draft>,
}
