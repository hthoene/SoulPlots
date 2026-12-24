//! `/plot cluster sethome`: says where one arrives at the cluster one stands in.

use soulkit::arguments;
use soulkit::command::Optional;
use soulkit::message::Message;
use soulplots_core::plot::Home;
use soulplots_core::view::{Area, Cluster};

use super::found::{self, Rank, Right};
use crate::setting::NO_HOME;
use crate::{Command, PLOT, SoulPlots, Stand, access, look};

arguments! {
    struct Input for SoulPlots {
        none: Option<()> = Optional(NO_HOME),
    }
}

pub const COMMAND: Command = Command::new(
    &["cluster sethome", "clusters sethome"],
    "soulplots.cluster.sethome",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let player = call.player()?;
        let which = found::find(caller, None, None)?;
        let right = Right::of(caller, Rank::Helper, "soulplots.cluster.sethome.other");
        let outside = || Message::new("cluster.sethome.outside");
        let stand = call.own().server.stand(player);
        let done = if input.none.is_some() {
            "cluster.sethome.removed"
        } else {
            "cluster.sethome.done"
        };
        call.own().change(|view| {
            let area = view.area_mut(which.area).ok_or_else(access::no_area)?;
            let (_, cluster) = which.within(area)?;
            right.check(cluster)?;
            let mut new = cluster.clone();
            new.home = match input.none {
                Some(()) => None,
                None => Some(stand.and_then(|stand| home(area, &new, stand)).ok_or_else(outside)?),
            };
            area.set_cluster(&new);
            Ok(())
        })?;
        let line = Message::new(done).arg(which.shown());
        Ok(look::done(line).into())
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("cluster.sethome");

/// Where a player stands, counted as in the cluster; `None` outside of it.
fn home(area: &Area, cluster: &Cluster, stand: Stand) -> Option<Home> {
    let grid = area.plots.grid();
    let [first_x, first_z] = cluster.plan(grid).min;
    let [x, y, z] = stand.at;
    let home = Home {
        at: [x - f64::from(first_x), y, z - f64::from(first_z)],
        yaw: stand.yaw,
        pitch: stand.pitch,
    };
    cluster.has_inside(&home, grid).then_some(home)
}
