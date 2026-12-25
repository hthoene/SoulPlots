//! The settings of `config.toml`, and in `worlds` those of areas. A new one is an entry here; the
//! file, its comments, its checks and the defaults come from that.

mod acting;
mod expiry;
mod presets;
mod social;
mod time;
mod visit;
mod ways;
mod worlds;

use std::fs;
use std::path::Path;

use soulkit::config::{self, ChatStyle, List, Named, Section as _, Switch, Text, Whole};
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit::palette::{Color, Palette, Style};
use soulkit::settings;

use crate::backup::Limits;
use crate::blank::Base;
pub use acting::{ChunkProcessor, EnabledComponents, PaperComponents, Redstone};
pub use expiry::{Calibration, Expiry};
pub use presets::{Preset, Presets};
pub use social::{AreaEconomy, AreaPrices, Claim, Comments, Done, Ratings, SinglePlots};
pub use time::{TimeFormat, Zone};
pub use visit::{Chat, Forcefield, Titles};
pub use ways::{Limit, Teleport};
pub(crate) use worlds::overlap;
pub use worlds::{
    AreaChat, AreaKind, AreaSettings, Areas, ClaimSettings, Common, Events, FlagText, Generation,
    HomeSettings, Names, PlotGround, RoadGround, RoadOffset, SpawnEvents, StrictSettings, TERRAIN,
    WallGround, WorldGround,
};

/// The name of the file.
pub const FILE: &str = "config.toml";

settings! {
    /// SoulPlots' settings. A wrong value is reported with its line, and its default stays in force.
    pub struct Settings {
        /// Whether operators have all permissions of SoulPlots as long as a plugin for permissions says
        /// nothing about them. false: they need them like everybody else. Takes effect after a restart.
        op_permissions: bool = false => Switch,
        commands: Commands,
        enabled_components: EnabledComponents,
        chunk_processor: ChunkProcessor,
        paper_components: PaperComponents,
        redstone: Redstone,
        limit: Limit,
        claim: Claim,
        single_plots: SinglePlots,
        done: Done,
        ratings: Ratings,
        comments: Comments,
        teleport: Teleport,
        confirmation: Confirmation,
        titles: Titles,
        chat: Chat,
        forcefield: Forcefield,
        timeformat: TimeFormat,
        messages: Messages,
        general: General,
        queue: Queue,
        colors: Colors,
        storage: Storage,
        backup: Backup,
        schematics: Schematics,
        paths: Paths,
        downloads: Downloads,
        auto_clear_defaults: Expiry,
        /// Rules of their own for some worlds, or several for the same: [auto-clear.creative] with
        /// worlds = ["creative"] and days = 180. A plot expires as soon as one of them says so. What such
        /// a section does not say is as in [auto-clear-defaults], which holds everywhere as long as there
        /// is no such section.
        auto_clear: Named<Expiry> => auto_clear_defaults,
        api: config::Api,
        area_defaults: AreaSettings,
    }
}

settings! {
    pub struct Commands {
        /// Whether /plot also answers to /plots and /p. A name another plugin has already taken stays with
        /// it. Takes effect after a restart.
        familiar_names: bool = true => Switch,
    }
}

settings! {
    pub struct Messages {
        /// The name in brackets in front of answers to players, or a whole prefix with colours, such as
        /// "<dark_gray>[</dark_gray><gold>Plots</gold><dark_gray>]</dark_gray>". "": none.
        prefix: String = "Plots".to_owned() => Text,
        /// After how many thousandths of a second a player reads the same line again at the earliest if
        /// nothing else came in between: refusals and answers to commands. Another line and answers of
        /// several lines come at once. 0: every time. Takes effect after a restart.
        repeat_after_ms: u32 = 5000 => Whole(0, 600_000),
    }
}

settings! {
    /// Files with buildings: .schem and .nbt.
    pub struct Schematics {
        /// Whether a schematic begins at the height of the plot's floor. false: at the lowest layer that is
        /// not bedrock. One as tall as the whole area begins at its bottom in any case.
        paste_on_top: bool = true => Switch,
        /// Whether schematics of roads begin at the height of the plots' floor, or of the road if that is
        /// lower. false: at the lowest layer that is not bedrock, so that they need the whole road below its
        /// surface. Takes effect after a restart.
        paste_road_on_top: bool = true => Switch,
        /// Whether the wall counts for that as well if it is lower. Takes effect after a restart.
        use_wall_in_road_schem_height: bool = false => Switch,
        /// Whether schematics can be put on plots that have not their size. What is beyond the plot is left
        /// out.
        paste_mismatches: bool = true => Switch,
        /// Megabytes a schematic may take in the memory, and those of an area's roads together.
        max_megabytes: u32 = 64 => Whole(1, 4096),
        /// Megabytes of memory that the server may need at the same time to upgrade schematics and backups
        /// of older versions of the game. 200 are enough for the largest chest, sign or being that it takes,
        /// one with 2 MB of data. With less, the largest ones lose their data.
        upgrade_megabytes: u32 = 200 => Whole(1, 65_536),
    }
}

settings! {
    /// Folders, below that of SoulPlots or as whole paths.
    pub struct Paths {
        /// Schematics, also those of roads in GEN_ROAD_SCHEMATIC.
        schematics: String = "schematics".to_owned() => Text,
        /// What /plot template writes and reads.
        templates: String = "templates".to_owned() => Text,
        /// What /plot download writes.
        downloads: String = "downloads".to_owned() => Text,
    }
}

settings! {
    /// What /plot download tells the player.
    pub struct Downloads {
        /// Where a web server offers the folder of downloads, such as "https://example.org/plots/". The name
        /// of the file, which nobody can guess, comes behind it. "": the name of the file is told alone.
        address: String = String::new() => Text,
        /// Days until files in that folder are deleted. 0: never.
        keep_days: u32 = 30 => Whole(0, 100_000),
    }
}

settings! {
    /// Whoever clears, deletes or unlinks a plot or gives it away is asked first, and agrees with
    /// /plot confirm. Not players with the permission soulplots.confirm.bypass.
    pub struct Confirmation {
        /// Seconds until a question does not count any more.
        confirmation_timeout_seconds: u32 = 20 => Whole(1, 3600),
    }
}

/// Blocks that fall off, open something, or do harm in great numbers.
fn invalid_blocks() -> Vec<String> {
    let blocks = [
        "#doors",
        "#trapdoors",
        "#fence_gates",
        "#buttons",
        "#pressure_plates",
        "#beds",
        "#all_signs",
        "#banners",
        "#rails",
        "#shulker_boxes",
        "#flowers",
        "#saplings",
        "#crops",
        "#candles",
        "#corals",
        "#wall_corals",
        "#climbable",
        "#fire",
        "#portals",
        "#anvil",
        "#campfires",
        "#cauldrons",
        "short_grass",
        "tall_grass",
        "fern",
        "large_fern",
        "dead_bush",
        "seagrass",
        "tall_seagrass",
        "kelp",
        "kelp_plant",
        "lily_pad",
        "sugar_cane",
        "bamboo",
        "bamboo_sapling",
        "cactus",
        "brown_mushroom",
        "red_mushroom",
        "nether_wart",
        "chorus_plant",
        "chorus_flower",
        "torch",
        "wall_torch",
        "soul_torch",
        "soul_wall_torch",
        "copper_torch",
        "copper_wall_torch",
        "redstone_torch",
        "redstone_wall_torch",
        "redstone_wire",
        "repeater",
        "comparator",
        "lever",
        "tripwire",
        "tripwire_hook",
        "chest",
        "trapped_chest",
        "ender_chest",
        "barrel",
        "furnace",
        "blast_furnace",
        "smoker",
        "dispenser",
        "dropper",
        "hopper",
        "crafter",
        "brewing_stand",
        "beacon",
        "jukebox",
        "lectern",
        "spawner",
        "trial_spawner",
        "vault",
        "tnt",
        "observer",
        "piston",
        "sticky_piston",
        "piston_head",
        "moving_piston",
        "command_block",
        "chain_command_block",
        "repeating_command_block",
        "structure_block",
        "jigsaw",
        "dragon_egg",
        "cake",
    ];
    blocks.map(str::to_owned).into()
}

settings! {
    pub struct General {
        /// Blocks and tags of blocks that /plot set does not take, because they fall off, open something
        /// or bring machines to life. The permission soulplots.admin.unsafe allows them. What a version of
        /// the game does not have is passed over.
        invalid_blocks: Vec<String> = invalid_blocks() => List(Text, 10_000),
        /// Whether the wall around joined plots is closed with the blocks of the present one. false: with
        /// those of the area.
        merge_replace_wall: bool = true => Switch,
    }
}

settings! {
    pub struct Storage {
        /// How many daily copies of plots.log are kept in the folder copies. 0: none are made.
        daily_copies: u32 = 7 => Whole(0, 10_000),
    }
}

settings! {
    /// Backups of plots: their blocks with contents, biomes and beings. Players bring them back with
    /// /plot backup load.
    pub struct Backup {
        /// Whether one is made before a plot is cleared, deleted or unlinked, and before /plot set.
        automatic_backups: bool = true => Switch,
        /// How many are kept for each plot. The oldest one goes.
        backup_limit: u32 = 3 => Whole(1, 10_000),
        /// Days until a backup is deleted. 0: never because of its age.
        most_days: u32 = 0 => Whole(0, 100_000),
        /// Whether backups go when their plot is deleted or loses its owner. false: whoever claims it
        /// next can bring them back.
        delete_on_unclaim: bool = true => Switch,
        /// Hours for which admins with the permission soulplots.admin.backup.other can still bring them
        /// back then. 0: they are deleted at once.
        keep_deleted_hours: u32 = 24 => Whole(0, 100_000),
        /// Hours for which the ground of a plot that was copied, moved, swapped or brought back is kept
        /// beside that, as it came. If the server crashes within that time, SoulPlots looks whether
        /// something of it is missing, and says so on the console. 0: not at all.
        keep_arrived_hours: u32 = 24 => Whole(0, 100_000),
        /// How many megabytes that may take for all plots together. The oldest ones go.
        arrived_megabytes: u32 = 1024 => Whole(1, 1_048_576),
    }
}

settings! {
    /// How plots are cleared, deleted, joined and changed. That runs in the background, and the server
    /// goes on meanwhile.
    pub struct Queue {
        /// Whether players are told how far their work is.
        notify_progress: bool = true => Switch,
        /// Milliseconds until the first such message.
        notify_wait: u32 = 5000 => Whole(0, 3_600_000),
        /// Milliseconds between two of them.
        notify_interval: u32 = 5000 => Whole(1000, 3_600_000),
        /// Milliseconds of a tick that all works in a world may take together. When ticks are slow, they
        /// take less. Takes effect after a restart.
        max_iteration_time: u32 = 10 => Whole(1, 45),
        /// Plots that were copied, moved or swapped stay closed until the server has their ground on
        /// the disk, usually for less than a minute. After so many seconds the console names those
        /// that still wait, and again each time that has doubled.
        disk_warning: u32 = 120 => Whole(10, 86_400),
    }
}

settings! {
    /// The colours of messages: black, dark_blue, dark_green, dark_aqua, dark_red, dark_purple, gold,
    /// gray, dark_gray, blue, green, aqua, red, light_purple, yellow, white, any other as "#ffaa00", or
    /// "none" for the colour of the message around it. With " bold" behind it the text is bold, such as
    /// "red bold". Signs that hang already get another colour when SoulPlots writes them again.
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
        /// On the signs of plots: the words "ID:" and "Owner:". For signs "none" is black.
        sign_label: Style = Style::of(Color::Gold) => ChatStyle,
        /// On the signs of plots: the id.
        sign_id: Style = Style::of(Color::Gray) => ChatStyle,
        /// On the signs of plots: the names of the owners.
        sign_owner: Style = Style::of(Color::Gray) => ChatStyle,
        /// On the signs of plots: the last line, "Claimed".
        sign_claimed: Style = Style::of(Color::DarkGray) => ChatStyle,
    }
}

impl Schematics {
    /// Where those of plots begin.
    pub const fn plots_from(&self) -> Base {
        if self.paste_on_top {
            Base::Floor
        } else {
            Base::Bottom
        }
    }

    /// Where those of roads begin.
    pub const fn roads_from(&self) -> Base {
        if !self.paste_road_on_top {
            Base::Bottom
        } else if self.use_wall_in_road_schem_height {
            Base::FloorOrWall
        } else {
            Base::Floor
        }
    }

    /// The bytes one may take.
    pub fn most_bytes(&self) -> usize {
        usize::try_from(self.max_megabytes).unwrap_or(usize::MAX) << 20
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

impl Messages {
    /// What stands in front of answers; `None` if there shall be nothing.
    pub fn prefix(&self) -> Option<Message> {
        let name = self.prefix.trim();
        if name.is_empty() {
            return None;
        }
        if name.contains('<') {
            return Some(Message::markup(format!("{name} ")));
        }
        let frame = |text| Message::text(text).tone(Tone::Line);
        let name = Message::text(name).tone(Tone::Accent);
        Some(Message::join([frame("["), name, frame("] ")]))
    }
}

impl Backup {
    /// How many stay, and how long.
    pub fn limits(&self) -> Limits {
        Limits::new(self.backup_limit, self.most_days, self.keep_deleted_hours)
            .with_arrived(self.keep_arrived_hours, self.arrived_megabytes)
    }
}

impl Settings {
    /// What of these are rules of every area.
    pub const fn common(&self) -> Common {
        Common {
            done_restricts_building: self.done.restrict_building,
        }
    }
}

impl Settings {
    /// What differs from the earlier settings and counts only from the next start on.
    pub fn waiting_for_restart(&self, old: &Self) -> Vec<Problem> {
        let keys = [
            ("op-permissions", self.op_permissions != old.op_permissions),
            ("commands.familiar-names", self.commands != old.commands),
            (
                "schematics.paste-on-top",
                self.schematics.paste_on_top != old.schematics.paste_on_top,
            ),
            (
                "schematics.paste-road-on-top",
                self.schematics.roads_from() != old.schematics.roads_from(),
            ),
            (
                "queue.max-iteration-time",
                self.queue.max_iteration_time != old.queue.max_iteration_time,
            ),
        ];
        let changed = keys.iter().filter(|(_, is_changed)| *is_changed);
        changed
            .map(|(key, _)| Problem {
                key: (*key).to_owned(),
                ..Problem::of(FILE, Message::new("setup.at-start").tone(Tone::Quiet))
            })
            .collect()
    }
}

/// A mistake in what decides which plots are deleted switches that off: with the default instead,
/// plots could go that were meant to stay.
fn without_doubt((mut settings, mut problems): Read) -> Read {
    let is_about = |problem: &Problem| {
        let mut parts = problem.key.split('.');
        let table = parts.next().unwrap_or_default();
        let is_read = !problem.is_notice();
        is_read && (table.is_empty() || matches!(table, "auto-clear" | "auto-clear-defaults"))
    };
    if settings.enabled_components.plot_expiry && problems.iter().any(is_about) {
        settings.enabled_components.plot_expiry = false;
        problems.push(Problem {
            key: "enabled-components.plot-expiry".to_owned(),
            ..Problem::of(FILE, Message::new("setup.no-expiry"))
        });
    }
    (settings, problems)
}

type Read = (Settings, Vec<Problem>);

/// The settings from the plugin's folder; writes the file if there is none. Touches files.
pub fn load(folder: &Path) -> (Settings, Vec<Problem>) {
    without_doubt(config::load(&folder.join(FILE), FILE))
}

/// The same for a file that is there, as somebody has edited it. Adds nothing to it.
pub fn read(folder: &Path) -> (Settings, Vec<Problem>) {
    match fs::read_to_string(folder.join(FILE)) {
        Ok(text) => without_doubt(Settings::parse(FILE, &text)),
        Err(error) => (Settings::default(), vec![Problem::failed(FILE, &error)]),
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::check_settings;

    use super::*;

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<Settings>();
    }

    #[test]
    fn a_setting_that_is_gone_is_only_noted() {
        for value in ["true", "false"] {
            let folder = soulkit::testing::folder(&format!("settings-gone-{value}"));
            let line = format!("[enabled-components]\nplot-crossing-events = {value}\n");
            let text = Settings::default().text();
            let old = text.replace("[enabled-components]\n", &line);
            assert_ne!(old, text);
            fs::write(folder.join(FILE), &old).unwrap();
            let (settings, problems) = load(&folder);
            assert_eq!(
                (&settings, &problems),
                (&Settings::default(), &read(&folder).1)
            );
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(problems[0].is_notice() && problems[0].line.is_some());
            assert_eq!(problems[0].key, "enabled-components.plot-crossing-events");
            assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), old);
        }
    }

    #[test]
    fn a_mistake_about_expiry_switches_it_off() {
        let read = |text: &str| without_doubt(Settings::parse(FILE, text));
        let on = "enabled-components.plot-expiry = true\n";
        let (settings, problems) = read(&format!("{on}[auto-clear.a]\ndays = 5"));
        assert!(settings.enabled_components.plot_expiry, "{problems:?}");
        assert_eq!(settings.auto_clear.get("a").unwrap().days, 5);
        for wrong in [
            "[auto-clear.a]\ndays = \"many\"",
            "[auto-clear.a]\nday = 400",
            "[auto-clear-defaults]\nthreshold = -2",
            "[auto-clear-defaults]\ncalibration = 5",
            "auto-clear = 5",
            "[auto-clear.a",
        ] {
            let (settings, problems) = read(&format!("{on}{wrong}"));
            let last = problems.last().unwrap();
            assert!(!settings.enabled_components.plot_expiry, "{wrong}");
            assert!(problems.len() > 1 || !wrong.ends_with(']'), "{last:?}");
        }
        let (settings, _) = read(&format!("{on}[limit]\nmax-plots = 0"));
        assert!(settings.enabled_components.plot_expiry);
    }
}
