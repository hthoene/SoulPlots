//! What holds for the machines and mobs of all areas, and what is switched on at all.

use soulkit::config::{Switch, Whole};
use soulkit::settings;

use super::Settings;
use crate::view::{Acting, Litter};

settings! {
    pub struct Redstone {
        /// Whether redstone and pistons stand still on plots nobody is on at the moment.
        disable_unoccupied: bool = false => Switch,
        /// Whether they stand still while neither an owner nor anybody trusted or added is online. Not on
        /// plots of the server.
        disable_offline: bool = false => Switch,
    }
}

settings! {
    pub struct EnabledComponents {
        /// Whether plots can cost money. It needs a plugin that provides an economy, and economy.use of
        /// the area.
        economy: bool = false => Switch,
        /// Whether /plot components offers the entries of components.toml.
        component_presets: bool = true => Switch,
        /// Whether a beacon acts only on players in its own plot.
        disable_beacon_effect_overflow: bool = true => Switch,
        /// Whether owners hear on entering their plot how many new comments there are, if they have the
        /// permission soulplots.comments.notifications.enabled.
        comment_notifier: bool = true => Switch,
        /// Whether plots of players who stay away expire: [auto-clear-defaults].
        plot_expiry: bool = false => Switch,
        /// Whether staff are asked about the plots of banned players on entering them, as about expired
        /// ones. A plot of several owners counts when all of them are banned. The WebAssembly package
        /// has to be allowed to read the list: /wasm grant soulplots server.lists.
        ban_deleter: bool = false => Switch,
        /// Whether animals, villagers and monsters on roads are removed. Looked at is what is near
        /// players. Whoever carries a player stays.
        kill_road_mobs: bool = false => Switch,
        /// The same for items lying around.
        kill_road_items: bool = false => Switch,
        /// The same for boats and minecarts without a player. What lies in their chests goes with them.
        kill_road_vehicles: bool = false => Switch,
        /// Whether that includes tamed and leashed mobs.
        kill_owned_road_mobs: bool = false => Switch,
        /// Whether that includes mobs with a name of their own.
        kill_named_road_mobs: bool = false => Switch,
        /// Ticks between two such looks at the roads.
        kill_road_interval_ticks: u32 = 10 => Whole(1, 12_000),
        /// Whether placeholders are filled in: those of SoulPlots, such as %soulplots_currentplot_owner%, in
        /// the texts of other plugins, and those of other plugins in greetings, farewells and titles of
        /// plots.
        external_placeholders: bool = true => Switch,
        /// Whether other plugins hear who comes to plots and leaves them, by the event soulplots:crossed. It
        /// is off because the server tells no plugin whether anybody listens.
        plot_crossing_events: bool = false => Switch,
    }
}

settings! {
    pub struct PaperComponents {
        /// Whether mobs look for no way out of their plot. That keeps most animals and monsters in, but not
        /// those that fly or drift, such as ghasts, bats and squids, nor endermen.
        entity_pathing: bool = true => Switch,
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
        }
    }
}
