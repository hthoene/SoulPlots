//! A plugin that gives permissions, for `scripts/server.py test`: every player gets those of SoulPlots
//! an admin would give to everybody. So the packages that are tried are those of a release.

use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, ConcurrentPlugin, export_plugin, raw};

/// What an admin would give to everybody, behind `soulplots.`.
const EVERYBODY: [&str; 65] = [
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
    "music",
    "components",
];

/// The plugin.
struct Rights;

impl ConcurrentPlugin for Rights {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        load.on::<event::PlayerJoin>().handle(|_, _, event| {
            let player = event.player();
            let grant = |node: &&str| {
                raw::commands::grant(player, &format!("soulplots.{node}"), true, 0).map(drop)
            };
            EVERYBODY.iter().try_for_each(grant)
        })?;
        Ok(Self)
    }
}

export_plugin!(concurrent Rights);
