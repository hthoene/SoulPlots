//! `/plot clear`: puts the untouched ground back.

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

pub const COMMAND: Command =
    Command::new(&["clear", "reset"], "soulplots.clear", |given, call| {
        let caller = call.caller();
        let spot = access::spot(caller, Input::read(given)?.plot)?;
        let right = access::manage(caller, spot, "soulplots.admin.command.clear")?;
        if access::area(&call.own().view, spot)?.is_wild() {
            return Err(Message::new("access.wild").into());
        }
        let id = begin::name(caller, spot);
        let sure = Message::new("ground.clear.sure").arg(id.clone());
        begin::sure(caller, &call.agreement(), spot, sure)?;
        begin::work(caller, spot, right, ("clear", &[]), |view, plot, by| {
            view.clear(spot.area, plot, by)
        })?;
        let trips = if call.own().settings.teleport.on_clear {
            begin::empty(caller, spot)?
        } else {
            Vec::new()
        };
        let line = look::done(Message::new("ground.clear.begun").arg(id));
        Ok(begin::answer(line, trips))
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("ground.clear");
