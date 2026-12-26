//! `/plot area single`: one plot from what a player has selected, with the ground that is there.

use soulkit::arguments;
use soulkit::command::kind::Word;
use soulkit::command::{Outcome, Required};
use soulkit::message::Message;
use soulkit::selection::{Area, Selection};
use soulplots_core::grid::PlotId;
use soulplots_core::settings::{AreaKind, RoadOffset};

use super::make;
use crate::{Asker, Command, PLOT, SoulPlots, access, begin};

arguments! {
    struct Input for SoulPlots {
        name: String = Required(Word),
    }
}

pub const COMMAND: Command = Command::new(
    &["area single", "world single"],
    "soulplots.area.single",
    |given, call| {
        let own = make::read_name(&Input::read(given)?.name)?;
        if let Some(later) = make::once_blocks_are_read(call) {
            return Ok(later);
        }
        let (seen, player) = (call.own(), call.player()?);
        let (world, [one, two]) = match seen.server.selection(player) {
            Some(Selection::Area {
                world,
                area: Area::Cuboid(corners),
            }) => (world, corners),
            Some(_) => return Err(Message::new("setup.single.no-box").into()),
            None => return Err(Message::new("setup.single.no-selection").into()),
        };
        let world = seen.server.loaded_world(&world);
        let world = world.ok_or_else(|| Message::new("setup.single.no-selection"))?;
        let sides = [one.x.abs_diff(two.x), one.z.abs_diff(two.z)].map(|side| side.saturating_add(1));
        let most = seen.settings.single_plots.max_size;
        if sides.iter().any(|side| *side > most) {
            let [x, z] = sides.map(Message::from);
            let what = Message::new("setup.single.too-large").arg(x).arg(z);
            return Err(what.arg(most).into());
        }
        let mut settings = seen.settings.area_defaults.clone();
        settings.generator.r#type = AreaKind::Single;
        (settings.generator.min, settings.generator.max) = (PlotId::new(1, 1), PlotId::new(1, 1));
        [settings.plot.size, settings.plot.depth] = sides;
        settings.road.offset = RoadOffset {
            x: one.x.min(two.x),
            z: one.z.min(two.z),
        };
        let [lowest, highest] = world.heights;
        (settings.world.min_gen_height, settings.world.max_gen_height) = (lowest, highest);
        // Something of the plot is below its floor, and players stand on it.
        let floor = one.y.min(two.y).min(highest - 1).max(lowest + 1);
        settings.plot.height = floor;
        (settings.wall.height, settings.road.height) = (floor, floor);
        let name = format!("{}:{own}", world.name);
        make::check(call.caller(), &name, &settings)?;
        Ok(Outcome::later(move |caller: Asker<'_>| {
            let (seen, by) = (caller.own(), begin::who(caller));
            seen.server.add_area(&name, &settings)?;
            seen.change(|view| {
                let (area, _) = view.find(&name).ok_or_else(access::no_area)?;
                let begun = view.note_ground(area, by);
                begun.map_err(|why| make::refused(&why))
            })?;
            let line = Message::new("setup.single.made").arg(make::click(&name));
            Ok(line.into())
        }))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("setup.single");
