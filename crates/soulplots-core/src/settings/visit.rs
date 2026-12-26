//! What players read and feel when they come to plots.

use soulkit::config::{Decimal, Switch, Whole};
use soulkit::settings;

settings! {
    /// The title players see when they enter a plot. The flag titles of a plot decides otherwise, and
    /// every player can turn titles off for themselves with /plot toggle titles.
    pub struct Titles {
        /// Whether plots show one.
        display_titles: bool = true => Switch; mark(normal),
        /// Ticks until it is there. A second has 20.
        titles_fade_in: u32 = 10 => Whole(0, 72_000); mark(normal) unit "ticks",
        /// Ticks it stays.
        titles_stay: u32 = 50 => Whole(0, 72_000); mark(normal) unit "ticks",
        /// Ticks until it is gone.
        titles_fade_out: u32 = 20 => Whole(0, 72_000); mark(normal) unit "ticks",
        /// Whether it is written above the hotbar instead of in the middle of the screen.
        titles_as_actionbar: bool = false => Switch; mark(normal),
        /// Whether plots of the server show one, too, if they have none of their own (plot-title).
        display_default_on_server_plot: bool = false => Switch; mark(normal),
    }
}

settings! {
    /// Whether there is plot chat at all, each area says for itself: chat.enabled and chat.forced.
    pub struct Chat {
        /// Whether greetings, farewells and the news who comes and goes are written above the hotbar
        /// instead of in the chat.
        notification_as_actionbar: bool = false => Switch; mark(normal),
        /// Whether the console shows what is said in plot chat.
        log_plotchat_to_console: bool = true => Switch; mark(careful),
    }
}

settings! {
    /// Plots with the flag forcefield push strangers away from everybody who belongs to them.
    pub struct Forcefield {
        /// How near a stranger can come, in blocks.
        radius: f64 = 5.0 => Decimal(0.5, 64.0); mark(normal) unit "blocks",
        /// How hard they are pushed, in blocks per tick.
        strength: f64 = 0.5 => Decimal(0.05, 4.0); mark(normal) unit "blocks per tick",
    }
}
