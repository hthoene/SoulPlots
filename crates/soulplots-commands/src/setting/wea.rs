//! `/plot wea`: short for `/plot toggle worldedit`.

use soulplots_core::profile::Personal;

use super::toggle;
use crate::{Command, PLOT};

pub const COMMAND: Command = Command::new(&["wea"], "soulplots.toggle", |_, call| {
    toggle::turn(call, Personal::WorldEdit)
})
.within(&PLOT)
.player()
.text("setting.wea");
