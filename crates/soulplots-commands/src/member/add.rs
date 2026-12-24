//! `/plot add`: lets players build while an owner is online.

use soulplots_core::plot::Role;

use super::listing::{Input, List, put};
use crate::{Command, PLOT};

const LIST: List = List {
    role: Role::Added,
    node: "soulplots.add",
    admin: "soulplots.admin.command.add",
    done: "member.add.done",
    already: "member.add.already",
};

pub const COMMAND: Command =
    Command::new(&["add"], LIST.node, |given, call| put(LIST, given, call))
        .within(&PLOT)
        .takes(Input::PARAMS)
        .text("member.add");
