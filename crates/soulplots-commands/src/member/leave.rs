//! `/plot leave`: takes oneself off somebody else's plot.

use soulkit::arguments;
use soulkit::command::Before;
use soulkit::message::Message;
use soulplots_core::outside;
use soulplots_core::plot::Role;
use soulplots_core::view::Area;

use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, ask, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(&["leave"], "soulplots.leave", |given, call| {
    let player = call.player()?;
    let spot = access::spot(call.caller(), Input::read(given)?.plot)?;
    let seen = call.own();
    let check = |area: &Area| {
        let (number, plot) = access::at_rest(area, spot.id)?;
        if plot.is_owner(player) {
            return Err(Message::new("member.leave.owner"));
        }
        match plot.members.named(player) {
            Some(Role::Added | Role::Trusted) => Ok(number),
            // Whoever is denied cannot undo that.
            Some(Role::Denied) | None => Err(Message::new("member.leave.no-member")),
        }
    };
    check(access::area(&seen.view, spot)?)?;
    let more = [("players", outside::player(Some(player)))];
    ask::others(call.caller(), "remove", spot, &more)?;
    seen.change(|view| {
        let area = view.area_mut(spot.area).ok_or_else(access::no_area)?;
        let number = check(area)?;
        let left = area.plots.change(number, |plot| plot.members.remove(player));
        left.map_err(|why| access::refused(&why, area))
    })?;
    let id = look::value(look::typed(&seen.view, spot));
    Ok(look::done(Message::new("member.leave.done").arg(id)).into())
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("member.leave");
