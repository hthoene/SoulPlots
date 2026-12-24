//! `/plot unlink`: makes plots of the parts of a merged one again.

use soulkit::arguments;
use soulkit::command::{Before, Failure, Optional, Outcome};
use soulkit::message::Message;

use super::ROADS;
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, begin, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        creates_roads: Option<bool> = Optional(ROADS),
    }
}

pub const COMMAND: Command = Command::new(
    &["unlink", "u", "unmerge"],
    "soulplots.unlink",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let spot = access::spot(caller, input.plot)?;
        let right = access::manage(caller, spot, "soulplots.admin.command.unlink")?;
        let area = access::area(&call.own().view, spot)?;
        let (_, plot) = right.check(area, spot.id)?;
        let creates_roads = input.creates_roads.unwrap_or(true) && !area.is_wild();
        if !plot.is_merged() {
            let id = begin::name(caller, spot);
            return Err(Message::new("merge.not-merged").arg(id).into());
        }
        let agreement = call.agreement();
        let what = Message::new("merge.unlink.sure").arg(begin::name(caller, spot));
        match begin::sure(caller, &agreement, spot, what) {
            // What is lost is counted off the tick, before anybody is asked.
            Err(Failure::Confirm(_)) if creates_roads => {
                Ok(Outcome::later(move |caller| Err(ask(caller, spot)?)))
            }
            asked => {
                asked?;
                let more = [("creates-roads", creates_roads.to_string())];
                begin::work(caller, spot, right, ("unlink", &more), |view, plot, by| {
                    view.unlink(spot.area, plot, creates_roads, by)
                })?;
                let line = Message::new("merge.unlink.done").arg(begin::name(caller, spot));
                Ok(look::done(line).into())
            }
        }
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("merge.unlink");

/// The question, with what will be lost. Reads the ground, so only off the tick.
fn ask(caller: Asker<'_>, spot: Spot) -> Result<Failure, Failure> {
    let id = begin::name(caller, spot);
    let what = Message::new("merge.unlink.sure").arg(id);
    let lost = match caller.own().server.lost_blocks(spot) {
        Some(0) => None,
        Some(lost) => Some(Message::new("merge.unlink.lost").arg(look::value(lost.to_string()))),
        None => Some(Message::new("merge.unlink.lost-unknown")),
    };
    let what = match lost {
        Some(lost) => Message::join([what, Message::text(" "), lost]),
        None => what,
    };
    let question = begin::question(caller, what, &[spot], "")?;
    Ok(Failure::Confirm(Box::new(question)))
}
