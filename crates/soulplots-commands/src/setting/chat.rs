//! `/plot chat`: short for `/plot toggle chat`.

use soulplots_core::profile::Personal;

use super::toggle;
use crate::{Command, PLOT};

pub const COMMAND: Command = Command::new(&["chat"], "soulplots.toggle", |_, call| {
    toggle::turn(call, Personal::Chat)
})
.within(&PLOT)
.player()
.text("setting.chat");
