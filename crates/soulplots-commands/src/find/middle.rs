//! `/plot middle`: goes to the middle of a plot.

use soulkit::arguments;
use soulkit::command::Before;

use super::own;
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, arrive};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(
    &["middle", "center", "centre"],
    "soulplots.middle",
    |given, call| {
        let named = Input::read(given)?.plot;
        let (caller, player) = (call.caller(), call.player()?);
        let spot = access::spot(caller, named)?;
        // Whoever stands in the plot has come in already.
        if named.is_some() && access::spot(caller, None) != Ok(spot) {
            own::may_visit(caller, player, spot)?;
        }
        let to = arrive::middle(access::area(&call.own().view, spot)?, spot.id);
        Ok(own::travel(caller, player, to, spot)?)
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("find.middle");
