//! What is remembered of a player as long as they are in the game.

use std::sync::atomic::AtomicBool;

use crate::contract::LastBiome;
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
    /// The biome they were in, for placeholders.
    pub biome: LastBiome,
    /// The menu they have open.
    pub menu: Shown,
    /// Whether they may act where work is running, by `/plot debugallowunsafe`.
    pub is_unsafe: AtomicBool,
}
