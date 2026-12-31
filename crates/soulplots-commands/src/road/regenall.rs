//! `/plot regenallroads`: makes all roads of an area anew.

use soulkit::arguments;
use soulkit::command::confirm::Question;
use soulkit::command::kind::Whole;
use soulkit::command::{Optional, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::grid::Plan;
use soulplots_core::view::AreaNo;

use super::{MOST_HEIGHT, make};
use crate::access;
use crate::kind::OneArea;
use crate::{Asker, Command, PLOT, SoulPlots, begin};

arguments! {
    struct Input for SoulPlots {
        area: AreaNo = Required(OneArea),
        height: Option<u32> = Optional(Whole(0, MOST_HEIGHT)),
    }
}

pub const COMMAND: Command = Command::new(
    &["regenallroads", "rgar"],
    "soulplots.regenallroads",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let seen = caller.own();
        let area = seen.view.area(input.area).ok_or_else(access::no_area)?;
        access::is_open(area)?;
        super::has_roads(area)?;
        if area.is_wild() {
            return Err(Message::new("access.wild").into());
        }
        let extent = area.plots.grid().extent();
        let name = Message::from(&*area.name);
        if !begin::is_never_asked(caller) {
            let sure = Message::new("roads.regenall.sure").arg(name.clone());
            let seconds = seen.settings.confirmation.confirmation_timeout_seconds;
            let about = (area.name.to_string(), input.height);
            call.agreement()
                .confirm(Question::new(sure, about).seconds(seconds))?;
        }
        Ok(Outcome::later(move |caller: Asker<'_>| {
            let (seen, by) = (caller.own().clone(), begin::who(caller));
            let begin = move |parts: Option<Vec<Plan>>| {
                let parts = parts.ok_or_else(|| Message::new("roads.regenall.no-world"))?;
                let parts: Vec<_> = parts
                    .into_iter()
                    .filter(|part| extent.is_none_or(|all| all.meets(part)))
                    .collect();
                make(&seen, by, input.area, &parts, input.height.unwrap_or(0))?;
                let line = Message::new("roads.regenall.begun").arg(name);
                Ok(line.arg(parts.len()))
            };
            let server = &caller.own().server;
            let told = server.regions(input.area, caller.sender(), Box::new(begin))?;
            Ok(told.into())
        }))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("roads.regenall");
