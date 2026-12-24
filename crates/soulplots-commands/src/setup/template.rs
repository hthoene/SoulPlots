//! `/plot template export`: what an area is like as a folder, to set up the same one elsewhere.

use std::path::PathBuf;

use soulkit::arguments;
use soulkit::command::{Outcome, Required};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulplots_core::template::Templates;
use soulplots_core::view::AreaNo;

use crate::kind::OneArea;
use crate::{Asker, Command, PLOT, Seen, SoulPlots, access, look};

arguments! {
    struct Input for SoulPlots {
        area: AreaNo = Required(OneArea),
    }
}

pub const COMMAND: Command = Command::new(&["template export"], "soulplots.admin", |given, _| {
    let number = Input::read(given)?.area;
    Ok(Outcome::later(move |caller: Asker<'_>| {
        let seen = caller.own();
        let area = seen.view.area(number).ok_or_else(access::no_area)?;
        if area.is_single() {
            // It is nothing but its place and the ground there.
            return Err(Message::new("setup.template.single").into());
        }
        let areas = seen.server.areas();
        let settings = areas.get(&area.name).ok_or_else(access::no_area)?;
        let name = templates(seen).export(&area.name, settings, &schematics(seen));
        let name = name.map_err(|problem| Problem::message(&problem))?;
        let line = Message::new("setup.template.exported");
        let line = line.arg(look::value(&*area.name)).arg(look::value(name));
        Ok(look::done(line).into())
    }))
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("setup.template.export");

/// The folder with all templates.
pub fn templates(seen: &Seen) -> Templates {
    Templates::new(seen.server.folder().join(&seen.settings.paths.templates))
}

/// The folder with the schematics of all areas.
pub fn schematics(seen: &Seen) -> PathBuf {
    seen.server.folder().join(&seen.settings.paths.schematics)
}
