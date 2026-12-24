//! `/plot cluster invite`: lets players claim plots in the cluster one stands in.

use soulkit::arguments;
use soulkit::command::players::PlayerNames;
use soulkit::command::{Before, Required};
use soulkit::message::Message;

use super::found::{self, Rank, Right};
use super::people::{self, PLAYERS, Sorted};
use super::too_many;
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
    &["cluster invite", "clusters invite"],
    "soulplots.cluster.invite",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let which = found::find(caller, input.plot, None)?;
        let right = Right::of(caller, Rank::Helper, "soulplots.cluster.invite.other");
        right.check(which.show(caller)?.1)?;
        input.players.look_up(caller, move |players, caller| {
            let more = [("players", people::ids(&players.known))];
            let sorted = which.change(caller, right, ("cluster-invite", &more), |_, cluster| {
                let mut sorted = Sorted::default();
                for player in &players.known {
                    let is_new = cluster.invite(player.id).map_err(|_| too_many())?;
                    sorted.put(player, is_new);
                }
                Ok(sorted)
            })?;
            let mut lines = Vec::new();
            if !sorted.done.is_empty() {
                let line = Message::new("cluster.invite.done").arg(people::names(&sorted.done));
                lines.push(look::done(line.arg(which.shown())));
            }
            if !sorted.left.is_empty() {
                let line = Message::new("cluster.invite.already");
                lines.push(look::error(line.arg(people::names(&sorted.left))));
            }
            let told = "cluster.invite.told";
            Ok(people::tell(caller, lines, &sorted.done, told, &which))
        })
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("cluster.invite");
