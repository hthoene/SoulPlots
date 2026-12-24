//! `/plot cluster resize`: gives the cluster one stands in other ends.

use soulkit::arguments;
use soulkit::command::{Before, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::view::{Area, Cluster};

use super::create::{between, others_inside};
use super::found::{self, Rank, Right, refused};
use super::{owners, too_many};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, look};

const OTHER: &str = "soulplots.cluster.resize.other";

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        from: Spot = Required(OnePlot),
        to: Spot = Required(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(
    &["cluster resize", "clusters resize"],
    "soulplots.cluster.resize",
    |given, call| {
        let input = Input::read(given)?;
        let which = found::find(call.caller(), input.plot, None)?;
        let (area, limits) = between(input.from, input.to)?;
        if area != which.area {
            return Err(Message::new("cluster.two-areas").into());
        }
        // Looks at each plot of the area.
        Ok(Outcome::later(move |caller: Asker<'_>| {
            let right = Right::of(caller, Rank::Helper, OTHER);
            let (_, cluster) = which.show(caller)?;
            right.check(cluster)?;
            let old = cluster.limits;
            let has = |all: soulplots_core::grid::Limits, some: soulplots_core::grid::Limits| {
                all.has(some.min) && all.has(some.max)
            };
            if !has(old, limits) {
                access::needs(caller, "soulplots.cluster.resize.expand")?;
            }
            if !has(limits, old) {
                access::needs(caller, "soulplots.cluster.resize.shrink")?;
            }
            let takes_others = access::may(caller, OTHER);
            let edit = |area: &Area, cluster: &mut Cluster| {
                if cluster.limits != old {
                    return Err(Message::new("access.changed"));
                }
                let had_home = cluster.home.is_some();
                area.has_place(limits, Some(&cluster.name))
                    .map_err(|why| refused(&why))?;
                let known = owners(area, &old);
                for owner in owners(area, &limits) {
                    if known.binary_search(&owner).is_ok() {
                        continue;
                    }
                    let is_new = cluster.invite(owner).map_err(|_| too_many())?;
                    if is_new && !takes_others {
                        return Err(others_inside(OTHER));
                    }
                }
                cluster.resize(limits, area.plots.grid());
                Ok(had_home && cluster.home.is_none())
            };
            let lost_home = which.change(caller, right, ("cluster-resize", &[]), edit)?;
            let line = Message::new("cluster.resize.done")
                .arg(which.shown())
                .arg(look::value(limits.min.to_string()))
                .arg(look::value(limits.max.to_string()));
            let mut lines = vec![look::done(line)];
            if lost_home {
                lines.push(look::error(Message::new("cluster.resize.home")));
            }
            Ok(lines.into())
        }))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("cluster.resize");
