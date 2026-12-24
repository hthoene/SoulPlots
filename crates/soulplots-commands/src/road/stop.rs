//! `/plot regenallroads stop`: leaves the roads that are still to be made as they are.

use soulkit::message::Message;

use crate::{Command, PLOT, look};

pub const COMMAND: Command = Command::new(
    &["regenallroads stop", "rgar stop"],
    "soulplots.regenallroads",
    |_, call| {
        let seen = call.own();
        let left = seen.change(|view| {
            let areas: Vec<_> = view.areas().map(|(area, _)| area).collect();
            let is_running = |work| seen.server.is_running(work);
            let left = areas.into_iter();
            Ok(left.map(|area| view.leave_roads(area, is_running)).sum())
        });
        let left: usize = left?;
        Ok(if left == 0 {
            Message::new("roads.stop.none").into()
        } else {
            look::done(Message::new("roads.stop.done").arg(look::value(left))).into()
        })
    },
)
.within(&PLOT)
.text("roads.stop");
