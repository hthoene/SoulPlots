//! `/plot trust`: lets players build at any time.

use soulplots_core::plot::Role;

use super::listing::{Input, List, put};
use crate::{Command, PLOT};

const LIST: List = List {
    role: Role::Trusted,
    node: "soulplots.trust",
    admin: "soulplots.admin.command.trust",
    done: "member.trust.done",
    already: "member.trust.already",
};

pub const COMMAND: Command =
    Command::new(&["trust", "t"], LIST.node, |given, call| put(LIST, given, call))
        .within(&PLOT)
        .takes(Input::PARAMS)
        .text("member.trust");
