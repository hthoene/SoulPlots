//! Permissions of players, and whether operators have all of ours by themselves.

use soulkit::command::spec::all;
use soulkit_server::sdk::abi::commands::permission_default;
use soulkit_server::sdk::{Concurrent, Load, PermissionDefault, Player, Result, Uuid, raw};
use soulplots_commands::COMMANDS;
use soulplots_core::decide::Pass;
use soulplots_core::settings::Settings;
use soulplots_core::visit;

use crate::plugin::SoulPlots;

/// Contains all permissions that begin like it.
pub const ADMIN: &str = "soulplots.admin";
/// Lets players lift for themselves what holds only for tools such as SoulEdit.
pub const ANY_EDIT: &str = "soulplots.worldedit.bypass";

/// With `op-permissions = false` operators have neither the commands nor what gets past a refusal.
/// Belongs into `load`, after the commands have named their permissions themselves.
pub fn register(load: &mut Load<SoulPlots, Concurrent>, settings: &Settings) -> Result<()> {
    if settings.op_permissions {
        return Ok(());
    }
    let commands = all(COMMANDS).map(|command| command.permission);
    let passes = Pass::all().map(Pass::node);
    let throwing = Pass::all().filter_map(Pass::for_players);
    // The server gives operators whatever it does not know.
    let others = visit::NODES.into_iter().chain([ADMIN, ANY_EDIT]);
    for node in commands.chain(passes).chain(throwing).chain(others) {
        load.permission(node, PermissionDefault::False)?;
    }
    Ok(())
}

/// Lets the server know a permission right before it is asked for, or operators would have it.
pub fn know(node: &str) {
    // Fails only in a sandbox that has named thousands of them already.
    let _ = raw::commands::register_permission(node, permission_default::FALSE);
}

/// Whether a player has a permission, alone or with [`ADMIN`].
pub fn may(player: u128, node: &str) -> bool {
    let player = Player::new(Uuid::from_u128(player));
    let has = |node| player.has_permission(node).unwrap_or(false);
    has(node) || (node.starts_with(ADMIN) && has(ADMIN))
}
