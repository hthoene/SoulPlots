//! `/plot cluster tp`: goes to a cluster.

use soulkit::arguments;
use soulkit::command::{Before, Optional};
use soulkit::message::Message;

use super::found::{self, OneCluster};
use crate::access::{self, Spot};
use crate::find::own;
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, arrive};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        name: Option<String> = Optional(OneCluster),
    }
}

pub const COMMAND: Command = Command::new(
    &["cluster tp", "clusters tp"],
    "soulplots.cluster.tp",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let player = call.player()?;
        let which = found::find(caller, input.plot, input.name.as_deref())?;
        let (area, cluster) = which.show(caller)?;
        if !cluster.may_claim(player) {
            access::needs(caller, "soulplots.cluster.tp.other")?;
        }
        let spot = Spot {
            area: which.area,
            id: cluster.middle(),
        };
        let mut trip = arrive::go(caller, player, arrive::cluster(area, cluster), spot, "command")?;
        trip.line = Message::new("cluster.tp.arrived").arg(which.shown());
        Ok(own::sets_out(trip))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("cluster.tp");
