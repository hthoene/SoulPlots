//! `/plot area`: which commands for areas there are.

use soulkit::message::Message;

use crate::{Command, PLOT, look};

pub const COMMAND: Command = Command::new(&["area", "world"], "soulplots.area", |_, _| {
    let command = |what: &str, only_shows: bool, about: &'static str| {
        let typed = format!("/plot area {what}");
        let (shown, explained) = (Message::text(&*typed), Message::new(about));
        if only_shows {
            look::runs(shown, typed, explained)
        } else {
            look::writes(shown, format!("{typed} "), explained)
        }
    };
    let commands = [
        command("list", true, "setup.list.help"),
        command("info", true, "setup.info.help"),
        command("create", false, "setup.create.help"),
        command("single", false, "setup.single.help"),
        command("tp", false, "setup.tp.help"),
        command("regen", false, "setup.regen.help"),
    ];
    Ok(Message::new("setup.area.commands")
        .arg(Message::listed(commands))
        .into())
})
.within(&PLOT)
.text("setup.area");
