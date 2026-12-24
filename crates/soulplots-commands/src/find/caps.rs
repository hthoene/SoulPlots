//! `/plot caps`: how many beings a plot has, and how many it may have.

use soulkit::arguments;
use soulkit::command::{Before, Outcome};
use soulkit::message::Message;
use soulplots_core::flag::{self, Flag, Value};

use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, Effect, PLOT, SoulPlots, begin, look};

/// In the order they are counted in.
const CAPS: [Flag; 6] = [
    flag::ENTITY_CAP,
    flag::MOB_CAP,
    flag::ANIMAL_CAP,
    flag::HOSTILE_CAP,
    flag::MISC_CAP,
    flag::VEHICLE_CAP,
];

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(&["caps"], "soulplots.caps", |given, call| {
    let caller = call.caller();
    let spot = access::spot(caller, Input::read(given)?.plot)?;
    let area = access::area(&call.own().view, spot)?;
    let (_, plot) = access::owned(area, spot.id)?;
    if !begin::who(caller).is_some_and(|player| plot.is_owner(player)) {
        access::needs(caller, "soulplots.admin.caps.other")?;
    }
    let limits = CAPS.map(|cap| match area.rules.flags.value(&plot.flags, cap) {
        Some(Value::Whole(most)) => Some(*most),
        _ => None,
    });
    let title = Message::new("find.caps.title").arg(begin::name(caller, spot));
    Ok(Outcome::Own(Effect::Beings {
        spot,
        answer: Box::new(move |counts| {
            let Some(counts) = counts else {
                return vec![look::error(Message::new("find.caps.unknown"))];
            };
            let caps = CAPS.into_iter().zip(counts).zip(limits);
            let lines = caps.map(|((cap, count), most)| {
                let most = most.map_or_else(
                    || Message::new("find.caps.no-limit"),
                    |most| Message::text(most.to_string()),
                );
                let line = Message::new("find.caps.line").arg(look::value(cap.name()));
                line.arg(look::value(count)).arg(look::value(most))
            });
            let mut all = vec![title.heading()];
            all.extend(lines);
            all
        }),
    }))
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("find.caps");
