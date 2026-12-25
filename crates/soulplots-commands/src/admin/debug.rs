//! `/plot debug`: what an admin needs to know to look for a mistake.

use soulkit::command::{Caller, Outcome};
use soulkit::message::{Message, Tone};
use soulplots_core::plot::Plot;
use soulplots_core::view::Area;
use soulplots_core::work::Order;

use crate::seen::Trouble;
use crate::{Asker, Command, PLOT, SoulPlots, look};

/// So many works that have failed are named. How many there are stands above them.
const MOST_TROUBLES: usize = 10;

pub const COMMAND: Command = Command::new(&["debug"], "soulplots.admin", |_, _| {
    // Whether everything is saved can take a moment while a file is written.
    Ok(Outcome::later(|caller: &dyn Caller<SoulPlots>| Ok(report(caller).into())))
})
.within(&PLOT)
.text("admin.debug");

fn report(caller: Asker<'_>) -> Vec<Message> {
    let (seen, about) = (caller.own(), caller.about());
    let version = Message::new("find.plugin.version")
        .arg(look::value(about.version))
        .arg(about.format)
        .arg(look::value(about.server));
    let mut lines = vec![version];
    for (number, area) in seen.view.areas() {
        let is_loaded = seen.view.world_of(number).is_some();
        lines.push(place(area, is_loaded));
    }
    if lines.len() == 1 {
        lines.push(Message::new("access.none"));
    }
    let running = seen.server.running();
    let works = running.works.map(look::value);
    let line = Message::new("admin.debug.works");
    lines.push(works.into_iter().fold(line, Message::arg));
    lines.extend(running.troubles.iter().take(MOST_TROUBLES).map(trouble));
    let handlers = running.handlers.into_iter().map(Message::text);
    lines.push(if handlers.len() == 0 {
        Message::new("admin.debug.asleep")
    } else {
        Message::new("admin.debug.awake").arg(look::list(handlers))
    });
    lines.push(match seen.server.due() {
        None => Message::new("admin.debug.no-expiry"),
        Some(found) => Message::new("admin.debug.expiry")
            .arg(look::value(found.due.len()))
            .arg(look::value(found.unsure)),
    });
    lines.push(Message::new(if running.is_saved {
        "admin.debug.saved"
    } else {
        "admin.debug.unsaved"
    }));
    lines
}

fn trouble(it: &Trouble) -> Message {
    let at = &it.work.at;
    let line = match it.work.order {
        Order::Roads { .. } => Message::new("admin.debug.trouble-roads"),
        Order::Ground | Order::Unowned { .. } => Message::new("admin.debug.trouble-ground"),
        _ => Message::new("admin.debug.trouble").arg(look::value(at.id().to_string())),
    };
    line.arg(look::value(&*at.area))
        .arg(look::value(it.tries))
        .arg(Message::text(it.why.clone()))
        .arg(look::value(it.next.as_secs()))
        .tone(Tone::Error)
}

fn place(area: &Area, is_loaded: bool) -> Message {
    let state = match (area.is_open, is_loaded) {
        (false, _) => "admin.debug.closed",
        (_, false) => "admin.debug.unloaded",
        _ => "admin.debug.open",
    };
    let merged = area.plots.iter().filter(|(_, plot)| Plot::is_merged(plot));
    Message::new("admin.debug.area")
        .arg(look::value(&*area.name))
        .arg(Message::new(state))
        .arg(look::value(area.plots.len()))
        .arg(look::value(merged.count()))
        .arg(look::value(area.plots.lots()))
        .arg(look::value(area.clusters.len()))
}

#[cfg(test)]
mod tests {
    use crate::testing::{ANNA, Town, lines};

    #[test]
    fn it_shows_areas_works_and_what_is_awake() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        assert_eq!(
            lines("/plot debug", &town.console()),
            [
                "SoulPlots 1.2.3 (native) on Soulshale 0.1.0 for Minecraft 26.4.1",
                "Area world, open: 1 plots, 0 of them merged, with 1 ids; 0 clusters.",
                "Works: 1 waiting, 2 running, 3 failed, 4 done but not saved by the server yet.",
                "Handlers awake: Build",
                "Expiry is off.",
                "Everything is saved.",
            ]
        );
        town.finds(&[(1, 1)]);
        let told = lines("/plot debug", &town.console());
        assert_eq!(
            told[4],
            "Expiry: 1 plots are due. Of 2 more nobody knows when their owners were online last."
        );
        lines("/plot backup save", &town.anna());
        town.fails(4, "disk full", 40);
        assert_eq!(
            lines("/plot debug", &town.console())[3],
            "Plot 1;1 in world: the work on its ground has failed 4 times, last because of: disk full. It is tried again in 40 s, or at once with /plot reload."
        );
    }
}
