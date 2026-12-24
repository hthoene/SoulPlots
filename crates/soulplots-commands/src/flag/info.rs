//! `/plot flag info`: what a flag does, and what it is on this plot.

use soulkit::arguments;
use soulkit::command::{Before, Required};
use soulkit::message::Message;
use soulplots_core::flag::{Concerns, Flag, Kind, Value};

use super::kind::OneFlag;
use super::{about, kind};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        flag: Flag = Required(OneFlag),
    }
}

pub const COMMAND: Command = Command::new(
    &["flag info", "setflag info", "f info"],
    "soulplots.flag.info",
    |given, call| {
        let input = Input::read(given)?;
        let flag = input.flag;
        let concerns = match flag.concerns() {
            Concerns::Guests => "flag.info.guests",
            Concerns::All => "flag.info.all",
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
            Message::new("flag.info.concerns").arg(Message::new(concerns)),
        ];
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
fn here(caller: Asker<'_>, spot: Spot, flag: Flag) -> Result<Message, Message> {
    let area = access::area(&caller.own().view, spot)?;
    let plot = access::owned(area, spot.id).ok();
    let own = plot.and_then(|(_, plot)| plot.flags.get(flag));
    let (value, from): (Option<Value>, _) = match own {
        Some(value) => (Some(value), "flag.info.of-plot"),
        None => (area.rules.flags.flags().get(flag), "flag.info.of-area"),
    };
    let (value, from) = match (value, flag.kind()) {
        (Some(value), _) => (Message::text(value.to_string()), from),
        (None, Kind::Switch) => {
            let is_on = Message::text(flag.is_on_by_default().to_string());
            (is_on, "flag.info.default")
        }
        (None, _) => return Ok(Message::new("flag.info.unset")),
    };
    Ok(Message::new(from).arg(look::value(value)))
}
