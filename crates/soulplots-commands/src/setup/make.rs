//! Making an area: whether it can be made, the question before, and what follows.

use std::sync::Arc;

use soulkit::command::confirm::Question;
use soulkit::command::run::{self, Call};
use soulkit::command::{Answer, Failure, Outcome};
use soulkit::message::Message;
use soulplots_core::blank::Blank;
use soulplots_core::grid::{Limits, PlotId};
use soulplots_core::settings::AreaSettings;
use soulplots_core::view::{AreaNo, Terrain, View};
use soulplots_core::work::WorkError;

use super::draft::{self, Draft};
use crate::arrive::{self, Goal, Trip};
use crate::{Asker, Seen, SoulPlots, access, begin, look};

/// Letters of a name at most, as Soulshale has it for worlds.
const LONGEST: usize = 64;

/// The settings that name blocks.
pub const NAMES_BLOCKS: [&str; 6] = [
    "plot.filling",
    "plot.floor",
    "wall.filling",
    "wall.block",
    "wall.block_claimed",
    "road.block",
];

/// A name for a world or for an area inside of one.
pub fn read_name(text: &str) -> Result<String, Message> {
    let is_fine = |letter: char| letter.is_ascii_alphanumeric() || "_-.".contains(letter);
    if text.is_empty()
        || text.len() > LONGEST
        || text.starts_with('.')
        || !text.chars().all(is_fine)
    {
        return Err(Message::new("setup.not-name").arg(LONGEST));
    }
    Ok(text.to_owned())
}

/// Something wrong with one setting, as a sentence.
pub fn wrong(key: &str, what: Message) -> Message {
    Message::new("setup.wrong-value").arg(key).arg(what)
}

/// Runs a command that names blocks once more off the tick if this server has had no area yet: its
/// blocks are read for the first one only, and that takes too long for a tick.
pub fn once_blocks_are_read(call: &Call<'_, SoulPlots>) -> Option<Outcome<SoulPlots>> {
    if call.own().server.tables().is_some() {
        return None;
    }
    let (command, line) = (call.command(), call.line().to_owned());
    Some(Outcome::later(move |caller: Asker<'_>| {
        let tables = caller.own().server.read_tables();
        tables.ok_or_else(|| Message::new("ground.no-names"))?;
        Ok(run::run(command, &line, caller))
    }))
}

/// The setting that describes no ground on this server, with the reason.
pub fn check_ground(
    caller: Asker<'_>,
    name: &str,
    settings: &AreaSettings,
) -> Result<(), (&'static str, Message)> {
    let tables = caller.own().server.tables();
    let tables = tables.ok_or_else(|| ("", Message::new("ground.no-names")))?;
    let blank = Blank::new(name, settings, &tables);
    blank.map(drop).map_err(|error| error.about())
}

/// Whether there can be an area with this name.
pub fn check(caller: Asker<'_>, name: &str, settings: &AreaSettings) -> Result<(), Message> {
    let server = &caller.own().server;
    check_ground(caller, name, settings).map_err(|(key, what)| wrong(key, what))?;
    if settings.is_natural() && !settings.is_partial() && !settings.is_augmented() {
        return Err(Message::new("setup.only-partial"));
    }
    if settings.is_augmented() && !server.makes_chunks() {
        return Err(Message::new("setup.no-landscapes"));
    }
    let inside = server.loaded_world(settings.world_of(name));
    if settings.is_partial() || (settings.is_augmented() && inside.is_some()) {
        let world = inside.ok_or_else(|| no_world(settings.world_of(name)))?;
        let needs_landscape = settings.is_augmented() || settings.is_natural();
        if needs_landscape && !settings.is_wild() && !server.has_landscape(world.key) {
            return Err(Message::new("setup.no-landscape").arg(world.name));
        }
        let [lowest, highest] = world.heights;
        let heights = &settings.world;
        if !settings.is_wild()
            && (heights.min_gen_height < lowest || heights.max_gen_height > highest)
        {
            let what = Message::new("setup.world-heights").arg(world.name);
            return Err(what.arg(lowest).arg(highest));
        }
        if settings.is_partial() && settings.extent().is_none() {
            return Err(Message::new("setup.no-plots"));
        }
    } else if inside.is_some() {
        return Err(Message::new("setup.world-there").arg(name));
    }
    server.areas().refusal(name, settings).map_or(Ok(()), Err)
}

/// Settings somebody has asked for, before others go over them: in a landscape that stays as it is,
/// clearing brings it back unless they say otherwise.
pub fn restoring(mut settings: AreaSettings) -> AreaSettings {
    settings.generator.restore_terrain = true;
    settings
}

/// The same once all is said: where it means nothing, or no landscape can come back, it is off.
pub fn settled(caller: Asker<'_>, name: &str, mut settings: AreaSettings) -> AreaSettings {
    let server = &caller.own().server;
    let world = server.loaded_world(settings.world_of(name));
    let can_restore = world.is_none_or(|world| server.has_landscape(world.key));
    settings.generator.restore_terrain &= settings.is_wild() && can_restore;
    settings
}

pub fn no_world(name: &str) -> Message {
    Message::new("setup.no-world").arg(name)
}

/// How many plots lie between two ids, both included.
pub fn count(limits: &Limits) -> u64 {
    let wide = |min: i32, max: i32| u64::from(max.abs_diff(min)) + 1;
    wide(limits.min.x, limits.max.x) * wide(limits.min.z, limits.max.z)
}

/// Asks before an area is laid into a world, whoever wants it: nothing brings back what is there.
pub fn sure(
    call: &Call<'_, SoulPlots>,
    name: &str,
    settings: &AreaSettings,
) -> Result<(), Failure> {
    question(call.own(), name, settings).map_or(Ok(()), |question| call.confirm(question))
}

/// That question; `None` for a whole world, in which nothing changes that is there.
pub fn question(seen: &Seen, name: &str, settings: &AreaSettings) -> Option<Question> {
    let (plan, grid) = (settings.extent()?, settings.grid().ok()?);
    let limits = grid.limits();
    let key = match settings.generator.terrain {
        Terrain::All if settings.generator.restore_terrain => "setup.sure-restored",
        Terrain::All => "setup.sure-wild",
        Terrain::Road => "setup.sure-road",
        _ => "setup.sure",
    };
    let what = Message::new(key)
        .arg(name)
        .arg(count(limits).to_string())
        .arg(limits.min.to_string())
        .arg(limits.max.to_string())
        .arg(place(plan.min))
        .arg(place(plan.max));
    Some(asked(seen, what, &format!("{name} {settings:?}")))
}

/// Asks a question whose answer counts only as long as `stamp` is the same.
pub fn ask(call: &Call<'_, SoulPlots>, what: Message, stamp: &str) -> Result<(), Failure> {
    call.confirm(asked(call.own(), what, stamp))
}

fn asked(seen: &Seen, what: Message, stamp: &str) -> Question {
    let seconds = seen.settings.confirmation.confirmation_timeout_seconds;
    Question::new(what, stamp).seconds(seconds)
}

/// A block in x and z.
pub fn place([x, z]: [i32; 2]) -> String {
    format!("{x}, {z}")
}

/// The name of an area that takes one there.
pub fn click(name: &str) -> Message {
    let explained = Message::new("setup.tp.help");
    look::runs(name, format!("/plot area tp {name}"), explained)
}

/// Makes the area and says so, off the tick: files are written, and a world has to come.
pub fn make(name: String, settings: AreaSettings) -> Outcome<SoulPlots> {
    Outcome::later(move |caller: Asker<'_>| made(caller, &name, &settings))
}

/// The same, where it is off the tick already.
pub fn made(caller: Asker<'_>, name: &str, settings: &AreaSettings) -> Answer<SoulPlots> {
    let (seen, by) = (caller.own(), begin::who(caller));
    let is_there = !settings.is_partial() && seen.server.loaded_world(name).is_some();
    seen.server.add_area(name, settings)?;
    if let Some(player) = by {
        draft::change(seen, player, |draft| *draft = Draft::default());
    }
    let shown = Message::from(name);
    if is_there {
        let key = if settings.is_wild() {
            "setup.made"
        } else {
            "setup.made-later"
        };
        return Ok(Message::new(key).arg(click(name)).into());
    }
    if !settings.is_partial() {
        if seen.server.loaded_world(name).is_none() {
            // It comes with the next ticks, which nobody can wait for in the sandbox.
            return Ok(Message::new("setup.made").arg(click(name)).into());
        }
        let line = Message::new("setup.made").arg(shown.clone());
        let trip = by.map(|player| Trip {
            player,
            to: Goal::Spawn { world: name.into() },
            line: Message::new("setup.arrived").arg(shown),
            delay: 0,
        });
        return Ok(begin::answer(line, trip.into_iter().collect()));
    }
    let is_road = settings.generator.terrain == Terrain::Road;
    let key = if settings.is_wild() || (is_road && settings.road.width == 0) {
        "setup.made"
    } else {
        seen.change(|view| {
            let (area, _) = view.find(name).ok_or_else(access::no_area)?;
            let begun = if is_road {
                view.lay_roads(area, by).map(drop)
            } else {
                view.make_ground(area, by).map(drop)
            };
            begun.map_err(|why| refused(&why))
        })?;
        if is_road {
            "setup.made-roads"
        } else {
            "setup.made-ground"
        }
    };
    Ok(Message::new(key).arg(click(name)).into())
}

/// Why the ground of a whole area cannot be made.
pub fn refused(why: &WorkError) -> Message {
    Message::new(match why {
        WorkError::Busy(_) => "setup.busy",
        WorkError::Wild => "access.wild",
        // Only of a single plot.
        WorkError::Unsure => "ground.unnoted",
        // Those of plots cannot come up here.
        WorkError::Closed
        | WorkError::Change(_)
        | WorkError::Merged
        | WorkError::Unlike
        | WorkError::Inside => "access.closed",
    })
}

/// Takes somebody to an area: to where one appears in its world, or for one inside of a world to
/// the road at the plot in its middle.
pub fn way(view: &View, area: AreaNo) -> Option<Goal> {
    let area = view.area(area)?;
    let world = Arc::clone(&area.world);
    let limits = area.plots.grid().limits();
    if area.plots.grid().extent().is_none() {
        return Some(Goal::Spawn { world });
    }
    let id = PlotId::new(
        limits.min.x.midpoint(limits.max.x),
        limits.min.z.midpoint(limits.max.z),
    );
    if area.plots.grid().road() == 0 {
        return Some(arrive::middle(area, id));
    }
    Some(arrive::outside(area, id))
}
