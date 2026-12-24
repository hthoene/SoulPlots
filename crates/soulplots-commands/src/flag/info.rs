//! `/plot flag info`: what a flag does, and what it is on this plot.

use soulkit::arguments;
use soulkit::command::{Before, Required};
use soulkit::message::Message;
use soulplots_core::flag::Concerns;
use soulplots_core::plot::AnyFlag;

use super::kind::OneFlag;
use super::{Values, about, kind};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        flag: AnyFlag = Required(OneFlag),
    }
}

pub const COMMAND: Command = Command::new(
    &["flag info", "setflag info", "f info"],
    "soulplots.flag.info",
    |given, call| {
        let input = Input::read(given)?;
        let flag = &input.flag;
        // What those of other plugins do, only their text says.
        let concerns = match flag {
            AnyFlag::Own(flag) => Some(match flag.concerns() {
                Concerns::Guests => "flag.info.guests",
                Concerns::All => "flag.info.all",
            }),
            AnyFlag::Foreign(_) => None,
        };
        let set = look::writes(
            look::value(format!("/plot flag set {}", flag.name())),
            format!("/plot flag set {} ", flag.name()),
            Message::new("flag.set.help"),
        );
        let mut lines = vec![
            Message::new("flag.info.title").arg(look::value(flag.name())).heading(),
            about::text(flag),
            Message::new("flag.info.values").arg(kind::explain(flag.kind())),
        ];
        let concerns = concerns.map(|key| Message::new("flag.info.concerns").arg(Message::new(key)));
        lines.extend(concerns);
        // Somebody on a road wants to read about the flag as well.
        if let Ok(spot) = access::spot(call.caller(), input.plot) {
            lines.push(Message::new("flag.info.here").arg(here(call.caller(), spot, flag)?));
        }
        lines.push(Message::new("flag.info.set").arg(set));
        Ok(lines.into())
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("flag.info");

/// The value that holds on a plot, and whose it is.
fn here(caller: Asker<'_>, spot: Spot, flag: &AnyFlag) -> Result<Message, Message> {
    let area = access::area(&caller.own().view, spot)?;
    let plot = access::owned(area, spot.id).ok();
    let values = Values::of(caller);
    let reading = values.reading();
    let own = plot.and_then(|(_, plot)| flag.of_plot(plot, &reading));
    let of_area = || flag.of_area(&area.rules.flags, &reading);
    let found = own
        .map(|value| (value, "flag.info.of-plot"))
        .or_else(|| of_area().map(|value| (value, "flag.info.of-area")))
        .or_else(|| Some((flag.by_default(&reading)?, "flag.info.default")));
    Ok(match found {
        Some((value, from)) => Message::new(from).arg(look::value(value.to_string())),
        None => Message::new("flag.info.unset"),
    })
}
