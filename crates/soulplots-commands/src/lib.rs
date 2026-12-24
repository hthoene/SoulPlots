//! SoulPlots' commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`. The areas are the sections of the specification.

#![forbid(unsafe_code)]

pub mod access;
mod admin;
pub mod arrive;
mod begin;
#[allow(
    clippy::module_inception,
    reason = "the command has the name of its section"
)]
mod claim;
mod find;
mod flag;
mod ground;
mod kind;
mod look;
mod member;
mod merge;
#[cfg(test)]
mod reference;
pub mod seen;
#[cfg(test)]
mod testing;

use soulkit::command::{self, App, Caller};
use soulkit::message::Message;
use soulkit::pos::BlockPos;

use arrive::Trip;
pub use seen::{Edit, Renewed, Saved, Seen, Server};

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
}

/// Makes an answer from the name of a biome.
pub type BiomeAnswer = Box<dyn FnOnce(Option<String>) -> Vec<Message> + Send>;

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
        }
    }
}

/// The sender of a command and the server around them.
pub type Asker<'a> = &'a dyn Caller<SoulPlots>;

/// A command of SoulPlots.
pub type Command = command::Command<SoulPlots>;

/// Commands that share a first word.
pub type Group = command::Group<SoulPlots>;

/// The first word of all commands.
const PLOT: Group = Group::new(&["plot", "soulplots"]).familiar(&[
    "plots",
    "p",
    "plotsquared",
    "p2",
    "ps",
    "2",
    "plotme",
]);

/// The commands of each area, which has a folder here and in `lang/`.
pub const COMMANDS: command::Commands<SoulPlots> = &[
    claim::COMMANDS,
    ground::COMMANDS,
    merge::COMMANDS,
    member::COMMANDS,
    find::COMMANDS,
    flag::COMMANDS,
    admin::COMMANDS,
];

#[cfg(test)]
mod tests {
    use soulkit::testing::{check_commands, check_random_lines};

    use super::*;
    use crate::testing::{Town, english};

    #[test]
    fn descriptions_and_texts_are_complete() {
        // The core and the plugin have texts as well.
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let anna = Town::new().anna();
        check_commands(COMMANDS, &anna, &english(), source);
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
        ];
        check_random_lines(COMMANDS, &anna, &words);
    }
}
