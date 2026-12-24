//! `/plot backup save`: makes one now.

use soulkit::arguments;
use soulkit::command::Before;
use soulkit::message::Message;

use super::OTHER;
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, begin, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command =
    Command::new(&["backup save"], "soulplots.backup.save", |given, call| {
        let caller = call.caller();
        let spot = access::spot(caller, Input::read(given)?.plot)?;
        let right = access::manage(caller, spot, OTHER)?;
        begin::work(caller, spot, right, ("save", &[]), |view, plot, by| {
            view.save_plot(spot.area, plot, by)
        })?;
        let line = Message::new("backup.save.begun").arg(begin::name(caller, spot));
        Ok(look::done(line).into())
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("backup.save");
