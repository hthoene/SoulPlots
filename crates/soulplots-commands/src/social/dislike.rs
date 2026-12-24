//! `/plot dislike`: says that somebody else's plot is not good.

use soulkit::arguments;
use soulkit::command::{Before, Optional};

use super::vote::{self, VOTE, Vote};
use crate::access::Spot;
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        what: Option<Vote> = Optional(VOTE),
    }
}

pub const COMMAND: Command = Command::new(&["dislike"], "soulplots.dislike", |given, call| {
    let input = Input::read(given)?;
    vote::run(call, input.plot, input.what, "social.dislike.done", 1)
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("social.dislike");
