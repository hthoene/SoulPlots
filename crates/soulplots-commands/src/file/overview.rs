//! `/plot schematic`: the same as `/plot schematic list`.

use super::list::{self, Input};
use crate::{Command, PLOT};

pub const COMMAND: Command = Command::new(
    &["schematic", "sch", "schem"],
    "soulplots.schematic",
    |given, _| Ok(list::listing(Input::read(given)?.page)),
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("file.list");
