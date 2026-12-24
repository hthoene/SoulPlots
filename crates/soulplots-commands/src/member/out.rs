//! Bringing players out of a plot.

use soulkit::command::Failure;
use soulkit::command::players::Players;
use soulkit::message::Message;
use soulplots_core::plot::{Plot, Standing};
use soulplots_core::set::Place;

use crate::access::{self, Spot};
use crate::arrive::{self, Trip};
use crate::{Asker, look};

/// Cannot be kept out of any plot.
pub const ALWAYS_IN: &str = "soulplots.admin.entry.denied";

/// Whether a player in the game stands in this plot.
pub fn is_in(caller: Asker<'_>, spot: Spot, player: u128) -> bool {
    let seen = caller.own();
    let Some((world, at)) = seen.server.position(player) else {
        return false;
    };
    seen.view.here(world, at).is_some_and(|here| {
        let plots = seen.view.area(here.area).map(|area| &area.plots);
        let plot = plots.and_then(|plots| plots.at(spot.id));
        here.area == spot.area && plot.is_some_and(|plot| here.place == Place::Plot(plot))
    })
}

/// Takes a player to the road before a plot.
pub fn bring_out(
    caller: Asker<'_>,
    spot: Spot,
    player: u128,
    line: Message,
) -> Result<Trip, Failure> {
    let area = access::area(&caller.own().view, spot)?;
    Ok(Trip {
        player,
        to: arrive::outside(area, spot.id),
        line,
        delay: 0,
    })
}

/// Who of the denied stays because of a permission, by name, and who goes. `plot` is as it is
/// after the change.
pub fn denied(
    caller: Asker<'_>,
    spot: Spot,
    plot: &Plot,
    named: &Players,
) -> Result<(Vec<Message>, Vec<Trip>), Failure> {
    let id = look::value(look::typed(&caller.own().view, spot));
    let (mut stay, mut trips) = (Vec::new(), Vec::new());
    for player in caller.players() {
        if plot.standing(player.id) != Standing::Denied {
            continue;
        }
        let is_named = named.known.iter().any(|known| known.id == player.id);
        let is_in = is_in(caller, spot, player.id);
        if !is_named && !is_in {
            continue;
        }
        if access::may_other(caller, player.id, ALWAYS_IN) {
            stay.push(Message::text(player.name));
        } else if is_in {
            let line = Message::new("member.deny.told").arg(id.clone());
            trips.push(bring_out(caller, spot, player.id, look::error(line))?);
        }
    }
    Ok((stay, trips))
}
