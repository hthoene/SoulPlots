//! `/plot claim`: takes a plot nobody owns.

use soulkit::arguments;
use soulkit::command::Before;
use soulkit::message::Message;

use super::{Allowed, done};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(&["claim", "c"], "soulplots.claim", |given, call| {
    let caller = call.caller();
    let player = call.player()?;
    let spot = access::spot(caller, Input::read(given)?.plot)?;
    let seen = call.own();
    let area = access::area(&seen.view, spot)?;
    if let Ok((_, plot)) = access::owned(area, spot.id) {
        let id = look::value(spot.id.to_string());
        return Err(if plot.is_owner(player) {
            Message::new("claim.yours").arg(id).into()
        } else if plot.is_of_server() {
            Message::new("claim.of-server").arg(id).into()
        } else {
            let owners = look::list(plot.owners().map(|owner| look::player(caller, owner)));
            Message::new("claim.taken").arg(id).arg(owners).into()
        });
    }
    let allowed = Allowed::new(caller, player);
    seen.change(|view| allowed.insert(view, spot))?;
    done(caller, player, spot, seen.settings.teleport.on_claim)
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("claim.claim");
