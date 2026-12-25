//! `/plot flag`: which commands for flags there are.

use soulkit::message::Message;

use crate::{Command, PLOT, look};

pub const COMMAND: Command =
    Command::new(&["flag", "setflag", "f"], "soulplots.flag", |_, _| {
        let command = |what: &str, about: &'static str| {
            let typed = format!("/plot flag {what}");
            let shown = Message::from(typed.clone());
            let explained = Message::new(about);
            if what == "list" {
                look::runs(shown, typed, explained)
            } else {
                look::writes(shown, format!("{typed} "), explained)
            }
        };
        let commands = [
            command("list", "flag.list.help"),
            command("info", "flag.info.help"),
            command("set", "flag.set.help"),
            command("add", "flag.add.help"),
            command("remove", "flag.remove.help"),
        ];
        Ok(Message::new("flag.overview.commands")
            .arg(Message::listed(commands))
            .into())
    })
    .within(&PLOT)
    .text("flag.overview");
