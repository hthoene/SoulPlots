//! `/plot delete`: gives up a plot and everything on it.

use soulkit::arguments;
use soulkit::command::Before;
use soulkit::message::Message;

use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, begin, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(
    &["delete", "dispose", "del"],
    "soulplots.delete",
    |given, call| {
        let caller = call.caller();
        let spot = access::spot(caller, Input::read(given)?.plot)?;
        let right = access::manage(caller, spot, "soulplots.admin.command.delete")?;
        let id = begin::name(caller, spot);
        let sure = Message::new("claim.delete.sure").arg(id.clone());
        begin::sure(caller, &call.agreement(), spot, sure)?;
        let trips = if call.own().settings.teleport.on_delete {
            begin::empty(caller, spot)?
        } else {
            Vec::new()
        };
        begin::work(caller, spot, right, |view, plot, by| {
            view.delete(spot.area, plot, by)
        })?;
        let line = look::done(Message::new("claim.delete.begun").arg(id));
        Ok(begin::answer(line, trips))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("claim.delete");
