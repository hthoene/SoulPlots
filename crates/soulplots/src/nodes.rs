//! Permissions of players, and whether operators have all of ours by themselves.

use soulkit::command::spec::all;
use soulkit_server::sdk::{Concurrent, Load, PermissionDefault, Player, Result, Uuid};
use soulplots_commands::COMMANDS;
use soulplots_core::decide::Pass;
use soulplots_core::settings::Settings;

use crate::plugin::SoulPlots;

/// Contains all permissions that begin like it.
const ADMIN: &str = "soulplots.admin";

/// With `op-permissions = false` operators have neither the commands nor what gets past a refusal.
/// Belongs into `load`, after the commands have named their permissions themselves.
pub fn register(load: &mut Load<SoulPlots, Concurrent>, settings: &Settings) -> Result<()> {
    if settings.op_permissions {
        return Ok(());
    }
    let commands = all(COMMANDS).map(|command| command.permission);
    let passes = Pass::all().map(Pass::node);
    // The server gives operators whatever it does not know.
    for node in commands.chain(passes).chain([ADMIN]) {
        load.permission(node, PermissionDefault::False)?;
    }
    Ok(())
}

/// Whether a player has a permission, alone or with [`ADMIN`].
pub fn may(player: u128, node: &str) -> bool {
    let player = Player::new(Uuid::from_u128(player));
    let has = |node| player.has_permission(node).unwrap_or(false);
    has(node) || (node.starts_with(ADMIN) && has(ADMIN))
}
