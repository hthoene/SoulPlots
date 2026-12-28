//! `/plot area create`: an area from one line, and for one inside of a world from two corners.

use soulkit::arguments;
use soulkit::command::kind::{Kind, Rest};
use soulkit::command::run::{Answer, Call};
use soulkit::command::{Caller, Fault, Offers, Optional};
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulkit::selection::{Area, Selection};
use soulplots_core::grid::{GridError, PlotId};
use soulplots_core::settings::{AreaKind, AreaSettings, RoadOffset, TERRAIN};

use super::draft::{self, Corners};
use super::make;
use crate::{Command, PLOT, SoulPlots};

/// The keys, each with the settings it changes.
const KEYS: [(&str, &[&str]); 10] = [
    ("size", &["plot.size"]),
    ("gap", &["road.width"]),
    ("height", &["plot.height", "wall.height", "road.height"]),
    ("type", &["generator.type"]),
    ("terrain", &["generator.terrain"]),
    ("restore", &["generator.restore_terrain"]),
    ("main", &["plot.filling"]),
    ("floor", &["plot.floor"]),
    ("wall", &["wall.filling"]),
    ("border", &["wall.block"]),
];

/// Everything behind the command.
#[derive(Debug)]
struct Wanted;

impl Kind<SoulPlots> for Wanted {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, _: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let start = offers.typed.rfind(' ').map_or(0, |space| space + 1);
        offers.from(start);
        if start == 0 {
            for word in ["pos1", "pos2", "selection"] {
                offers.add(word);
            }
        }
        for (key, _) in KEYS {
            offers.add(&format!("{key}="));
        }
    }

    fn explain(&self) -> Message {
        Message::new("setup.kind.wanted")
    }

    fn rest(&self) -> Rest {
        Rest::All
    }
}

arguments! {
    struct Input for SoulPlots {
        wanted: Option<String> = Optional(Wanted),
    }
}

pub const COMMAND: Command = Command::new(
    &["area create", "world create"],
    "soulplots.area.create",
    |given, call| {
        let wanted = Input::read(given)?.wanted.unwrap_or_default();
        if let Some(later) = make::once_blocks_are_read(call) {
            return Ok(later);
        }
        let words: Vec<&str> = wanted.split_whitespace().collect();
        match words[..] {
            [] => Err(Message::new("setup.create.how").into()),
            ["pos1"] => first(call),
            ["pos2"] => second(call),
            ["selection"] => selected(call),
            _ => begin(call, &words),
        }
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("setup.create");

fn begin(call: &Call<'_, SoulPlots>, words: &[&str]) -> Answer<SoulPlots> {
    let (seen, caller) = (call.own(), call.caller());
    let (name, words) = match words {
        [name, rest @ ..] if !name.contains('=') => (Some(*name), rest),
        _ => (None, words),
    };
    let mut settings = make::restoring(seen.settings.area_defaults.clone());
    if name.is_some_and(|name| name.contains(':')) {
        settings.generator.r#type = AreaKind::Partial;
    }
    for word in words {
        settings = set(&settings, word)?;
    }
    if !settings.is_partial() {
        let name = make::read_name(name.ok_or_else(|| Message::new("setup.create.how"))?)?;
        // A world has several names, and its areas have to agree on one.
        let world = seen.server.loaded_world(&name);
        let world = world.filter(|_| settings.is_augmented());
        let name = world.map_or(name, |world| world.name);
        let settings = make::settled(caller, &name, settings);
        make::check(caller, &name, &settings)?;
        return Ok(make::make(name, settings));
    }
    let player = call.player()?;
    let (world, id) = match name {
        Some(name) => name
            .rsplit_once(':')
            .map_or((name, None), |(world, id)| (world, Some(id))),
        None => ("", None),
    };
    let world = if world.is_empty() {
        call.world(None)?
    } else {
        world.to_owned()
    };
    let found = seen.server.loaded_world(&world);
    let found = found.ok_or_else(|| make::no_world(&world))?;
    let name = match id {
        Some(id) => format!("{}:{}", found.name, make::read_name(id)?),
        None => found.name,
    };
    make::check_ground(caller, &name, &settings).map_err(|(key, what)| make::wrong(key, what))?;
    let settings = make::settled(caller, &name, settings);
    if seen.server.areas().get(&name).is_some() {
        return Err(Message::new("setup.name-taken").arg(name).into());
    }
    let corners = Corners {
        name: name.clone(),
        settings,
        first: None,
    };
    draft::change(seen, player, |draft| draft.corners = Some(corners.clone()));
    let mut lines = vec![
        Message::new("setup.create.corners")
            .arg(name),
    ];
    if seen.server.selection(player).is_some() {
        lines.push(Message::new("setup.create.selection"));
    }
    Ok(lines.into())
}

/// One of the words with a `=`.
fn set(settings: &AreaSettings, word: &str) -> Result<AreaSettings, Message> {
    let (key, value) = word.split_once('=').unwrap_or((word, ""));
    let known = KEYS.iter().find(|(own, _)| own.eq_ignore_ascii_case(key));
    let Some((name, keys)) = known else {
        let all = Message::listed(KEYS.map(|(key, _)| Message::text(key)));
        let what = Message::new("setup.create.unknown").arg(key);
        return Err(what.arg(all));
    };
    let value = match *name {
        "type" => AreaKind::NAMES
            .parse_numbered(value)
            .map(|kind| AreaKind::NAMES.of(kind)),
        "terrain" => TERRAIN
            .parse_numbered(value)
            .map(|terrain| TERRAIN.of(terrain)),
        _ => Ok(value),
    };
    let wrong = |what| make::wrong(name, what);
    let value = value.map_err(wrong)?;
    keys.iter().try_fold(settings.clone(), |settings, key| {
        settings.with(key, value).map_err(wrong)
    })
}

/// The area whose corners are to be chosen, and where the player stands in its world.
fn standing(call: &Call<'_, SoulPlots>) -> Result<(Corners, BlockPos), Message> {
    let corners = waiting(call)?;
    let server = &call.own().server;
    let here = server.world(&call.world(None)?);
    let world = server.loaded_world(corners.settings.world_of(&corners.name));
    if here.is_none() || here != world.map(|world| world.key) {
        let world = corners.settings.world_of(&corners.name).to_owned();
        return Err(Message::new("setup.create.other-world").arg(world));
    }
    Ok((corners, call.position()?))
}

fn waiting(call: &Call<'_, SoulPlots>) -> Result<Corners, Message> {
    let corners = draft::get(call.own(), call.player()?).corners;
    corners.ok_or_else(|| Message::new("setup.create.first-area"))
}

fn first(call: &Call<'_, SoulPlots>) -> Answer<SoulPlots> {
    let (_, at) = standing(call)?;
    draft::change(call.own(), call.player()?, |draft| {
        if let Some(corners) = &mut draft.corners {
            corners.first = Some(at);
        }
    });
    Ok(Message::new("setup.create.first")
        .arg(make::place([at.x, at.z]))
        .into())
}

fn second(call: &Call<'_, SoulPlots>) -> Answer<SoulPlots> {
    let (corners, at) = standing(call)?;
    let first = corners.first;
    let first = first.ok_or_else(|| Message::new("setup.create.no-first"))?;
    between(call, corners, [first, at])
}

/// The corners of what the player has selected with SoulEdit.
fn selected(call: &Call<'_, SoulPlots>) -> Answer<SoulPlots> {
    let corners = waiting(call)?;
    let server = &call.own().server;
    let selection = server.selection(call.player()?);
    let Some(Selection::Area {
        world,
        area: Area::Cuboid(places),
    }) = selection
    else {
        return Err(Message::new("setup.create.no-selection").into());
    };
    let own = server.loaded_world(corners.settings.world_of(&corners.name));
    if own.map(|world| world.key) != server.world(&world) {
        return Err(Message::new("setup.create.no-selection").into());
    }
    between(call, corners, places)
}

/// The area from one corner to the other: plot 1;1 begins at the lowest one, and the highest one lies
/// in the last plot or beside it.
fn between(
    call: &Call<'_, SoulPlots>,
    corners: Corners,
    places: [BlockPos; 2],
) -> Answer<SoulPlots> {
    let Corners { name, mut settings, .. } = corners;
    let grid = settings.grid();
    let grid = grid.map_err(|_: GridError| Message::new("setup.no-plots"))?;
    let [one, two] = places.map(|at| [at.x, at.z]);
    let along = |axis: usize| {
        let (low, high) = (one[axis].min(two[axis]), one[axis].max(two[axis]));
        // The road before the first plot begins a bit earlier.
        let offset = low.saturating_sub(grid.road() - grid.road() / 2);
        (offset, high.saturating_sub(offset) / grid.cell()[axis] + 1)
    };
    let ((x, last_x), (z, last_z)) = (along(0), along(1));
    settings.road.offset = RoadOffset { x, z };
    settings.generator.min = PlotId::new(1, 1);
    settings.generator.max = PlotId::new(last_x, last_z);
    make::check(call.caller(), &name, &settings)?;
    make::sure(call, &name, &settings)?;
    Ok(make::make(name, settings))
}
