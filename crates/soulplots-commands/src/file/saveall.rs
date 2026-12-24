//! `/plot schematic saveall`: all plots of an area as files.

use soulkit::arguments;
use soulkit::command::{Outcome, Required};
use soulkit::message::Message;
use soulplots_core::view::AreaNo;

use super::{Export, Exports, own_name};
use crate::access::{self, Spot};
use crate::kind::OneArea;
use crate::{Command, Effect, PLOT, SoulPlots, look};

/// So many reasons are shown why a plot could not be saved.
const SHOWN: usize = 5;

arguments! {
    struct Input for SoulPlots {
        area: AreaNo = Required(OneArea),
    }
}

pub const COMMAND: Command = Command::new(
    &[
        "schematic saveall",
        "sch saveall",
        "schem saveall",
        "schematic exportall",
        "exportall",
    ],
    "soulplots.schematic.saveall",
    |given, call| {
        let (number, caller) = (Input::read(given)?.area, call.caller());
        let area = caller.own().view.area(number).ok_or_else(access::no_area)?;
        access::is_open(area)?;
        let file = |plot: &_| own_name(caller, &area.name, plot);
        let plots = area.plots.iter();
        let files: Vec<_> = plots
            .map(|(_, plot)| {
                let spot = Spot {
                    area: number,
                    id: plot.id(),
                };
                Export::Schematic(spot, file(plot))
            })
            .collect();
        if files.is_empty() {
            return Err(Message::new("file.saveall.none").into());
        }
        let line = Message::new("file.saveall.begun").arg(look::value(files.len()));
        Ok(Outcome::Own(Effect::Export(Exports {
            lines: vec![line],
            files,
            answer: Box::new(|files| {
                let done = files.iter().filter(|file| file.is_ok()).count();
                let failed = files.into_iter().filter_map(Result::err);
                let failed = failed.take(SHOWN);
                let mut lines: Vec<_> = failed
                    .map(|why| look::error(Message::new("file.not-written").arg(why)))
                    .collect();
                let line = Message::new("file.saveall.done").arg(look::value(done));
                lines.push(look::done(line));
                lines
            }),
        })))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("file.saveall");
