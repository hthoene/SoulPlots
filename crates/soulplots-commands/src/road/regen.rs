//! `/plot debugroadregen`: makes the roads nearby anew, to try them out.

use soulkit::arguments;
use soulkit::command::kind::{Choice, Whole};
use soulkit::command::{Optional, Required};
use soulkit::message::Message;
use soulplots_core::grid::Plan;
use soulplots_core::plot::Lot;
use soulplots_core::view::AreaNo;
use soulplots_core::work::roads_beside;

use super::{MOST_HEIGHT, make, region};
use crate::access::{self, Spot};
use crate::{Asker, Command, PLOT, SoulPlots, begin};

/// Which roads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Near {
    /// Those east and south of the plot.
    Plot,
    /// All in the same file of the world.
    Region,
}

const NEAR: Choice<Near> = Choice(&[(&["plot"], Near::Plot), (&["region"], Near::Region)]);

arguments! {
    struct Input for SoulPlots {
        near: Near = Required(NEAR),
        height: Option<u32> = Optional(Whole(0, MOST_HEIGHT)),
    }
}

pub const COMMAND: Command = Command::new(
    &["debugroadregen"],
    "soulplots.debugroadregen",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let (area, parts) = match input.near {
            Near::Plot => beside(caller)?,
            Near::Region => {
                let area = access::area_here(caller);
                let area = area.ok_or_else(|| Message::new("access.no-area-here"))?;
                let at = caller.position();
                let at = at.ok_or_else(|| Message::new("access.no-area-here"))?;
                (area, vec![region(at.x, at.z)])
            }
        };
        make(caller.own(), begin::who(caller), area, &parts, input.height.unwrap_or(0))?;
        Ok(Message::new("roads.regen.begun").into())
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("roads.regen");

/// The roads beside the plot the sender is in, all of a merged one.
fn beside(caller: Asker<'_>) -> Result<(AreaNo, Vec<Plan>), Message> {
    let spot @ Spot { area, id } = access::spot(caller, None)?;
    let place = access::area(&caller.own().view, spot)?;
    let ids = match access::owned(place, id) {
        Ok((_, plot)) => plot.lots().iter().map(Lot::id).collect(),
        Err(_) => vec![id],
    };
    let grid = place.plots.grid();
    let parts = ids.into_iter().map(|id| roads_beside(grid, id));
    Ok((area, parts.collect()))
}
