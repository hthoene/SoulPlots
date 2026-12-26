//! What holds for the machines and mobs of all areas, and what is switched on at all.

use soulkit::config::{Switch, Whole};
use soulkit::settings;

use super::Settings;
use crate::view::{Acting, Litter, PerChunk};

settings! {
    pub struct Redstone {
        /// Whether redstone and pistons stand still on plots nobody is on at the moment.
        disable_unoccupied: bool = false => Switch; mark(careful),
        /// Whether they stand still while neither an owner nor anybody trusted or added is online. Not on
        /// plots of the server.
        disable_offline: bool = false => Switch; mark(careful),
    }
}

settings! {
    pub struct EnabledComponents {
        /// Whether plots can cost money. It needs a plugin that provides an economy, and economy.use of
        /// the area.
        economy: bool = false => Switch; mark(careful),
        /// Whether /plot components offers the entries of components.toml.
        component_presets: bool = true => Switch; mark(normal),
        /// Whether a beacon acts only on players in its own plot.
        disable_beacon_effect_overflow: bool = true => Switch; mark(normal),
        /// Whether owners hear on entering their plot how many new comments there are, if they have the
        /// permission soulplots.comments.notifications.enabled.
        comment_notifier: bool = true => Switch; mark(normal),
        /// Whether plots of players who stay away expire: [auto-clear-defaults].
        plot_expiry: bool = false => Switch; mark(careful),
        /// Whether chunks of plot worlds and areas hold only so many blocks and beings: [chunk-processor].
        chunk_processor: bool = false => Switch; mark(careful),
        /// Whether staff are asked about the plots of banned players on entering them, as about expired
        /// ones. A plot of several owners counts when all of them are banned. The WebAssembly package
        /// has to be allowed to read the list: /wasm grant soulplots server.lists.
        ban_deleter: bool = false => Switch; mark(careful),
        /// Whether animals, villagers and monsters on roads are removed. Looked at is what is near
        /// players. Whoever carries a player stays.
        kill_road_mobs: bool = false => Switch; mark(careful),
        /// The same for items lying around.
        kill_road_items: bool = false => Switch; mark(careful),
        /// The same for boats and minecarts without a player. What lies in their chests goes with them.
        kill_road_vehicles: bool = false => Switch; mark(careful),
        /// Whether that includes tamed and leashed mobs.
        kill_owned_road_mobs: bool = false => Switch; mark(careful),
        /// Whether that includes mobs with a name of their own.
        kill_named_road_mobs: bool = false => Switch; mark(careful),
        /// Ticks between two such looks at the roads.
        kill_road_interval_ticks: u32 = 10 => Whole(1, 12_000); mark(careful) unit "ticks",
        /// Whether placeholders are filled in: those of SoulPlots, such as %soulplots_currentplot_owner%, in
        /// the texts of other plugins, and those of other plugins in greetings, farewells and titles of
        /// plots.
        external_placeholders: bool = true => Switch; mark(careful),
    }
    gone {
        "plot-crossing-events" => "Players are followed for other plugins whenever one listens.",
    }
}

settings! {
    /// What a single chunk may hold, once enabled-components.chunk-processor is on. Roads count as well.
    /// The flags for beings, such as entity-cap, limit whole plots and need none of this.
    pub struct ChunkProcessor {
        /// Blocks with contents or data of their own, such as chests, signs, heads and hoppers. Players
        /// cannot place more of them, and /plot set takes none at all. Those there already stay.
        max_tiles: u32 = 4096 => Whole(0, 1_000_000); mark(careful),
        /// Animals, monsters, vehicles, armour stands, frames and the like. More do not appear. If a
        /// chunk with more is loaded, animals, villagers, monsters and shots go until so many are left:
        /// none with a name, tame or on a leash. Items lying around do not count.
        max_entities: u32 = 512 => Whole(0, 1_000_000); mark(careful),
        /// Whether blocks are not updated by their neighbours at all, as with the flag disable-physics on
        /// every plot and road.
        disable_physics: bool = false => Switch; mark(careful),
        /// Whether chunks that no claimed plot needs, by the same rule as for /plot trim, are left out of
        /// the saves as long as nobody has changed anything in them: they are made again when somebody
        /// comes. That keeps the files of plot worlds small. What is on the disk already stays
        /// there. Needs a Soulshale that can leave chunks out of the saves; the console says if not.
        auto_trim: bool = false => Switch; mark(careful),
    }
}

settings! {
    pub struct PaperComponents {
        /// Whether mobs look for no way out of their plot. That keeps most animals and monsters in, but not
        /// those that fly or drift, such as ghasts, bats and squids, nor endermen.
        entity_pathing: bool = true => Switch; mark(careful),
    }
}

impl Settings {
    /// The same as the handlers ask for it.
    pub const fn acting(&self) -> Acting {
        let components = &self.enabled_components;
        Acting {
            roads: Litter {
                mobs: components.kill_road_mobs,
                items: components.kill_road_items,
                vehicles: components.kill_road_vehicles,
                owned: components.kill_owned_road_mobs,
                named: components.kill_named_road_mobs,
                every_ticks: components.kill_road_interval_ticks,
            },
            needs_visitor: self.redstone.disable_unoccupied,
            needs_member: self.redstone.disable_offline,
            keeps_beacons: components.disable_beacon_effect_overflow,
            keeps_mobs: self.paper_components.entity_pathing,
            chunks: if components.chunk_processor {
                Some(PerChunk {
                    most_blocks: self.chunk_processor.max_tiles,
                    most_beings: self.chunk_processor.max_entities,
                    is_still: self.chunk_processor.disable_physics,
                })
            } else {
                None
            },
            skips_untouched: components.chunk_processor && self.chunk_processor.auto_trim,
        }
    }
}
