//! `/plot import areas`: takes over the areas of a `worlds.yml`, as guides have them.

use soulkit::arguments;
use soulkit::command::kind::Words;
use soulkit::command::{Outcome, Required, Switch};
use soulkit::message::Message;
use soulplots_core::import::Old;

use super::import::{places, take};
use crate::{Asker, Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        only_shows: bool = Switch('n'),
        file: String = Required(Words),
    }
}

pub const COMMAND: Command = Command::new(&["import areas"], "soulplots.admin", |given, _| {
    let input = Input::read(given)?;
    Ok(Outcome::later(move |caller: Asker<'_>| {
        let own = caller.own().server.folder();
        let Some(file) = places(&own, &input.file).find(|file| file.is_file()) else {
            let what = Message::new("admin.areas.no-file");
            return Err(what.arg(look::value(&*input.file)).into());
        };
        // Areas that are there stay, so nothing has to be forced.
        Ok(take(caller, &file, Old::areas(&file), input.only_shows, true)?.into())
    }))
})
.within(&PLOT)
.text("admin.areas")
.takes(Input::PARAMS);
