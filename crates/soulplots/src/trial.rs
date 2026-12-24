//! Permissions for `scripts/server.py test`, in packages built with `SOULPLOTS_TRIAL` set
//! and in no others: the server of the tests has no plugin that gives them.

use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, raw};

use crate::plugin::SoulPlots;

/// Whether this package gives them.
pub const IS_ON: bool = option_env!("SOULPLOTS_TRIAL").is_some();

/// What an admin would give to everybody, behind `soulplots.`.
const EVERYBODY: [&str; 63] = [
    "use",
    "claim",
    "auto",
    "plot.4",
    "info",
    "home",
    "visit",
    "visit.owned",
    "visit.shared",
    "visit.other",
    "visit.unowned",
    "middle",
    "list",
    "list.mine",
    "list.all",
    "trust",
    "trust.2",
    "add",
    "add.2",
    "deny",
    "deny.2",
    "remove",
    "kick",
    "leave",
    "flag",
    "flag.add",
    "flag.remove",
    "set.flag",
    "set.flag.use",
    "set.flag.use.stone",
    "set.flag.use.#buttons",
    "merge",
    "merge.*",
    "delete",
    "buy",
    "alias.set",
    "alias.remove",
    "set.desc",
    "set.home",
    "done",
    "continue",
    "toggle",
    "toggle.chat",
    "toggle.titles",
    "rate",
    "comment",
    "inbox",
    "inbox.read.owner",
    "inbox.read.public",
    "inbox.write.owner",
    "inbox.write.public",
    "inbox.modify.owner",
    "near",
    "caps",
    "grant",
    "grant.check",
    "clear",
    "confirm",
    "set",
    "set.floor",
    "move",
    "swap",
    "backup.save",
];

/// Gives every player these permissions.
pub fn let_players_play(load: &mut Load<SoulPlots, Concurrent>) -> Result<()> {
    load.on::<event::PlayerJoin>().handle(|_, _, event| {
        let player = event.player();
        let grant = |node: &&str| {
            raw::commands::grant(player, &format!("soulplots.{node}"), true, 0).map(drop)
        };
        EVERYBODY.iter().try_for_each(grant)
    })?;
    Ok(())
}
