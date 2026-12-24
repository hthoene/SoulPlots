//! `/plot cluster kick`: takes players off the lists of the cluster one stands in. Their plots stay
//! theirs.

use soulkit::arguments;
use soulkit::command::players::PlayerNames;
use soulkit::command::{Before, Required};
use soulkit::message::Message;

use super::found::{self, Rank, Right};
use super::people::{self, PLAYERS, Sorted};
use crate::access::Spot;
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        players: PlayerNames = Required(PLAYERS),
    }
}

pub const COMMAND: Command = Command::new(
    &["cluster kick", "clusters kick"],
    "soulplots.cluster.kick",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let which = found::find(caller, input.plot, None)?;
        let right = Right::of(caller, Rank::Helper, "soulplots.cluster.kick.other");
        right.check(which.show(caller)?.1)?;
        input.players.look_up(caller, move |players, caller| {
            let more = [("players", people::ids(&players.known))];
            let sorted = which.change(caller, right, ("cluster-kick", &more), |_, cluster| {
                let mut sorted = Sorted::default();
                for player in &players.known {
                    let is_helper = cluster.helpers.contains(&player.id);
                    // Helpers do not take each other away.
                    let may = !is_helper || right.is_owners(cluster);
                    let is_in = cluster.owner != player.id && cluster.may_claim(player.id);
                    if is_in && may {
                        cluster.helpers.retain(|own| *own != player.id);
                        cluster.invited.retain(|own| *own != player.id);
                    }
                    sorted.put(player, is_in && may);
                }
                Ok(sorted)
            })?;
            let (area, cluster) = which.show(caller)?;
            let keeps = |player: u128| {
                let mut plots = area.plots.of(player);
                plots.any(|(_, plot)| plot.lots().iter().any(|lot| cluster.limits.has(lot.id())))
            };
            let mut lines = Vec::new();
            if !sorted.done.is_empty() {
                let line = Message::new("cluster.kick.done").arg(people::names(&sorted.done));
                lines.push(look::done(line.arg(which.shown())));
            }
            let keep = sorted.done.iter().copied();
            let keep: Vec<_> = keep.filter(|player| keeps(player.id)).collect();
            if !keep.is_empty() {
                lines.push(Message::new("cluster.kick.plots").arg(people::names(&keep)));
            }
            if !sorted.left.is_empty() {
                let line = Message::new("cluster.kick.not");
                lines.push(look::error(line.arg(people::names(&sorted.left))));
            }
            let told = "cluster.kick.told";
            Ok(people::tell(caller, lines, &sorted.done, told, &which))
        })
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("cluster.kick");
