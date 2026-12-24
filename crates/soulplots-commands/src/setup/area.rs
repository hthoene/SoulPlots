//! `/plot area`: which commands for areas there are.

use soulkit::message::Message;

use crate::{Command, PLOT, look};

pub const COMMAND: Command = Command::new(&["area", "world"], "soulplots.area", |_, _| {
    let command = |what: &str, is_whole: bool, about: &'static str| {
        let typed = format!("/plot area {what}");
        let shown = look::value(typed.clone());
        let explained = Message::new(about);
        if is_whole {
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
        command("regen", true, "setup.regen.help"),
    ];
    Ok(Message::new("setup.area.commands")
        .arg(look::list(commands))
        .into())
})
.within(&PLOT)
.text("setup.area");
