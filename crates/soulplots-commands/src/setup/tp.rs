//! `/plot area tp`: takes somebody to an area.

use soulkit::arguments;
use soulkit::command::Required;
use soulkit::message::Message;
use soulplots_core::view::AreaNo;

use super::make;
use crate::arrive::Trip;
use crate::kind::OneArea;
use crate::{Command, Effect, PLOT, SoulPlots, access, look};

arguments! {
    struct Input for SoulPlots {
        area: AreaNo = Required(OneArea),
    }
}

pub const COMMAND: Command = Command::new(
    &["area tp", "world tp"],
    "soulplots.area.tp",
    |given, call| {
        let number = Input::read(given)?.area;
        let player = call.player()?;
        let view = &call.own().view;
        let area = view.area(number).ok_or_else(access::no_area)?;
        let to = make::way(view, number).ok_or_else(access::no_area)?;
        let line = Message::new("setup.tp.arrived").arg(look::value(&*area.name));
        let trip = Trip {
            player,
            to,
            line,
            delay: 0,
        };
        Ok(soulkit::command::Outcome::Own(Effect::Travel {
            lines: Vec::new(),
            trips: vec![trip],
        }))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("setup.tp");
