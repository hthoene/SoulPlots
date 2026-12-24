//! `/plot copy`: the ground, flags and members of a plot on another one.

use soulkit::arguments;
use soulkit::command::{Before, Required};
use soulkit::message::Message;

use crate::access::{self, Spot};
use crate::claim;
use crate::kind::{Goal, OneGoal, OnePlot};
use crate::{Command, PLOT, SoulPlots, ask, begin, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        goal: Goal = Required(OneGoal),
    }
}

pub const COMMAND: Command =
    Command::new(&["copy", "copypaste"], "soulplots.copy", |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let from = access::spot(caller, input.plot)?;
        let goal = input.goal.spot(caller, from)?;
        let right = access::manage(caller, from, "soulplots.admin.command.copy")?;
        begin::is_level(caller, from, goal)?;
        let asked = begin::asked(caller);
        if let Some(player) = asked.by {
            // Whoever copies gets that many plots more, just as by claiming them.
            let area = access::area(&caller.own().view, from)?;
            let (_, plot) = right.check(area, from.id)?;
            claim::has_room(caller, player, goal.area, plot.lots().len())?;
        }
        ask::with_goal(caller, "copy", from, goal)?;
        call.own().change(|view| {
            let area = access::area(view, from)?;
            let (plot, _) = right.check(area, from.id)?;
            let copied = view.copy_plot((from.area, plot), (goal.area, goal.id), asked);
            copied.map_err(|why| begin::refused(&why, view, goal))
        })?;
        let line = Message::new("ground.copy.begun").arg(begin::name(caller, from));
        Ok(look::done(line.arg(begin::name(caller, goal))).into())
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("ground.copy");
