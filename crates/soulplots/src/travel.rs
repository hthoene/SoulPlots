//! Taking players to plots: what a trip of the commands means for the library, and what the player
//! is told.

use std::sync::{Arc, Weak};
use std::time::Duration;

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit::place::{Footing, Search};
use soulkit_protect_server::Kept;
use soulkit_server::sdk::error;
use soulkit_server::travel::{End, Journey, Place};
use soulkit_server::{Texts, travel};
use soulplots_commands::arrive::{Goal, Trip};

use crate::language::Languages;
use crate::needs::Handlers;
use crate::plugin::SoulPlots;

/// The nearest place in the column. A home may hang in the air, for those who fly, but not over the
/// void.
const COLUMN: Search = Search {
    across: 0,
    up_down: u32::MAX,
    footing: Footing::AnyGround,
};

/// Takes players somewhere. Copies are the same.
#[derive(Clone, Debug)]
pub struct Travel {
    pub kept: Arc<Kept<SoulPlots>>,
    pub texts: Arc<Texts>,
    pub languages: Arc<Languages>,
    /// Not kept alive from here, because they have this.
    pub handlers: Weak<Handlers>,
    pub journeys: travel::Travel,
}

impl Travel {
    /// Lets a player go. The answer comes when they are there, or something is wrong.
    pub fn go(&self, trip: Trip) {
        let Trip {
            player,
            to,
            line,
            delay,
        } = trip;
        if self.kept.players.get(player).is_none() {
            return;
        }
        let (texts, handlers) = (Arc::clone(&self.texts), Weak::clone(&self.handlers));
        let journey = Journey::new(player, goal(to))
            .stand_still(Duration::from_secs(delay.into()))
            .then(move |end| {
                if let End::Arrived(_) = end
                    && let Some(handlers) = handlers.upgrade()
                {
                    handlers.look_at(player);
                }
                if let Some(line) = told(end, line) {
                    texts.send(Sender::Player(player), vec![line]);
                }
            });
        self.journeys.go(journey);
    }
}

fn goal(to: Goal) -> travel::Goal {
    match to {
        Goal::Column {
            world,
            at: [x, z],
            height,
            yaw,
            pitch,
        } => travel::Goal {
            world,
            place: Place::At {
                x,
                y: height,
                z,
                yaw,
                pitch,
            },
            search: COLUMN,
        },
        Goal::Spawn { world } => travel::Goal {
            world,
            place: Place::Spawn,
            search: Search::EXACT,
        },
    }
}

/// What the player is told about the end of a trip; `there` if they have arrived.
fn told(end: End, there: Message) -> Option<Message> {
    let key = match end {
        End::Arrived(_) => return Some(there),
        End::Moved => "find.moved",
        End::NoWorld => "find.no-world",
        End::NoPlace => "find.no-ground",
        End::TooLong => "find.failed",
        End::Failed(error) => {
            error!("a player stays where they are: {error}");
            "find.failed"
        }
        // Whoever has refused it tells them why, and of the others they know.
        _ => return None,
    };
    Some(Message::new(key).tone(Tone::Error))
}
