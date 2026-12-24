//! `/plot done`: says that a plot is finished.

use soulkit::arguments;
use soulkit::command::Before;
use soulkit::message::Message;
use soulplots_core::flag::{self, Value};

use super::change;
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, ask};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command =
    Command::new(&["done", "submit"], "soulplots.done", |given, call| {
        let caller = call.caller();
        let spot = access::spot(caller, Input::read(given)?.plot)?;
        let now = Value::Moment(call.own().server.now_ms());
        let admin = "soulplots.admin.command.done";
        access::manage(caller, spot, admin)?;
        let (_, plot) = access::owned(access::area(&call.own().view, spot)?, spot.id)?;
        if plot.flags.has(flag::DONE) {
            return Err(Message::new("setting.done.already").into());
        }
        ask::others(caller, "done", spot, &[])?;
        change(caller, spot, admin, "setting.done.done", |plot| {
            _ = plot.flags.set(flag::DONE, now);
            Ok(())
        })
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("setting.done");
