//! `/plot schematic list`: the names of all schematics.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::page::page_turned;
use soulkit::command::{Optional, Outcome};
use soulkit::message::Message;

use crate::{Asker, Command, PLOT, SoulPlots, look};

arguments! {
    pub struct Input for SoulPlots {
        page: Option<usize> = Optional(PAGE),
    }
}

pub const COMMAND: Command = Command::new(
    &["schematic list", "sch list", "schem list"],
    "soulplots.schematic.list",
    |given, _| Ok(listing(Input::read(given)?.page)),
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("file.list");

/// The names, each to click on.
pub fn listing(page: Option<usize>) -> Outcome<SoulPlots> {
    Outcome::later(move |caller: Asker<'_>| {
        let all = caller.own().server.schematics().all()?;
        if all.is_empty() {
            return Ok(Message::new("file.list.none").into());
        }
        let title = Message::new("file.list.title").arg(look::value(all.len()));
        let turn = |page| format!("/plot schematic list {page}");
        let lines = page_turned(title, &all, page, turn, |name| {
            let command = format!("/plot schematic paste \"{}\"", name.text());
            look::writes(
                look::value(name.text()),
                command,
                Message::new("file.paste.help"),
            )
        })?;
        Ok(lines.into())
    })
}
