//! `/plot backup list`: the backups of a plot.

use soulkit::arguments;
use soulkit::command::Before;

use super::listing;
use crate::access::Spot;
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command =
    Command::new(&["backup list"], "soulplots.backup.list", |given, call| {
        listing(call.caller(), Input::read(given)?.plot)
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("backup.list");
