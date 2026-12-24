//! The settings of `config.toml`, and in `worlds` those of areas. A new one is an entry here; the
//! file, its comments, its checks and the defaults come from that.

mod time;
mod ways;
mod worlds;

use std::path::Path;

use soulkit::config::{self, ChatStyle, Switch, Whole};
use soulkit::files::Problem;
use soulkit::message::Tone;
use soulkit::palette::{Color, Palette, Style};
use soulkit::settings;

pub use time::{TimeFormat, Zone};
pub use ways::{Limit, Teleport};
pub use worlds::{Areas, GroundSettings, PlotGround, RoadGround, WallGround, WorldGround};

/// The name of the file.
pub const FILE: &str = "config.toml";

settings! {
    /// SoulPlots' settings. A wrong value is reported with its line, and its default stays in force.
    pub struct Settings {
        /// Whether operators have all permissions of SoulPlots as long as a plugin for permissions says
        /// nothing about them. false: they need them like everybody else. Takes effect after a restart.
        op_permissions: bool = false => Switch,
        commands: Commands,
        limit: Limit,
        teleport: Teleport,
        timeformat: TimeFormat,
        messages: Messages,
        colors: Colors,
    }
}

settings! {
    pub struct Commands {
        /// Whether /plot also answers to the other names players know from elsewhere: /plots, /p,
        /// /plotsquared, /p2, /ps, /2 and /plotme. A name another plugin has already taken stays with it.
        /// Takes effect after a restart.
        familiar_names: bool = true => Switch,
    }
}

settings! {
    pub struct Messages {
        /// After how many thousandths of a second a player who is refused something reads the same text
        /// again at the earliest. Another text comes at once. 0: every time. Takes effect after a restart.
        repeat_after_ms: u32 = 5000 => Whole(0, 600_000),
    }
}

settings! {
    /// The colours of messages: black, dark_blue, dark_green, dark_aqua, dark_red, dark_purple, gold,
    /// gray, dark_gray, blue, green, aqua, red, light_purple, yellow, white, any other as "#ffaa00", or
    /// "none" for the colour of the message around it. With " bold" behind it the text is bold, such as
    /// "red bold".
    pub struct Colors {
        /// Plain sentences.
        text: Style = Style::of(Color::Gray) => ChatStyle,
        /// Hints and explanations.
        hint: Style = Style::of(Color::Gray) => ChatStyle,
        /// What a command has changed, and the names of switches.
        done: Style = Style::of(Color::DarkAqua) => ChatStyle,
        /// Refusals and mistakes.
        error: Style = Style::of(Color::Red) => ChatStyle,
        /// Values: plots, players, amounts, permissions.
        value: Style = Style::of(Color::Gold) => ChatStyle,
        /// Names in lists, most of them to click on.
        name: Style = Style::of(Color::Gold) => ChatStyle,
        /// Commands a message offers to type or click.
        command: Style = Style::of(Color::Gold) => ChatStyle,
        /// Titles of lists.
        heading: Style = Style::of(Color::Gold) => ChatStyle,
        /// Lines, dashes and brackets of lists and help. "none" leaves out the lines beside a title.
        frame: Style = Style::of(Color::DarkGray) => ChatStyle,
    }
}

impl Colors {
    /// Which tone has which colour.
    pub const fn palette(&self) -> Palette {
        Palette::new()
            .with_style(Tone::Plain, self.text)
            .with_style(Tone::Neutral, self.text)
            .with_style(Tone::Quiet, self.hint)
            .with_style(Tone::Done, self.done)
            .with_style(Tone::Error, self.error)
            .with_style(Tone::Marked, self.error)
            .with_style(Tone::Alert, self.error)
            .with_style(Tone::Value, self.value)
            .with_style(Tone::Place, self.value)
            .with_style(Tone::Saved, self.value)
            .with_style(Tone::Accent, self.name)
            .with_style(Tone::Command, self.command)
            .with_style(Tone::Heading, self.heading)
            .with_style(Tone::Label, self.frame)
            .with_style(Tone::Line, self.frame)
    }
}

/// The settings from the plugin's folder; writes the file if there is none. Touches files.
pub fn load(folder: &Path) -> (Settings, Vec<Problem>) {
    config::load(&folder.join(FILE), FILE)
}

#[cfg(test)]
mod tests {
    use soulkit::testing::check_settings;

    use super::*;

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<Settings>();
    }
}
