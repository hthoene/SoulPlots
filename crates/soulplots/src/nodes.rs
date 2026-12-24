//! Whether operators have all of our permissions by themselves.

use soulkit::command::spec::all;
use soulkit_server::sdk::{Concurrent, Load, PermissionDefault, Result};
use soulplots_commands::COMMANDS;
use soulplots_core::settings::Settings;

use crate::plugin::SoulPlots;

/// With `op-permissions = false` the commands are not for operators any more. Belongs into `load`,
/// after the commands have named their permissions themselves.
pub fn register(load: &mut Load<SoulPlots, Concurrent>, settings: &Settings) -> Result<()> {
    if settings.op_permissions {
        return Ok(());
    }
    for command in all(COMMANDS) {
        load.permission(command.permission, PermissionDefault::False)?;
    }
    Ok(())
}
