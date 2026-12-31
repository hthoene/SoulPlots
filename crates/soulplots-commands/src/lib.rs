//! SoulPlots' commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`. The areas are the sections of the specification.

#![forbid(unsafe_code)]

pub mod access;
mod admin;
pub mod arrive;
mod ask;
mod backup;
mod begin;
#[allow(
    clippy::module_inception,
    reason = "the command has the name of its section"
)]
mod claim;
mod cluster;
pub mod file;
mod find;
mod flag;
pub mod foreign;
mod ground;
mod kind;
mod look;
mod member;
mod merge;
pub mod packs;
pub mod pay;
#[cfg(test)]
mod reference;
mod road;
pub mod seen;
mod setting;
mod setup;
mod social;
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
#[allow(
    missing_docs,
    missing_debug_implementations,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::must_use_candidate,
    clippy::new_without_default,
    dead_code,
    reason = "for tests, also those of the plugin"
)]
pub mod testing;

use soulkit::command::{self, App, Caller};
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulplots_core::analysis::Values;
use soulplots_core::view::WorldKey;

use arrive::Trip;
pub use pay::{Bank, Unpaid};
pub use seen::{
    Change, Changer, Edit, InRegions, LoadedWorld, Renewed, Running, Saved, Seen, Server, Stand,
    Trial, Trimming,
};
pub use setup::Draft;

use access::Spot;
pub use file::{Export, ExportAnswer, Exports, Found, Schematics};

/// The plugin, as its commands and their argument types see it.
#[derive(Clone, Copy, Debug)]
pub struct SoulPlots;

impl App for SoulPlots {
    type Own = Seen;
    type Effect = Effect;
}

/// What a command can want besides an answer. The plugin does it. Plots are not among it: commands
/// change them through [`Seen::change`].
pub enum Effect {
    /// Tells the sender something and takes players somewhere.
    Travel {
        /// What the sender is told at once.
        lines: Vec<Message>,
        /// Who goes where.
        trips: Vec<Trip>,
    },
    /// Tells the sender something, and other players, too.
    Tell {
        /// What the sender is told.
        lines: Vec<Message>,
        /// Who else is told what.
        others: Vec<(u128, Message)>,
    },
    /// Looks up the biome of a block and answers with it.
    Biome {
        /// The name of the world.
        world: std::sync::Arc<str>,
        /// The block.
        at: BlockPos,
        /// Makes the answer. It gets `None` if the chunk is not loaded.
        answer: BiomeAnswer,
    },
    /// Counts the beings on a plot and answers with it.
    Beings {
        /// Which plot.
        spot: Spot,
        /// Makes the answer.
        answer: BeingsAnswer,
    },
    /// Measures how much work is in plots and answers with it.
    Measure {
        /// Which plots.
        spots: Vec<Spot>,
        /// Makes the answer.
        answer: ValuesAnswer,
    },
    /// Points the compass of a player to a place in the world they are in, and says so.
    Point {
        /// Whose.
        who: u128,
        /// The world.
        world: WorldKey,
        /// x and z.
        at: [f64; 2],
        /// What they are told then.
        line: Message,
    },
    /// Opens a menu for the sender.
    Menu {
        /// What it asks.
        title: Message,
        /// What can be clicked, from left to right.
        buttons: Vec<Button>,
    },
    /// Writes plots or roads into files and says when that is done.
    Export(Exports),
}

/// Something to click on in a menu, which closes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    /// The id of the item it looks like.
    pub item: String,
    /// What it stands for.
    pub name: Message,
    /// What stands below that.
    pub lore: Vec<Message>,
    /// The command it types for the player.
    pub line: String,
}

/// Makes an answer from the name of a biome.
pub type BiomeAnswer = Box<dyn FnOnce(Option<String>) -> Vec<Message> + Send>;

/// Makes an answer from what was measured of each plot; `None` where that was not possible.
pub type ValuesAnswer = Box<dyn FnOnce(Vec<Option<Values>>) -> Vec<Message> + Send>;

/// Makes an answer from the numbers of beings, in the order of the flags `entity-cap`, `mob-cap`,
/// `animal-cap`, `hostile-cap`, `misc-cap` and `vehicle-cap`. It gets `None` if they cannot be
/// counted.
pub type BeingsAnswer = Box<dyn FnOnce(Option<[u32; 6]>) -> Vec<Message> + Send>;

impl std::fmt::Debug for Effect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Travel { lines, trips } => f
                .debug_struct("Travel")
                .field("lines", lines)
                .field("trips", trips)
                .finish(),
            Self::Tell { lines, others } => f
                .debug_struct("Tell")
                .field("lines", lines)
                .field("others", others)
                .finish(),
            Self::Biome { world, at, .. } => f
                .debug_struct("Biome")
                .field("world", world)
                .field("at", at)
                .finish_non_exhaustive(),
            Self::Beings { spot, .. } => f
                .debug_struct("Beings")
                .field("spot", spot)
                .finish_non_exhaustive(),
            Self::Measure { spots, .. } => f
                .debug_struct("Measure")
                .field("spots", spots)
                .finish_non_exhaustive(),
            Self::Point { who, at, .. } => f
                .debug_struct("Point")
                .field("who", who)
                .field("at", at)
                .finish_non_exhaustive(),
            Self::Export(exports) => exports.fmt(f),
            Self::Menu { title, buttons } => f
                .debug_struct("Menu")
                .field("title", title)
                .field("buttons", buttons)
                .finish(),
        }
    }
}

/// The sender of a command and the server around them.
pub type Asker<'a> = &'a dyn Caller<SoulPlots>;

/// A command of SoulPlots.
pub type Command = command::Command<SoulPlots>;

/// Commands that share a first word.
pub type Group = command::Group<SoulPlots>;

const OWN_NAMES: usize = 2;
/// Our own names of the first word, then the familiar ones, which a setting takes away.
const NAMES: &[&str] = &["plot", "soulplots", "plots", "p"];

/// The first word of all commands.
const PLOT: Group = Group::new(NAMES.split_at(OWN_NAMES).0)
    .familiar(NAMES.split_at(OWN_NAMES).1)
    .alone("help");

/// All names of our command if `word` is one of them; empty for commands of others.
pub fn names_of(word: &str) -> &'static [&'static str] {
    if NAMES.contains(&word) { NAMES } else { &[] }
}

/// The commands of each area, which has a folder here and in `lang/`.
pub const COMMANDS: command::Commands<SoulPlots> = &[
    claim::COMMANDS,
    ground::COMMANDS,
    file::COMMANDS,
    backup::COMMANDS,
    merge::COMMANDS,
    member::COMMANDS,
    find::COMMANDS,
    flag::COMMANDS,
    setting::COMMANDS,
    social::COMMANDS,
    road::COMMANDS,
    setup::COMMANDS,
    cluster::COMMANDS,
    admin::COMMANDS,
];

#[cfg(test)]
mod tests {
    use soulkit::testing::{check_commands, check_languages, check_random_lines};

    use super::*;
    use crate::testing::{Town, english};

    #[test]
    fn languages_fit() {
        check_languages(concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"));
    }

    #[test]
    fn descriptions_and_texts_are_complete() {
        // The core and the plugin have texts as well.
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let anna = Town::new().anna();
        check_commands(COMMANDS, &anna, &english(), source);
    }

    #[test]
    fn no_command_fails_on_random_lines() {
        let words = [
            "plot",
            "p",
            "2",
            "plugin",
            "1;1",
            "world;2;1",
            "-3;0",
            "*",
            "Ben,Cleo",
            "last",
            "flag",
            "set",
            "add",
            "remove",
            "use",
            "stone,#signs",
            "pvp",
            "true",
            "mine",
            "fuzzy",
            "home",
            "reload",
            "confirm",
            "merge",
            "all",
            "floor",
            "stone:50,dirt",
            "alias",
            "sethome",
            "toggle",
            "rate",
            "5,3",
            "inbox",
            "owner",
            "delete",
            "2,2",
            "grant",
            "setup",
            "area",
            "create",
            "size=5",
            "pos1",
            "defaults",
            "help",
            "purge",
            "owner:Ben",
            "unknown:true",
            "area:world",
            "debug",
            "database",
            "check",
            "backup",
            "copy",
            "2",
            "load",
            "schematic",
            "paste",
            "house",
            "saveall",
            "download",
            "crs",
            "debugroadregen",
            "region",
            "regenallroads",
            "stop",
            "cluster",
            "create",
            "resize",
            "helpers",
        ];
        check_random_lines(COMMANDS, &Town::new().anna(), &words);
    }
}
