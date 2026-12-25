//! `/plot trim`: removes the chunks of a world that no plot needs.

use soulkit::arguments;
use soulkit::command::confirm::Question;
use soulkit::command::kind::Choice;
use soulkit::command::{Optional, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::grid::PlotId;
use soulplots_core::view::AreaNo;

use crate::access::{self, Spot};
use crate::kind::OneArea;
use crate::{Asker, Command, PLOT, SoulPlots, Trimming, begin, look};

/// What happens besides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Also {
    Regenerate,
}

const ALSO: Choice<Also> = Choice(&[(&["regenerate"], Also::Regenerate)]);

arguments! {
    struct Input for SoulPlots {
        world: AreaNo = Required(OneArea),
        regenerate: Option<Also> = Optional(ALSO),
    }
}

pub const COMMAND: Command = Command::new(&["trim"], "soulplots.admin", |given, call| {
    let (input, caller) = (Input::read(given)?, call.caller());
    let seen = caller.own();
    let (area, renews) = (input.world, input.regenerate.is_some());
    let place = seen.view.area(area).ok_or_else(access::no_area)?;
    if let Some(running) = seen.server.trimming() {
        return Err(progress(&running).into());
    }
    let id = PlotId::new(0, 0);
    let refused = |why| begin::refused(&why, &seen.view, Spot { area, id });
    seen.view.can_trim(area).map_err(refused)?;
    let name = look::value(&*place.name);
    if !begin::is_never_asked(caller) {
        let sure = Message::new(if renews {
            "admin.trim.sure-regenerate"
        } else {
            "admin.trim.sure"
        });
        let seconds = seen.settings.confirmation.confirmation_timeout_seconds;
        let about = (place.name.to_string(), renews);
        call.agreement()
            .confirm(Question::new(sure.arg(name.clone()), about).seconds(seconds))?;
    }
    Ok(Outcome::later(move |caller: Asker<'_>| {
        let server = &caller.own().server;
        let parts = server.trim(area, renews, begin::who(caller))?;
        let line = Message::new("admin.trim.begun").arg(name);
        Ok(look::done(line.arg(look::value(parts))).into())
    }))
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("admin.trim");

/// How far the one is that runs.
fn progress(running: &Trimming) -> Message {
    Message::new("admin.trim.running")
        .arg(look::value(&*running.area))
        .arg(look::value(running.done))
        .arg(look::value(running.all))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulplots_core::view::Terrain;

    use crate::testing::{ANNA, Town, confirmed, lines};

    #[test]
    fn chunks_go_after_a_question() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let told = lines("/plot trim world", &town.console());
        assert!(told[0].starts_with("Remove all chunks of world"), "{told:?}");
        assert_eq!(town.trims(), []);
        let told = confirmed("/plot trim world", &town.console());
        assert_eq!(
            told.last().unwrap(),
            "world is being trimmed in 2 parts, one after another. A restart ends it."
        );
        assert_eq!(town.trims(), [(town.area(), false)]);
        confirmed("/plot trim world regenerate", &town.console());
        assert_eq!(town.trims(), [(town.area(), true)]);
        // Whoever is never asked begins at once.
        lines("/plot trim world", &town.anna());
        assert_eq!(town.trims(), [(town.area(), false)]);
        lines("/plot trim world", &town.ordinary(1));
        lines("/plot trim", &town.anna());
        assert_eq!(town.trims(), []);

        town.is_trimming(3, 40);
        assert_eq!(
            lines("/plot trim world", &town.anna()),
            ["world is being trimmed: 3 of 40 parts are done."]
        );
        assert_eq!(town.trims(), []);
    }

    #[test]
    fn a_server_or_world_that_cannot_do_it_loses_nothing() {
        let town = Town::new();
        town.cannot_trim();
        let told = confirmed("/plot trim world", &town.console());
        assert_eq!(
            told.last().unwrap(),
            "This version of Soulshale cannot remove chunks from worlds of plots yet. Nothing has \
             changed."
        );
        town.rules(|rules| rules.terrain = Terrain::All);
        let told = lines("/plot trim world", &town.anna());
        assert!(told[0].contains("the world's own"), "{told:?}");
        town.edit(|area| {
            area.rules = Arc::default();
            area.is_open = false;
        });
        let told = lines("/plot trim world", &town.anna());
        assert!(told[0].contains("cannot be read"), "{told:?}");
        assert_eq!(town.trims(), []);
    }
}
