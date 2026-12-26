//! Permissions of players, and whether operators have all of ours by themselves.

use soulkit::command::spec::all;
use soulkit_server::sdk::abi::commands::permission_default;
use soulkit_server::sdk::slots::Permission;
use soulkit_server::sdk::{Concurrent, Load, PermissionDefault, Player, Result, Uuid, raw};
use soulkit_server::{PermissionSet, PermissionSets};
use soulplots_commands::{COMMANDS, packs};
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
    let brought = packs::ALL
        .into_iter()
        .flat_map(|(pack, nodes)| nodes.iter().copied().chain([pack]));
    for node in commands
        .chain(passes)
        .chain(throwing)
        .chain(others)
        .chain(brought)
    {
        load.permission(node, PermissionDefault::False)?;
    }
    Ok(())
}

/// The permissions that bring many others.
pub fn packs() -> PermissionSets {
    PermissionSets::new(packs::ALL.map(|(node, brings)| PermissionSet { node, brings }))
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

/// Whether somebody has denied a player a permission on purpose, also when that cannot be told.
pub fn is_denied(player: u128, node: &str) -> bool {
    let state = Player::new(Uuid::from_u128(player)).permission_state(node);
    matches!(state, Err(_) | Ok(Permission::Deny))
}
