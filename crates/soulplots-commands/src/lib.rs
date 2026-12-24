//! SoulPlots' commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`. The areas are the sections of the specification.

#![forbid(unsafe_code)]

mod find;
#[cfg(test)]
mod reference;

use std::convert::Infallible;

use soulkit::command::{self, App};

/// The plugin, as its commands and their argument types see it.
#[derive(Clone, Copy, Debug)]
pub struct SoulPlots;

impl App for SoulPlots {
    type Own = ();
    /// No command wants anything besides an answer yet.
    type Effect = Infallible;
}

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
pub const COMMANDS: command::Commands<SoulPlots> = &[find::COMMANDS];

#[cfg(test)]
mod tests {
    use soulkit::testing::{English, Somebody, check_commands, check_random_lines};

    use super::*;

    /// The texts as players see them.
    pub fn english() -> English {
        English::read(
            "soulplots",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"),
        )
    }

    #[test]
    fn descriptions_and_texts_are_complete() {
        // The core and the plugin have texts as well.
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let anna = Somebody::player(());
        check_commands(COMMANDS, &anna, &english(), source);
        check_random_lines(COMMANDS, &anna, &["plot", "p", "2", "plugin", "version"]);
    }
}
