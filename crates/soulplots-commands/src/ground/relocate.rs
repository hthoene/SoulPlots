//! `/plot move`: brings a plot elsewhere.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::{Before, Required};
use soulkit::message::Message;
use soulplots_core::view::WorkNo;
use soulplots_core::work::Ordered;

use crate::access::{self, Right, Spot};
use crate::kind::{Goal, OneGoal, OnePlot};
use crate::{Asker, Command, PLOT, SoulPlots, ask, begin, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        goal: Goal = Required(OneGoal),
    }
}

pub const COMMAND: Command = Command::new(&["move"], "soulplots.move", |given, call| {
    let (input, caller) = (Input::read(given)?, call.caller());
    let from = access::spot(caller, input.plot)?;
    let goal = input.goal.spot(caller, from)?;
    let right = access::manage(caller, from, "soulplots.admin.command.move")?;
    relocate(caller, right, [from, goal], None)?;
    let line = Message::new("ground.move.begun").arg(begin::name(caller, from));
    Ok(look::done(line.arg(begin::name(caller, goal))).into())
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("ground.move");

/// Begins it, if other plugins allow it.
pub fn relocate(
    caller: Asker<'_>,
    right: Right,
    [from, goal]: [Spot; 2],
    order: Option<&Arc<Ordered>>,
) -> Result<WorkNo, Message> {
    begin::is_level(caller, from, goal)?;
    let asked = begin::asked(caller);
    ask::with_goal(caller, "move", from, goal)?;
    begin::change(caller, order, |view| {
        let (plot, _) = right.check(access::area(view, from)?, from.id)?;
        let moved = view.move_plot((from.area, plot), (goal.area, goal.id), asked);
        moved.map_err(|why| begin::refused(&why, view, goal))
    })
}
