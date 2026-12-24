//! `/plot condense`: moves plots that lie far out to free places near the middle.

use soulkit::arguments;
use soulkit::command::confirm::Question;
use soulkit::command::kind::{Choice, Whole};
use soulkit::command::{Failure, Optional, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::grid::PlotId;
use soulplots_core::view::AreaNo;
use soulplots_core::work::Condensed;

use crate::access::{self, Spot};
use crate::kind::OneArea;
use crate::{Asker, Command, PLOT, SoulPlots, begin, look};

/// Farther out no plot can lie.
const FARTHEST: u32 = 30_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Info,
    Start,
    Stop,
}

const WAY: Choice<Way> = Choice(&[
    (&["info"], Way::Info),
    (&["start"], Way::Start),
    (&["stop"], Way::Stop),
]);

arguments! {
    struct Input for SoulPlots {
        area: AreaNo = Required(OneArea),
        way: Way = Required(WAY),
        radius: Option<u32> = Optional(Whole(0, FARTHEST)),
    }
}

pub const COMMAND: Command = Command::new(&["condense"], "soulplots.admin", |given, call| {
    let (input, caller) = (Input::read(given)?, call.caller());
    match (input.way, input.radius) {
        (Way::Info, radius) => Ok(info(caller, input.area, radius)?.into()),
        (Way::Start, None) => Err(Message::new("admin.condense.no-radius").into()),
        (Way::Start, Some(radius)) => {
            let question = question(caller, input.area, radius)?;
            if !begin::is_never_asked(caller) {
                call.agreement().confirm(question)?;
            }
            start(caller, input.area, radius)
        }
        (Way::Stop, _) => stop(caller, input.area),
    }
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("admin.condense");

fn info(caller: Asker<'_>, area: AreaNo, radius: Option<u32>) -> Result<Vec<Message>, Message> {
    let view = &caller.own().view;
    let running = view.condensing(area).map(|(_, condensed)| condensed);
    let radius = radius.or_else(|| running.map(|running| running.radius));
    let place = view.area(area).ok_or_else(access::no_area)?;
    let outside = place.outside(radius.unwrap_or(0));
    let mut lines = vec![
        Message::new("admin.condense.least")
            .arg(look::value(&*place.name))
            .arg(look::value(place.plots.len()))
            .arg(look::value(outside.least)),
    ];
    if let Some(radius) = radius {
        let line = Message::new("admin.condense.outside").arg(look::value(radius));
        lines.push(line.arg(look::value(outside.plots)));
        if outside.in_clusters > 0 {
            let line = Message::new("admin.condense.in-clusters");
            lines.push(line.arg(look::value(outside.in_clusters)));
        }
    }
    if let Some(running) = running {
        lines.push(progress("admin.condense.running", &running));
    }
    Ok(lines)
}

fn progress(key: &'static str, condensed: &Condensed) -> Message {
    Message::new(key)
        .arg(look::value(condensed.radius))
        .arg(look::value(condensed.moved))
        .arg(look::value(condensed.outside.plots))
}

/// What to ask before it begins, or why it cannot.
fn question(caller: Asker<'_>, area: AreaNo, radius: u32) -> Result<Question, Message> {
    let seen = caller.own();
    let place = seen.view.area(area).ok_or_else(access::no_area)?;
    access::is_open(place)?;
    let name = look::value(&*place.name);
    if let Some((_, running)) = seen.view.condensing(area) {
        return Err(progress("admin.condense.running", &running));
    }
    let outside = place.outside(radius);
    if outside.plots == 0 {
        return Err(Message::new("admin.condense.nothing").arg(look::value(radius)));
    }
    if radius < outside.least {
        let line = Message::new("admin.condense.too-small").arg(name);
        return Err(line.arg(look::value(outside.least)));
    }
    let sure = Message::new("admin.condense.sure")
        .arg(look::value(outside.plots))
        .arg(name)
        .arg(look::value(radius));
    let seconds = seen.settings.confirmation.confirmation_timeout_seconds;
    Ok(Question::new(sure, (place.name.to_string(), radius)).seconds(seconds))
}

fn start(caller: Asker<'_>, area: AreaNo, radius: u32) -> Result<Outcome<SoulPlots>, Failure> {
    let by = begin::who(caller);
    let name = caller.own().change(|view| {
        let begun = view.condense(area, radius, by);
        let id = PlotId::new(0, 0);
        begun.map_err(|why| begin::refused(&why, view, Spot { area, id }))?;
        Ok(view.area(area).map(|area| area.name.to_string()))
    })?;
    let line = Message::new("admin.condense.begun").arg(look::value(name.unwrap_or_default()));
    Ok(look::done(line).into())
}

fn stop(caller: Asker<'_>, area: AreaNo) -> Result<Outcome<SoulPlots>, Failure> {
    let left = caller.own().change(|view| Ok(view.leave_condensing(area)))?;
    let left = left.ok_or_else(|| Message::new("admin.condense.not-running"))?;
    Ok(look::done(progress("admin.condense.stopped", &left)).into())
}

#[cfg(test)]
mod tests {
    use soulplots_core::work::Order;

    use crate::testing::{ANNA, BEN, Town, confirmed, lines};

    #[test]
    fn it_tells_how_far_plots_lie_out_and_begins_after_a_question() {
        let town = Town::new();
        for (x, z, owner) in [(0, 0, ANNA), (9, 0, BEN), (5, -7, BEN)] {
            town.plot(x, z, owner);
        }
        let console = || town.console();
        assert_eq!(
            lines("/plot condense world info", &console()),
            ["world has 3 plots. They fit within a radius of 1, and not within a smaller one."]
        );
        assert_eq!(
            lines("/plot condense world info 7", &console())[1],
            "Outside of a radius of 7: 1 plots"
        );
        for (line, told) in [
            ("start", "Please say how far from 0;0 plots can stay: /plot condense <area> start <radius>"),
            ("start 0", "The plots of world do not fit within that. The smallest radius is 1."),
            ("start 9", "No plot that could move lies outside of a radius of 9."),
            ("stop", "This area is not being condensed."),
        ] {
            let line = format!("/plot condense world {line}");
            assert_eq!(lines(&line, &console()), [told], "{line}");
        }
        assert_eq!(town.done(), []);

        let told = confirmed("/plot condense world start 2", &console());
        assert!(told[0].starts_with("Move 2 plots of world"), "{told:?}");
        assert!(told.last().unwrap().starts_with("world is being condensed"), "{told:?}");
        let running = "Its plots are being brought within a radius of 2: 0 have moved, 2 are left.";
        assert_eq!(lines("/plot condense world info", &console())[2], running);
        assert_eq!(lines("/plot condense world start 3", &console()), [running]);
        assert_eq!(
            lines("/plot condense world stop", &console()),
            ["No further plot moves within a radius of 2. 0 have moved, 2 stay outside."]
        );
        assert_eq!(town.done(), []);

        // Whoever is never asked begins at once.
        lines("/plot condense world start 1", &town.anna());
        assert_eq!(town.done(), [Order::Condense { radius: 1, moved: 0 }]);
        assert_eq!(lines("/plot condense world start 1", &town.ben()).len(), 1);
    }
}
