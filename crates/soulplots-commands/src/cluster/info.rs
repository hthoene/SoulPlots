//! `/plot cluster info`: whose a cluster is, where it lies and who may claim in it.

use soulkit::arguments;
use soulkit::command::{Before, Optional, Outcome};
use soulkit::message::Message;

use super::found::{self, OneCluster};
use crate::access::Spot;
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        name: Option<String> = Optional(OneCluster),
    }
}

pub const COMMAND: Command = Command::new(
    &["cluster info", "clusters info"],
    "soulplots.cluster.info",
    |given, call| {
        let input = Input::read(given)?;
        let which = found::find(call.caller(), input.plot, input.name.as_deref())?;
        // Looks at each plot of the area, and names may have to be looked up.
        Ok(Outcome::later(move |caller: Asker<'_>| {
            let (area, cluster) = which.show(caller)?;
            let limits = cluster.limits;
            let lots = area.plots.iter().flat_map(|(_, plot)| plot.lots());
            let owned = lots.filter(|lot| limits.has(lot.id())).count();
            let people = |key: &'static str, players: &[u128]| {
                let names = players.iter().map(|&player| look::player(caller, player));
                (!players.is_empty()).then(|| Message::new(key).arg(Message::listed(names)))
            };
            let title = Message::new("cluster.info.title").arg(which.shown());
            let mut lines = vec![
                title.heading(),
                Message::new("cluster.info.area").arg(look::value(&*area.name)),
                Message::new("cluster.info.owner")
                    .arg(look::value(look::player(caller, cluster.owner))),
                Message::new("cluster.info.plots")
                    .arg(look::value(limits.min.to_string()))
                    .arg(look::value(limits.max.to_string()))
                    .arg(look::value(owned))
                    .arg(look::value(limits.count().to_string())),
            ];
            lines.extend(people("cluster.info.helpers", &cluster.helpers));
            lines.extend(people("cluster.info.invited", &cluster.invited));
            Ok(lines.into())
        }))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("cluster.info");
