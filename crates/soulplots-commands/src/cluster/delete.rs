//! `/plot cluster delete`: takes a cluster away. The plots in it stay whose they are.

use soulkit::arguments;
use soulkit::command::{Before, Optional};
use soulkit::message::Message;

use super::found::{self, OneCluster, Rank, Right};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, ask, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        name: Option<String> = Optional(OneCluster),
    }
}

pub const COMMAND: Command = Command::new(
    &["cluster delete", "clusters delete"],
    "soulplots.cluster.delete",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let which = found::find(caller, input.plot, input.name.as_deref())?;
        let right = Right::of(caller, Rank::Owner, "soulplots.cluster.delete.other");
        let (area, cluster) = which.show(caller)?;
        right.check(cluster)?;
        ask::about_cluster(caller, "cluster-delete", area, cluster, &[])?;
        call.own().change(|view| {
            let area = view.area_mut(which.area).ok_or_else(access::no_area)?;
            right.check(which.within(area)?.1)?;
            area.remove_cluster(&which.name);
            Ok(())
        })?;
        let line = Message::new("cluster.delete.done").arg(which.shown());
        Ok(look::done(line).into())
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("cluster.delete");
