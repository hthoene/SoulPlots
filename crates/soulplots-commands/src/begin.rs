//! What all commands that work on the ground share: the question before, the change that begins the
//! work, and bringing players out.

use soulkit::command::confirm::{Agreement, Question};
use soulkit::command::{Failure, Outcome, Sender};
use soulkit::message::Message;
use soulplots_core::grid::{PlotId, Sides};
use soulplots_core::set::PlotNo;
use soulplots_core::view::{View, WorkNo};
use soulplots_core::work::WorkError;

use crate::access::{self, Right, Spot};
use crate::arrive::Trip;
use crate::member::out;
use crate::{Asker, Effect, SoulPlots, look};

/// Is never asked whether they are sure.
const NEVER_ASKED: &str = "soulplots.confirm.bypass";

/// The player who types; `None` for the console.
pub fn who(caller: Asker<'_>) -> Option<u128> {
    match caller.sender() {
        Sender::Player(player) => Some(player),
        _ => None,
    }
}

/// The id of a plot for a message.
pub fn name(caller: Asker<'_>, spot: Spot) -> Message {
    look::value(look::typed(&caller.own().view, spot))
}

/// Goes on only if the sender is sure, or never asked.
pub fn sure(
    caller: Asker<'_>,
    agreement: &Agreement,
    spot: Spot,
    what: Message,
) -> Result<(), Failure> {
    if who(caller).is_some() && access::may(caller, NEVER_ASKED) {
        return Ok(());
    }
    agreement.confirm(question(caller, what, &[spot])?)
}

/// A question about plots. The answer does not count any more if one of them has other owners then,
/// or was joined or unlinked.
pub fn question(caller: Asker<'_>, what: Message, spots: &[Spot]) -> Result<Question, Message> {
    let seen = caller.own();
    let mut stamp = Vec::new();
    for &spot in spots {
        let area = access::area(&seen.view, spot)?;
        let (_, plot) = access::owned(area, spot.id)?;
        let lots = plot.lots().iter();
        let lots = lots.map(|lot| (lot.id(), lot.owner(), lot.joins()));
        stamp.push((&area.name, lots.collect::<Vec<(PlotId, u128, Sides)>>()));
    }
    let seconds = seen.settings.confirmation.confirmation_timeout_seconds;
    Ok(Question::new(what, stamp).seconds(seconds))
}

/// Changes a plot and begins what follows on the ground, if the sender still has the right to it.
pub fn work(
    caller: Asker<'_>,
    spot: Spot,
    right: Right,
    begin: impl FnOnce(&mut View, PlotNo, Option<u128>) -> Result<WorkNo, WorkError>,
) -> Result<(), Message> {
    let by = who(caller);
    caller.own().change(|view| {
        let (plot, _) = right.check(access::area(view, spot)?, spot.id)?;
        begin(view, plot, by).map_err(|why| refused(&why, view, spot))?;
        Ok(())
    })
}

/// Why a work cannot begin, for the player.
pub fn refused(why: &WorkError, view: &View, spot: Spot) -> Message {
    match (why, view.area(spot.area)) {
        (WorkError::Wild, _) => Message::new("access.wild"),
        (WorkError::Closed, _) => Message::new("access.closed"),
        (WorkError::Busy(work), _) => access::busy(view, *work, spot.id),
        (WorkError::Change(why), Some(area)) => access::refused(why, area),
        (WorkError::Change(_), None) => access::no_area(),
    }
}

/// Everybody who stands in a plot goes to the road.
pub fn empty(caller: Asker<'_>, spot: Spot) -> Result<Vec<Trip>, Failure> {
    let players = caller.players().into_iter();
    let players = players.filter(|player| out::is_in(caller, spot, player.id));
    let trip = |id| {
        let line = Message::new("ground.brought-out").arg(name(caller, spot));
        out::bring_out(caller, spot, id, line)
    };
    players.map(|player| trip(player.id)).collect()
}

/// Says something, and takes players somewhere.
pub fn answer(line: Message, trips: Vec<Trip>) -> Outcome<SoulPlots> {
    if trips.is_empty() {
        return line.into();
    }
    let lines = vec![line];
    Outcome::Own(Effect::Travel { lines, trips })
}
