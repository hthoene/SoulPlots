//! `/plot download`: a plot as a file to take home.

use soulkit::arguments;
use soulkit::command::kind::Choice;
use soulkit::command::{Before, Optional, Outcome};
use soulkit::message::{Click, Message, Tone};
use soulplots_core::flag;

use super::{Export, Exports};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, begin, look};

/// Also downloads the plots of others, and those that are not done.
const OTHER: &str = "soulplots.admin.command.download";

/// What the file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Schematic,
    World,
}

const FORM: Choice<Form> = Choice(&[
    (&["schematic", "sch", "schem"], Form::Schematic),
    (&["world"], Form::World),
]);

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        form: Option<Form> = Optional(FORM),
    }
}

pub const COMMAND: Command =
    Command::new(&["download", "dl"], "soulplots.download", |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let form = input.form.unwrap_or(Form::Schematic);
        if form == Form::World {
            access::needs(caller, "soulplots.download.world")?;
        }
        let spot = access::spot(caller, input.plot)?;
        let right = access::manage(caller, spot, OTHER)?;
        let seen = caller.own();
        let id = begin::name(caller, spot);
        let (_, plot) = right.check(access::area(&seen.view, spot)?, spot.id)?;
        let is_open = !seen.settings.done.required_for_download || plot.flags.has(flag::DONE);
        if !is_open && !access::may(caller, OTHER) {
            return Err(Message::new("file.download.not-done").arg(id).into());
        }
        let address = seen.settings.downloads.address.clone();
        let line = Message::new("file.download.begun").arg(id.clone());
        let file = match form {
            Form::Schematic => Export::Download(spot),
            Form::World => Export::World(spot),
        };
        Ok(Outcome::Own(Exports::one(line, file, move |file| {
            let line = if address.is_empty() {
                let line = Message::new("file.download.file");
                line.arg(id).arg(look::value(file))
            } else {
                let address = format!("{address}{file}");
                let link = Message::text(&*address).tone(Tone::Accent);
                let link = link.click(Click::Copy(address));
                Message::new("file.download.done").arg(id).arg(link)
            };
            vec![line]
        })))
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("file.download");
