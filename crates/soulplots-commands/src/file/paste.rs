//! `/plot schematic paste`: puts a file on a plot.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::{Before, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::grid::Grid;
use soulplots_core::plot::Plot;
use soulplots_core::schematic::Name;
use soulplots_core::view::WorkNo;
use soulplots_core::work::Ordered;

use super::{Found, OneSchematic};
use crate::access::{self, Right, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, begin, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        name: Name = Required(OneSchematic),
    }
}

pub const COMMAND: Command = Command::new(
    &["schematic paste", "sch paste", "schem paste"],
    "soulplots.schematic.paste",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let spot = access::spot(caller, input.plot)?;
        let right = access::manage(caller, spot, "soulplots.admin.command.schematic.paste")?;
        Ok(Outcome::later(move |caller: Asker<'_>| {
            let (_, found) = paste(caller, spot, right, &input.name, None)?;
            let line = Message::new("file.paste.begun").arg(look::value(found.name.text()));
            let mut lines = vec![look::done(line.arg(begin::name(caller, spot)))];
            let losses = found.losses;
            if losses.unknown > 0 {
                let unknown = Message::new("file.paste.unknown");
                lines.push(unknown.arg(look::value(losses.unknown.to_string())));
            }
            if losses.not_upgraded > 0 {
                let lost = Message::new("file.paste.not-upgraded");
                lines.push(lost.arg(look::value(losses.not_upgraded.to_string())));
            }
            Ok(lines.into())
        }))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("file.paste");

/// Begins it, if the file can be used and other plugins allow it. Reads the file, so only off the
/// tick.
pub fn paste(
    caller: Asker<'_>,
    spot: Spot,
    right: Right,
    name: &Name,
    order: Option<&Arc<Ordered>>,
) -> Result<(WorkNo, Found), Message> {
    let seen = caller.own();
    let found = seen.server.schematics().look_at(name);
    let found = found.map_err(|why| {
        let line = Message::new("file.paste.unusable");
        line.arg(look::value(name.text())).arg(why)
    })?;
    let area = access::area(&seen.view, spot)?;
    let (_, plot) = right.check(area, spot.id)?;
    let [x, _, z] = found.size;
    let [wide, long] = extent(area.plots.grid(), plot);
    if [x, z] != [wide, long] && !seen.settings.schematics.paste_mismatches {
        let size = |x: u32, z: u32| look::value(format!("{x} x {z}"));
        let line = Message::new("file.paste.misfit");
        return Err(line.arg(size(x, z)).arg(size(wide, long)));
    }
    let asked = begin::asked(caller);
    let more = [("schematic", found.name.text().to_owned())];
    let what = ("paste", &more[..]);
    let work = begin::ordered(caller, spot, right, what, order, |view, plot, _| {
        view.paste(spot.area, plot, found.name.text(), asked)
    })?;
    Ok((work, found))
}

/// How wide a plot is from its first to its last block, the roads inside included.
fn extent(grid: &Grid, plot: &Plot) -> [u32; 2] {
    let plans = plot.lots().iter().map(|lot| grid.plot(lot.id()));
    let whole = plans.reduce(|mut all, plan| {
        for axis in 0..2 {
            all.min[axis] = all.min[axis].min(plan.min[axis]);
            all.max[axis] = all.max[axis].max(plan.max[axis]);
        }
        all
    });
    whole.map_or([0; 2], |plan| {
        [0, 1].map(|axis| plan.max[axis].abs_diff(plan.min[axis]) + 1)
    })
}
