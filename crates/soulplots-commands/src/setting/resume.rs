//! `/plot continue`: says that a plot is not finished after all.

use soulkit::arguments;
use soulkit::command::Before;
use soulkit::message::Message;
use soulplots_core::flag;

use super::change;
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, ask, claim};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(&["continue"], "soulplots.continue", |given, call| {
    let caller = call.caller();
    let spot = access::spot(caller, Input::read(given)?.plot)?;
    let admin = "soulplots.admin.command.continue";
    let seen = call.own();
    access::manage(caller, spot, admin)?;
    let (_, plot) = access::owned(access::area(&seen.view, spot)?, spot.id)?;
    if !plot.flags.has(flag::DONE) {
        return Err(Message::new("setting.resume.not-done").into());
    }
    // From now on it counts again.
    if !seen.settings.done.counts_towards_limit
        && let Ok(player) = call.player()
        && plot.is_owner(player)
    {
        claim::has_room(caller, player, spot.area, plot.lots().len())?;
    }
    ask::others(caller, "continue", spot, &[])?;
    change(caller, spot, admin, "setting.resume.done", |plot| {
        plot.flags.remove(flag::DONE);
        Ok(())
    })
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("setting.resume");
