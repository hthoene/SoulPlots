//! What the commands that change the lists of a cluster share.

use soulkit::command::Outcome;
use soulkit::command::players::{Everyone, KnownPlayer, SomePlayers};
use soulkit::message::Message;
use soulplots_core::outside;

use super::found::Which;
use crate::{Asker, Effect, SoulPlots, begin, look};

/// Players by name. `*` would open the cluster to everybody, which is as good as none.
pub const PLAYERS: SomePlayers = SomePlayers(Everyone::No, crate::member::listing::MOST);

/// The names for whom something has changed, and the others.
#[derive(Debug, Default)]
pub struct Sorted<'a> {
    pub done: Vec<&'a KnownPlayer>,
    pub left: Vec<&'a KnownPlayer>,
}

impl<'a> Sorted<'a> {
    pub fn put(&mut self, player: &'a KnownPlayer, is_done: bool) {
        let list = if is_done {
            &mut self.done
        } else {
            &mut self.left
        };
        list.push(player);
    }
}

/// The players a line names, for other plugins.
pub fn ids(players: &[KnownPlayer]) -> String {
    outside::players(players.iter().map(|player| player.id))
}

/// Names in a row.
pub fn names(players: &[&KnownPlayer]) -> Message {
    look::list(players.iter().map(|player| player.shown()))
}

/// The answer to the sender, and a line to each of these players who is in the game.
pub fn tell(
    caller: Asker<'_>,
    lines: Vec<Message>,
    players: &[&KnownPlayer],
    key: &'static str,
    which: &Which,
) -> Outcome<SoulPlots> {
    let me = begin::who(caller);
    let online = caller.players().into_iter().map(|online| online.id);
    let told = online.filter(|id| Some(*id) != me && players.iter().any(|one| one.id == *id));
    let line = Message::new(key).arg(which.shown());
    let others: Vec<_> = told.map(|id| (id, line.clone())).collect();
    if others.is_empty() {
        return lines.into();
    }
    Outcome::Own(Effect::Tell { lines, others })
}
