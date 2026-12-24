//! What holds for the machines and mobs of all areas, and what is switched on at all.

use soulkit::config::Switch;
use soulkit::settings;

use super::Settings;
use crate::view::Acting;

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
        Acting {
            needs_visitor: self.redstone.disable_unoccupied,
            needs_member: self.redstone.disable_offline,
            keeps_beacons: self.enabled_components.disable_beacon_effect_overflow,
            keeps_mobs: self.paper_components.entity_pathing,
        }
    }
}
