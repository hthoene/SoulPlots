//! `/plot cluster helpers`: who manages the cluster one stands in besides its owner.

use soulkit::arguments;
use soulkit::command::kind::Choice;
use soulkit::command::players::PlayerNames;
use soulkit::command::{Before, Required};
use soulkit::message::Message;

use super::found::{self, Rank, Right};
use super::people::{self, PLAYERS, Sorted};
use super::too_many;
use crate::access::Spot;
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, look};

/// Whether they become helpers.
const WAY: Choice<bool> = Choice(&[(&["add"], true), (&["remove"], false)]);

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        way: bool = Required(WAY),
        players: PlayerNames = Required(PLAYERS),
    }
}

/// What other plugins are asked, and what is said of whom.
struct Way {
    what: &'static str,
    done: &'static str,
    not: &'static str,
    told: &'static str,
}

const ADD: Way = Way {
    what: "cluster-helpers-add",
    done: "cluster.helpers.added",
    not: "cluster.helpers.already",
    told: "cluster.helpers.told",
};
const REMOVE: Way = Way {
    what: "cluster-helpers-remove",
    done: "cluster.helpers.removed",
    not: "cluster.helpers.not",
    told: "cluster.helpers.told-removed",
};

pub const COMMAND: Command = Command::new(
    &["cluster helpers", "clusters helpers"],
    "soulplots.cluster.helpers",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let (is_added, way) = (input.way, if input.way { ADD } else { REMOVE });
        let which = found::find(caller, input.plot, None)?;
        let right = Right::of(caller, Rank::Owner, "soulplots.cluster.helpers.other");
        right.check(which.show(caller)?.1)?;
        input.players.look_up(caller, move |players, caller| {
            let more = [("players", people::ids(&players.known))];
            let sorted = which.change(caller, right, (way.what, &more), |_, cluster| {
                let mut sorted = Sorted::default();
                for player in &players.known {
                    let is_done = if is_added {
                        cluster.add_helper(player.id).map_err(|_| too_many())?
                    } else {
                        let before = cluster.helpers.len();
                        cluster.helpers.retain(|own| *own != player.id);
                        cluster.helpers.len() < before
                    };
                    sorted.put(player, is_done);
                }
                Ok(sorted)
            })?;
            let mut lines = Vec::new();
            if !sorted.done.is_empty() {
                let line = Message::new(way.done).arg(people::names(&sorted.done));
                lines.push(look::done(line.arg(which.shown())));
            }
            if !sorted.left.is_empty() {
                let line = Message::new(way.not).arg(people::names(&sorted.left));
                lines.push(look::error(line));
            }
            Ok(people::tell(caller, lines, &sorted.done, way.told, &which))
        })
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("cluster.helpers");
