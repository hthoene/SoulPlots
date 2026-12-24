//! `/plot swap`: exchanges two plots.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::{Before, Required};
use soulkit::message::Message;
use soulplots_core::view::WorkNo;
use soulplots_core::work::Ordered;

use crate::access::{self, Right, Spot};
use crate::kind::{Goal, OneGoal, OnePlot};
use crate::{Asker, Command, PLOT, SoulPlots, ask, begin, look};

/// For plots of others.
const OTHER: &str = "soulplots.admin.command.swap";

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        goal: Goal = Required(OneGoal),
    }
}

pub const COMMAND: Command = Command::new(&["swap", "switch"], "soulplots.swap", |given, call| {
    let (input, caller) = (Input::read(given)?, call.caller());
    let one = access::spot(caller, input.plot)?;
    let two = input.goal.spot(caller, one)?;
    let rights = [
        access::manage(caller, one, OTHER)?,
        access::manage(caller, two, OTHER)?,
    ];
    swap(caller, rights, [one, two], None)?;
    let line = Message::new("ground.swap.begun").arg(begin::name(caller, one));
    Ok(look::done(line.arg(begin::name(caller, two))).into())
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("ground.swap");

/// Begins it, if other plugins allow it.
pub fn swap(
    caller: Asker<'_>,
    rights: [Right; 2],
    [one, two]: [Spot; 2],
    order: Option<&Arc<Ordered>>,
) -> Result<WorkNo, Message> {
    if one == two {
        return Err(Message::new("ground.swap.same"));
    }
    begin::is_level(caller, one, two)?;
    let asked = begin::asked(caller);
    ask::with_goal(caller, "swap", one, two)?;
    begin::change(caller, order, |view| {
        let (first, _) = rights[0].check(access::area(view, one)?, one.id)?;
        let (second, _) = rights[1].check(access::area(view, two)?, two.id)?;
        let swapped = view.swap_plots((one.area, first), (two.area, second), asked);
        swapped.map_err(|why| begin::refused(&why, view, two))
    })
}
