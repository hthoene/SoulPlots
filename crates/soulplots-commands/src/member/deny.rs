//! `/plot deny`: keeps players out, and brings out who is there.

use soulplots_core::plot::Role;

use super::listing::{Input, List, put};
use crate::{Command, PLOT};

const LIST: List = List {
    role: Role::Denied,
    node: "soulplots.deny",
    admin: "soulplots.admin.command.deny",
    done: "member.deny.done",
    already: "member.deny.already",
};

pub const COMMAND: Command =
    Command::new(&["deny", "d", "ban"], LIST.node, |given, call| put(LIST, given, call))
        .within(&PLOT)
        .takes(Input::PARAMS)
        .text("member.deny");
