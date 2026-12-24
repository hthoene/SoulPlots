//! `/plot createroadschematic`: the roads beside a plot become those of its area.

use soulkit::command::Outcome;
use soulkit::message::Message;
use soulplots_core::grid::Side;

use crate::access;
use crate::file::{Export, Exports};
use crate::{Command, PLOT, begin, look};

pub const COMMAND: Command = Command::new(
    &["createroadschematic", "crs"],
    "soulplots.createroadschematic",
    |_, call| {
        let caller = call.caller();
        let spot = access::spot(caller, None)?;
        let area = access::area(&caller.own().view, spot)?;
        if area.plots.grid().road() == 0 {
            return Err(Message::new("roads.none").into());
        }
        if area.is_wild() {
            return Err(Message::new("access.wild").into());
        }
        let has = |side| area.plots.grid().limits().has(spot.id.next(side));
        if !has(Side::West) || !has(Side::North) {
            return Err(Message::new("roads.create.edge").into());
        }
        let owned = access::owned(area, spot.id).ok();
        if owned.is_some_and(|(_, plot)| plot.lots().len() > 1) {
            return Err(Message::new("roads.create.joined").into());
        }
        // Its wall and sign would be at all roads.
        let line = Message::new(if owned.is_some() {
            "roads.create.owned"
        } else {
            "roads.create.begun"
        });
        let line = line.arg(begin::name(caller, spot));
        let name = area.name.to_string();
        Ok(Outcome::Own(Exports::one(
            line,
            Export::Roads(spot),
            move |_| {
                let line = Message::new("roads.create.done").arg(look::value(&*name));
                let again = format!("/plot regenallroads {name}");
                let again = look::writes(
                    look::value(&*again),
                    again.clone(),
                    Message::new("roads.regenall.help"),
                );
                vec![look::done(line.arg(again))]
            },
        )))
    },
)
.within(&PLOT)
.player()
.text("roads.create");
