//! `/plot template import`: a new area like the one a template was made of.

use soulkit::arguments;
use soulkit::command::confirm::Agreement;
use soulkit::command::kind::Word;
use soulkit::command::{Answer, Outcome, Required};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulplots_core::schematic::Name;

use super::make;
use super::template::{schematics, templates};
use crate::{Asker, Command, PLOT, SoulPlots};

arguments! {
    struct Input for SoulPlots {
        area: String = Required(Word),
        template: String = Required(Word),
    }
}

pub const COMMAND: Command = Command::new(&["template import"], "soulplots.admin", |given, call| {
    let input = Input::read(given)?;
    let agreement = call.agreement();
    Ok(Outcome::later(move |caller| {
        import(caller, &input.area, &input.template, &agreement)
    }))
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("setup.template.import");

fn import(
    caller: Asker<'_>,
    area: &str,
    template: &str,
    agreement: &Agreement,
) -> Answer<SoulPlots> {
    let seen = caller.own();
    let templates = templates(seen);
    let name = Name::parse(template)?;
    let settings = templates.read(&name).map_err(|problems| {
        let first = problems.first().map(Problem::message);
        first.unwrap_or_else(|| Message::new("setup.template.empty"))
    })?;
    let Some(settings) = settings else {
        let all = templates.all().unwrap_or_default();
        let line = Message::new("setup.template.none").arg(template);
        return Err(line.arg(Message::listed(all.into_iter().map(Message::from))).into());
    };
    let area = match area.rsplit_once(':') {
        Some((world, id)) if settings.is_partial() => {
            let world = seen.server.loaded_world(world);
            let world = world.ok_or_else(|| make::no_world(area))?;
            format!("{}:{}", world.name, make::read_name(id)?)
        }
        None if !settings.is_partial() => make::read_name(area)?,
        _ => {
            let key = if settings.is_partial() {
                "setup.template.partial"
            } else {
                "setup.template.whole"
            };
            return Err(Message::new(key).arg(template).into());
        }
    };
    // It may be the first area of this server; if they cannot be read, the check says so.
    seen.server.read_tables();
    make::check(caller, &area, &settings)?;
    if let Some(question) = make::question(seen, &area, &settings) {
        agreement.confirm(question)?;
    }
    // Before the area is there, which looks for them at once.
    let given = templates.give(&name, &area, &schematics(seen));
    given.map_err(|error| Message::new("setup.template.unwritten").arg(error.to_string()))?;
    make::made(caller, &area, &settings)
}
