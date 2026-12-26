//! Another plugin on the server, for `scripts/server.py test`. It uses what `docs/for-developers.md`
//! offers and nothing else. It writes every event of SoulPlots to the console, as
//! `heard <name>: <lines joined by |>`, and has a command whose answers begin with `neighbour: `:
//!
//! - `/neighbour may <player|nobody> <place|break|interact|damage|enter> <x> <y> <z>` answers `true`;
//!   `interact@chest` names a block, `damage:cow` a kind of being
//! - `/neighbour read <player|nobody> <text>` answers the text with its placeholders replaced
//! - `/neighbour refuse <text>` refuses from now on whatever SoulPlots asks with this in it;
//!   without a text, nothing
//! - `/neighbour <grant|deny> <player> <permission>`; the last one counts, until the player leaves
//! - `/neighbour select <text>` answers this from now on when somebody asks for a selection of
//!   SoulEdit, if that is not there
//! - `/neighbour create <world>` and `unload <world>`: a flat world beside the others
//! - `/neighbour compass <player>` answers where their compass points
//! - `/neighbour forge <event> <key=value|key=value…>` fires an event of another plugin
//!
//! It adds flags as a plugin does that has no library for it: one of its own, one it shares with
//! `examples/market`, and wrong ones.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulkit_server::sdk::abi::worlds::environment;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::services::{self, Action, ServicePriority, Subject};
use soulkit_server::sdk::{
    BlockPos, BlockState, Concurrent, ConcurrentPlugin, Ctx, Key, World, data, export_plugin, info,
    raw,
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
    /// What everybody has selected; empty for nothing.
    selected: Arc<Mutex<String>>,
}

impl Neighbour {
    fn answer(&self, ctx: &Ctx<'_>, line: &str) -> Result<String> {
        let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
        let (first, second) = rest.split_once(' ').unwrap_or((rest, ""));
        match what {
            "may" => may(first, second),
            "read" => services::resolve_placeholders(player(first)?, second),
            "refuse" => {
                rest.clone_into(&mut open(&self.refused));
                Ok(format!("refuses {rest}"))
            }
            "grant" | "deny" => {
                raw::commands::grant(Player::find(first)?.uuid(), second, what == "grant", 0)?;
                Ok(second.to_owned())
            }
            "select" => {
                rest.clone_into(&mut open(&self.selected));
                Ok(format!("selects {rest}"))
            }
            "create" => {
                World::create(rest, environment::NORMAL, "flat", Some(1))?;
                Ok(format!("created {rest}"))
            }
            "unload" => {
                World(raw::worlds::find(rest)?).unload(true)?;
                Ok(format!("unloaded {rest}"))
            }
            "compass" => {
                let to = Player::find(first)?.compass_target()?;
                Ok(format!("points to {} {}", to.pos.x, to.pos.z))
            }
            "forge" => {
                let kind = raw::events::kind_of(first)?;
                ctx.fire(kind, second.replace('|', "\n").as_bytes())?;
                Ok(format!("forged {first}"))
            }
            _ => Ok(format!("unknown: {what}")),
        }
    }
}

fn open(text: &Mutex<String>) -> MutexGuard<'_, String> {
    text.lock().unwrap_or_else(PoisonError::into_inner)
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
    let mut subject = Subject::new();
    let what = if let Some((what, state)) = what.split_once('@') {
        subject = subject.state(BlockState::parse(state)?);
        what
    } else if let Some((what, kind)) = what.split_once(':') {
        subject = subject.entity_type(Key::of(kind)?);
        what
    } else {
        what
    };
    let action = match what {
        "place" => Action::Place,
        "break" => Action::Break,
        "interact" => Action::Interact,
        // Nobody on the server has this id.
        "damage" => Action::Damage(Uuid::from_u128(1)),
        "enter" => Action::Enter,
        _ => return Ok(format!("no action: {what}")),
    };
    let mut at = at.iter().map(|word| word.parse().unwrap_or_default());
    let mut next = || at.next().unwrap_or_default();
    let (x, y, z) = (next(), next(), next());
    let world = World(raw::worlds::find("minecraft:overworld")?);
    let may = services::may_subject(player(who)?, action, subject, world, BlockPos { x, y, z })?;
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
                // Whoever else fires it is not to be believed.
                if event.source() == "soulplots" {
                    heard(name, event.data());
                }
                Ok(())
            })?;
        }
        load.on_custom(ASK)?.handle(|this, _, event| {
            let text = heard(ASK, event.data());
            let refused = open(&this.refused);
            if !refused.is_empty() && text.contains(&**refused) {
                event.cancel();
            }
            Ok(())
        })?;
        let line =
            Command::argument("line", ArgType::GreedyString).executes(|this: &Self, ctx, given| {
                let text = this.answer(ctx, given.string("line").unwrap_or_default())?;
                given.reply(&Text::plain(format!("neighbour: {text}")))?;
                Ok(1)
            });
        load.command(Command::literal("neighbour").requires_level(2).then(line))?;
        let flag = |name, kind| data!({ "name": name, "kind": kind });
        let flags = data!([
            data!({ "name": "neighbour-note", "kind": "text", "default": "none", "help": "A note." }),
            data!({ "name": "market-tax", "kind": "whole", "default": "5" }),
            flag("neighbour-note", "whole"),
            flag("pvp", "switch"),
            flag("Note", "text"),
        ]);
        load.offer("neighbour:soulplots", (1, 0))
            .open("describe", move |_, _, _| {
                Ok(data!({ "flags": flags.clone() }))
            })
            .register()?;
        let selected = Arc::new(Mutex::new(String::new()));
        let answers = Arc::clone(&selected);
        services::register_placeholders("souledit", ServicePriority::Low, move |_, what| {
            let text = open(&answers).clone();
            (what == "selection" && !text.is_empty()).then_some(text)
        })?;
        Ok(Self {
            refused: Mutex::default(),
            selected,
        })
    }
}

export_plugin!(concurrent Neighbour);
