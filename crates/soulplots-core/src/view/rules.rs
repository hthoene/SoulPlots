//! What holds in a whole area, ready for decisions. Made from the settings when they are read.

use std::sync::Arc;

use soulkit_protect::Origin;
use soulkit_protect::effect::GameMode;

use super::Arrival;
use crate::flag::Defaults;
use crate::money::Prices;

/// The rules of an area. The defaults are the original's.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each one is a setting of its own"
)]
#[derive(Clone, Debug)]
pub struct Rules {
    /// The setting `flags`: what holds at plots that say nothing themselves.
    pub flags: Defaults,
    /// The setting `road.flags`. On the road only what stands here is permitted.
    pub roads: Defaults,
    /// `generator.terrain`: whose ground the plots stand on.
    pub terrain: Terrain,
    /// `generator.restore_terrain`: whether clearing brings back a landscape that is all the world's.
    pub restores_terrain: bool,
    /// Whether the area is a whole world the server itself generates (`generator.type`).
    pub is_augmented: bool,
    /// `plot.height` of a single plot: there one arrives at it, not on the highest block.
    pub floor: Option<i32>,
    /// `world.min_height` and `world.max_height`: where players may build, both included.
    pub heights: [i32; 2],
    /// The lowest layer if it is bedrock (`plot.bedrock`), which nobody breaks.
    pub bedrock: Option<i32>,
    /// The setting `done.restrict-building`: nobody builds on plots that are done.
    pub done_restricts_building: bool,
    /// Which beings may appear: `natural_mob_spawning`, `mob_spawner_spawning`, `event.spawn`.
    pub origins: Origins,
    /// `misc_spawn_unowned`: things may be put up on plots without an owner.
    pub has_things_unowned: bool,
    /// `world.gamemode`: the game mode of everybody in the area; `None`: it stays as it is.
    pub game_mode: Option<GameMode>,
    /// `world.border` with `world.border_size`: so many plots beyond the farthest one that has an
    /// owner the world ends; `None`: it does not.
    pub border: Option<u32>,
    /// The settings below `chat`.
    pub chat: Chat,
    /// The settings below `strict`.
    pub strict: Strict,
    /// `home.default`: where one arrives at a plot without a home.
    pub home: Arrival,
    /// `home.nonmembers`: the same for strangers.
    pub guest_home: Arrival,
    /// `economy`: what plots cost; `None` if nothing.
    pub prices: Option<Arc<Prices>>,
    /// `plot.auto_merge`: a claimed plot is joined with those of its owner beside it.
    pub joins_claimed: bool,
    /// `new_world_starts_empty`: another world under the name of the old one does not get its plots.
    pub new_world_starts_empty: bool,
    /// The settings below `schematic`.
    pub schematic: Arc<OnClaim>,
}

/// What a plot begins with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnClaim {
    /// The schematic that is put on every plot that is claimed; `None` for none.
    pub always: Option<String>,
    /// Those a player can choose from.
    pub choice: Vec<String>,
}

/// Whose ground an area has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Terrain {
    /// Its own, as its settings say.
    #[default]
    None,
    /// The same, with the ores of the world below the floor of its plots.
    Ore,
    /// The world's on the plots. Roads and walls are as the settings say.
    Road,
    /// The world's. Plots are only borders in it.
    All,
    /// The world's as well, but what was there is [in a file](crate::original::Originals).
    Kept,
}

/// Chat that stays in the plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chat {
    /// `enabled`: there is plot chat at all.
    pub is_enabled: bool,
    /// `forced`: also for whoever has not turned it on.
    pub is_forced: bool,
}

/// Switches that close gaps of the original.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Strict {
    /// `pushing-vehicles`: walking into a boat or minecart asks whether one may use it.
    pub pushing_vehicles: bool,
    /// `double-chests`: the half that lies in another plot is asked, too.
    pub double_chests: bool,
    /// `mace-pushes`: whom the smash of a mace pushes is asked like whom it hits.
    pub mace_pushes: bool,
}

/// Some ways for beings to come into the world. Tame ones may always.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origins(u8);

impl Default for Rules {
    fn default() -> Self {
        Self {
            flags: Defaults::default(),
            roads: Defaults::default(),
            terrain: Terrain::None,
            restores_terrain: false,
            is_augmented: false,
            floor: None,
            heights: [-63, 320],
            bedrock: Some(-64),
            done_restricts_building: false,
            origins: Origins::of(&[Origin::Plugin]),
            has_things_unowned: false,
            game_mode: Some(GameMode::Creative),
            border: None,
            chat: Chat {
                is_enabled: true,
                is_forced: false,
            },
            strict: Strict::default(),
            home: Arrival::Side,
            guest_home: Arrival::Side,
            prices: None,
            joins_claimed: false,
            new_world_starts_empty: false,
            schematic: Arc::default(),
        }
    }
}

impl Origins {
    /// These ways. `event.spawn.egg` is [`Origin::Egg`], which holds for dispensers as well.
    pub fn of(origins: &[Origin]) -> Self {
        Self(origins.iter().fold(0, |all, &origin| all | bit(origin)))
    }

    /// Whether a being may come like this.
    #[inline]
    pub const fn has(self, origin: Origin) -> bool {
        matches!(origin, Origin::Tame) || self.0 & bit(origin) != 0
    }
}

const fn bit(origin: Origin) -> u8 {
    match origin {
        Origin::Nature => 1,
        Origin::Spawner => 2,
        Origin::Egg | Origin::Dispenser => 4,
        Origin::Breeding => 8,
        Origin::Plugin => 16,
        Origin::Tame => 0,
    }
}
