//! `/plot import agree`: an admin has looked at the ground of an area that was taken over.

use soulkit::arguments;
use soulkit::command::{Outcome, Required};
use soulkit::message::Message;
use soulplots_core::import::Staged;
use soulplots_core::view::AreaNo;

use crate::kind::OneArea;
use crate::setup::make;
use crate::{Asker, Command, PLOT, SoulPlots, access, begin, look};

arguments! {
    struct Input for SoulPlots {
        area: AreaNo = Required(OneArea),
    }
}

pub const COMMAND: Command = Command::new(&["import agree"], "soulplots.admin", |given, _| {
    let input = Input::read(given)?;
    Ok(Outcome::later(move |caller: Asker<'_>| {
        let seen = caller.own();
        let area = seen.view.area(input.area).ok_or_else(access::no_area)?;
        let name = look::value(&*area.name);
        if !area.is_unsure {
            return Err(Message::new("admin.agree.is-sure").arg(name).into());
        }
        if area.is_single() {
            // What is there now counts as what was there before.
            seen.change(|view| {
                let begun = view.note_ground(input.area, begin::who(caller));
                begun.map_err(|why| make::refused(&why))
            })?;
            return Ok(look::done(Message::new("admin.agree.noted").arg(name)).into());
        }
        let own = seen.server.folder();
        let noted = Staged::of(&own).check_off(&area.name);
        noted.map_err(|error| {
            Message::new("admin.import.not-written").arg(error.to_string())
        })?;
        seen.change(|view| {
            let area = view.area_mut(input.area).ok_or_else(access::no_area)?;
            area.is_unsure = false;
            Ok(())
        })?;
        Ok(look::done(Message::new("admin.agree.done").arg(name)).into())
    }))
})
.within(&PLOT)
.text("admin.agree")
.takes(Input::PARAMS);
