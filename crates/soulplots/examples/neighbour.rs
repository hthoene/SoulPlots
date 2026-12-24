//! Another plugin on the server, for `scripts/server.py test`. It uses what `docs/for-developers.md`
//! offers and nothing else. It writes every event of SoulPlots to the console, as
//! `heard <name>: <lines joined by |>`, and has a command whose answers begin with `neighbour: `:
//!
//! - `/neighbour may <player|nobody> <place|break|interact|enter> <x> <y> <z>` answers `true`
//! - `/neighbour read <player> <text>` answers the text with its placeholders replaced
//! - `/neighbour refuse <text>` refuses from now on whatever SoulPlots asks with this in it;
//!   without a text, nothing
//! - `/neighbour grant <player> <permission>`; it ends when the player leaves

use std::sync::{Mutex, MutexGuard, PoisonError};

use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::services::{self, Action};
use soulkit_server::sdk::{
    BlockPos, Concurrent, ConcurrentPlugin, World, export_plugin, info, raw,
};

/// What SoulPlots asks before it does something.
const ASK: &str = "soulplots:ask";
/// What it only tells.
const TOLD: [&str; 4] = [
    "soulplots:plot",
    "soulplots:cluster",
    "soulplots:ground",
    "soulplots:crossed",
];

/// The plugin.
struct Neighbour {
    /// What is refused; empty for nothing.
    refused: Mutex<String>,
}

impl Neighbour {
    fn refused(&self) -> MutexGuard<'_, String> {
        self.refused.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn answer(&self, line: &str) -> Result<String> {
        let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
        let (first, second) = rest.split_once(' ').unwrap_or((rest, ""));
        match what {
            "may" => may(first, second),
            "read" => services::resolve_placeholders(player(first)?, second),
            "refuse" => {
                rest.clone_into(&mut self.refused());
                Ok(format!("refuses {rest}"))
            }
            "grant" => {
                raw::commands::grant(Player::find(first)?.uuid(), second, true, 0)?;
                Ok(second.to_owned())
            }
            _ => Ok(format!("unknown: {what}")),
        }
    }
}

fn player(name: &str) -> Result<Option<Uuid>> {
    if name == "nobody" {
        return Ok(None);
    }
    Ok(Some(Player::find(name)?.uuid()))
}

fn may(who: &str, question: &str) -> Result<String> {
    let words: Vec<_> = question.split(' ').collect();
    let [what, at @ ..] = &*words else {
        return Ok("nothing is asked".to_owned());
    };
    let action = match *what {
        "place" => Action::Place,
        "break" => Action::Break,
        "interact" => Action::Interact,
        "enter" => Action::Enter,
        _ => return Ok(format!("no action: {what}")),
    };
    let mut at = at.iter().map(|word| word.parse().unwrap_or_default());
    let mut next = || at.next().unwrap_or_default();
    let (x, y, z) = (next(), next(), next());
    let world = World(raw::worlds::find("minecraft:overworld")?);
    let may = services::may(player(who)?, action, world, BlockPos { x, y, z })?;
    Ok(may.to_string())
}

/// Writes an event to the console.
fn heard(name: &str, data: &[u8]) -> String {
    let text = String::from_utf8_lossy(data).trim_end().to_owned();
    info!("heard {name}: {}", text.replace('\n', "|"));
    text
}

impl ConcurrentPlugin for Neighbour {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        for name in TOLD {
            load.on_custom(name)?.handle(move |_, _, event| {
                heard(name, event.data());
                Ok(())
            })?;
        }
        load.on_custom(ASK)?.handle(|this, _, event| {
            let text = heard(ASK, event.data());
            let refused = this.refused();
            if !refused.is_empty() && text.contains(&**refused) {
                event.cancel();
            }
            Ok(())
        })?;
        let line =
            Command::argument("line", ArgType::GreedyString).executes(|this: &Self, _, given| {
                let text = this.answer(given.string("line").unwrap_or_default())?;
                given.reply(&Text::plain(format!("neighbour: {text}")))?;
                Ok(1)
            });
        load.command(Command::literal("neighbour").requires_level(2).then(line))?;
        Ok(Self {
            refused: Mutex::default(),
        })
    }
}

export_plugin!(concurrent Neighbour);
