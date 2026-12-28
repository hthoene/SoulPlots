//! `/plot clear`: puts the untouched ground back.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::Before;
use soulkit::message::Message;
use soulplots_core::view::WorkNo;
use soulplots_core::work::Ordered;

use crate::access::{self, Right, Spot};
use crate::arrive::Trip;
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, begin};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command =
    Command::new(&["clear", "reset"], "soulplots.clear", |given, call| {
        let caller = call.caller();
        let spot = access::spot(caller, Input::read(given)?.plot)?;
        let right = access::manage(caller, spot, "soulplots.admin.command.clear")?;
        is_possible(caller, spot)?;
        let id = begin::name(caller, spot);
        let sure = Message::new("ground.clear.sure").arg(id.clone());
        begin::sure(caller, &call.agreement(), spot, sure)?;
        let (_, trips) = clear(caller, spot, right, None)?;
        let line = Message::new("ground.clear.begun").arg(id);
        Ok(begin::answer(line, trips))
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("ground.clear");

/// Where the setting `generator.restore_terrain` is off, nobody knows what the ground was like before.
fn is_possible(caller: Asker<'_>, spot: Spot) -> Result<(), Message> {
    if access::area(&caller.own().view, spot)?.keeps_ground() {
        return Err(Message::new("access.wild"));
    }
    Ok(())
}

/// Begins it, if other plugins allow it, and answers who has to leave the plot.
pub fn clear(
    caller: Asker<'_>,
    spot: Spot,
    right: Right,
    order: Option<&Arc<Ordered>>,
) -> Result<(WorkNo, Vec<Trip>), Message> {
    is_possible(caller, spot)?;
    let begun = begin::ordered(caller, spot, right, ("clear", &[]), order, |view, plot, by| {
        view.clear(spot.area, plot, by)
    })?;
    let trips = if caller.own().settings.teleport.on_clear {
        begin::empty(caller, spot)?
    } else {
        Vec::new()
    };
    Ok((begun, trips))
}
