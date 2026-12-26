//! What all commands that work on the ground share: the question before, the change that begins the
//! work, and bringing players out.

use std::sync::Arc;

use soulkit::command::confirm::{Agreement, Question};
use soulkit::command::{Failure, Outcome, Sender};
use soulkit::message::Message;
use soulplots_core::grid::{PlotId, Sides};
use soulplots_core::set::PlotNo;
use soulplots_core::view::{View, WorkNo};
use soulplots_core::work::{Asked, Ordered, WorkError};

use crate::access::{self, Right, Spot};
use crate::arrive::Trip;
use crate::member::out;
use crate::{Asker, Effect, SoulPlots, ask, look};

/// Is never asked whether they are sure.
pub const NEVER_ASKED: &str = "soulplots.confirm.bypass";

/// The player who types; `None` for the console.
pub fn who(caller: Asker<'_>) -> Option<u128> {
    match caller.sender() {
        Sender::Player(player) => Some(player),
        _ => None,
    }
}

/// The id of a plot for a message.
pub fn name(caller: Asker<'_>, spot: Spot) -> Message {
    Message::from(look::typed(&caller.own().view, spot))
}

/// Whether the sender begins at once.
pub fn is_never_asked(caller: Asker<'_>) -> bool {
    who(caller).is_some() && access::may(caller, NEVER_ASKED)
}

/// Goes on only if the sender is sure, or never asked.
pub fn sure(
    caller: Asker<'_>,
    agreement: &Agreement,
    spot: Spot,
    what: Message,
) -> Result<(), Failure> {
    if is_never_asked(caller) {
        return Ok(());
    }
    agreement.confirm(question(caller, what, &[spot], "")?)
}

/// A question about plots. The answer does not count any more if one of them has other owners then,
/// or was joined or unlinked, or if it is about something else by then.
pub fn question(
    caller: Asker<'_>,
    what: Message,
    spots: &[Spot],
    about: &str,
) -> Result<Question, Message> {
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
    Ok(Question::new(what, (stamp, about)).seconds(seconds))
}

/// Changes a plot and begins what follows on the ground, if the sender still has the right to it and
/// no other plugin refuses it. They are told `what` it is, and more about it.
pub fn work(
    caller: Asker<'_>,
    spot: Spot,
    right: Right,
    (what, more): (&str, ask::More<'_>),
    begin: impl FnOnce(&mut View, PlotNo, Option<u128>) -> Result<WorkNo, WorkError>,
) -> Result<(), Message> {
    ordered(caller, spot, right, (what, more), None, begin).map(drop)
}

/// The same for the order of another plugin, if there is one, with the work that has begun.
pub fn ordered(
    caller: Asker<'_>,
    spot: Spot,
    right: Right,
    (what, more): (&str, ask::More<'_>),
    order: Option<&Arc<Ordered>>,
    begin: impl FnOnce(&mut View, PlotNo, Option<u128>) -> Result<WorkNo, WorkError>,
) -> Result<WorkNo, Message> {
    ask::others(caller, what, spot, more)?;
    let by = who(caller);
    let has_backup = caller.own().settings.backup.automatic_backups;
    change(caller, order, |view| {
        let (plot, _) = right.check(access::area(view, spot)?, spot.id)?;
        let work = begin(view, plot, by).map_err(|why| refused(&why, view, spot))?;
        if has_backup {
            view.keep_backup(work);
        }
        Ok(work)
    })
}

/// Changes plots and answers which work follows. That of an order gets its number in the same step,
/// so that the order is noted together with what it has changed, and only once.
pub fn change(
    caller: Asker<'_>,
    order: Option<&Arc<Ordered>>,
    edit: impl FnOnce(&mut View) -> Result<WorkNo, Message>,
) -> Result<WorkNo, Message> {
    let order = order.or(caller.own().order.as_ref());
    caller.own().change(|view| {
        let works = view.works();
        if order.is_some_and(|it| works.ordered(it).is_some() || works.ended(it).is_some()) {
            return Err(Message::new("access.changed"));
        }
        let work = edit(view)?;
        if let Some(order) = order {
            view.order_work(work, order);
        }
        Ok(work)
    })
}

/// Whether the ground of one plot fits where another one is. The sizes of plots and roads are checked
/// by the work itself.
pub fn is_level(caller: Asker<'_>, one: Spot, two: Spot) -> Result<(), Message> {
    let server = &caller.own().server;
    if one.area == two.area || server.levels(one.area) == server.levels(two.area) {
        Ok(())
    } else {
        Err(Message::new("ground.unlike"))
    }
}

/// Who asks for a work, and when.
pub fn asked(caller: Asker<'_>) -> Asked {
    Asked {
        by: who(caller),
        now_ms: caller.own().server.now_ms(),
    }
}

/// Why a work cannot begin, for the player.
pub fn refused(why: &WorkError, view: &View, spot: Spot) -> Message {
    match (why, view.area(spot.area)) {
        (WorkError::Wild, _) => Message::new("access.wild"),
        (WorkError::Closed, _) => Message::new("access.closed"),
        (WorkError::Inside, _) => Message::new("admin.trim.inside"),
        (WorkError::Busy(work), _) => access::busy(view, *work, spot.id),
        (WorkError::Change(why), Some(area)) => access::refused(why, area),
        (WorkError::Change(_), None) => access::no_area(),
        (WorkError::Merged, _) => Message::new("ground.merged"),
        (WorkError::Unlike, _) => Message::new("ground.unlike"),
        (WorkError::Unsure, Some(area)) if area.is_single() => Message::new("ground.unnoted"),
        (WorkError::Unsure, area) => {
            let name = area.map_or("", |area| &*area.name);
            Message::new("ground.unsure").arg(name)
        }
    }
}

/// Everybody who stands in a plot goes to the road.
pub fn empty(caller: Asker<'_>, spot: Spot) -> Result<Vec<Trip>, Message> {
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
