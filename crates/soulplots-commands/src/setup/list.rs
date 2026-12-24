//! `/plot area list`: all areas there are.

use soulkit::arguments;
use soulkit::command::Optional;
use soulkit::command::kind::PAGE;
use soulkit::command::page::page_turned;
use soulkit::message::Message;

use crate::{Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        page: Option<usize> = Optional(PAGE),
    }
}

pub const COMMAND: Command = Command::new(
    &["area list", "world list"],
    "soulplots.area.list",
    |given, call| {
        let page = Input::read(given)?.page;
        let mut areas: Vec<_> = call.own().view.areas().map(|(_, area)| area).collect();
        if areas.is_empty() {
            return Err(Message::new("setup.list.none").into());
        }
        areas.sort_by(|one, two| one.name.cmp(&two.name));
        let title = Message::new("setup.list.title").arg(look::value(areas.len()));
        let turn = |page| format!("/plot area list {page}");
        let lines = page_turned(title, &areas, page, turn, |area| {
            let name = look::runs(
                look::value(&*area.name),
                format!("/plot area info {}", area.name),
                Message::new("setup.info.help"),
            );
            let key = if area.is_open {
                "setup.list.area"
            } else {
                "setup.list.closed"
            };
            Message::new(key)
                .arg(name)
                .arg(look::value(area.plots.len()))
        })?;
        Ok(lines.into())
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("setup.list");
