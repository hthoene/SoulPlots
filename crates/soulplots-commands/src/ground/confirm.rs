//! `/plot confirm`: agrees to what was asked last.

use crate::{Command, PLOT};

pub const COMMAND: Command = Command::confirm(&["confirm"], "soulplots.confirm")
    .within(&PLOT)
    .text("ground.confirm");
