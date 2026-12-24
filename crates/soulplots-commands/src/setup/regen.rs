//! `/plot area regen`: makes the ground of an area inside of a world anew.

use soulkit::message::Message;

use super::make;
use crate::{Command, PLOT, access, begin, look};

pub const COMMAND: Command = Command::new(
    &["area regen", "world regen"],
    "soulplots.area.regen",
    |_, call| {
        let (seen, caller) = (call.own(), call.caller());
        call.player()?;
        let world = seen.server.world(&call.world(None)?);
        let at = call.position()?;
        let here = world.and_then(|world| seen.view.here(world, at));
        let here = here.ok_or_else(|| Message::new("access.no-area-here"))?;
        let area = seen.view.area(here.area).ok_or_else(access::no_area)?;
        access::is_open(area)?;
        let grid = area.plots.grid();
        let Some(plan) = grid.extent() else {
            return Err(Message::new("setup.regen.endless").into());
        };
        if area.is_wild() {
            return Err(Message::new("access.wild").into());
        }
        if area.is_single() && area.is_unsure {
            return Err(Message::new("ground.unnoted").into());
        }
        if area.locks.any().is_some() {
            return Err(Message::new("setup.busy").into());
        }
        let name = look::value(&*area.name);
        let what = Message::new("setup.regen.sure")
            .arg(name.clone())
            .arg(look::value(make::place(plan.min)))
            .arg(look::value(make::place(plan.max)))
            .arg(look::value(area.plots.len()));
        let what = if area.is_single() {
            let what = Message::new("setup.regen.sure-single");
            what.arg(name.clone())
        } else {
            what
        };
        make::ask(call, what, &format!("{} {}", area.name, area.plots.len()))?;
        let by = begin::who(caller);
        seen.change(|view| {
            let begun = view.make_ground(here.area, by);
            begun.map(drop).map_err(|why| make::refused(&why))
        })?;
        Ok(look::done(Message::new("setup.regen.begun").arg(name)).into())
    },
)
.within(&PLOT)
.player()
.text("setup.regen");
