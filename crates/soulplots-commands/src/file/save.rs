//! `/plot schematic save`: a plot as a file.

use soulkit::arguments;
use soulkit::command::{Before, Outcome};
use soulkit::message::Message;

use super::{Export, Exports, own_name};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, begin, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(
    &["schematic save", "sch save", "schem save"],
    "soulplots.schematic.save",
    |given, call| {
        let caller = call.caller();
        let spot = access::spot(caller, Input::read(given)?.plot)?;
        let right = access::manage(caller, spot, "soulplots.admin.command.schematic.save")?;
        let area = access::area(&caller.own().view, spot)?;
        let name = own_name(caller, &area.name, right.check(area, spot.id)?.1);
        let id = begin::name(caller, spot);
        let line = Message::new("file.save.begun").arg(id.clone());
        let file = Export::Schematic(spot, name);
        Ok(Outcome::Own(Exports::one(line, file, |file| {
            let line = Message::new("file.save.done");
            vec![look::done(line.arg(id).arg(look::value(file)))]
        })))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("file.save");
