//! `/plot auto`: takes the next plot nobody owns.

use soulkit::message::Message;

use super::{Allowed, done};
use crate::access::{self, Spot};
use crate::{Command, PLOT, kind};

pub const COMMAND: Command = Command::new(&["auto", "a"], "soulplots.auto", |_, call| {
    let caller = call.caller();
    let player = call.player()?;
    let area = access::area_here(caller)
        .ok_or_else(|| Message::new("claim.which-area").arg(kind::area_names(caller)))?;
    let seen = call.own();
    let allowed = Allowed::new(caller, player);
    // Two players at the same moment change the state one after the other, so each one finds
    // another plot.
    let spot = seen.change(|view| {
        let found = view.area(area).ok_or_else(access::no_area)?;
        access::is_open(found)?;
        let is_at_rest = |id: &_| found.locks.by(*id).is_none();
        let id = found.plots.free().find(is_at_rest);
        let id = id.ok_or_else(|| Message::new("claim.none-left"))?;
        let spot = Spot { area, id };
        allowed.insert(view, spot)?;
        Ok(spot)
    })?;
    done(caller, player, spot, seen.settings.teleport.on_auto)
})
.within(&PLOT)
.player()
.text("claim.auto");
