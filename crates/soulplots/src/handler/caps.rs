//! How many beings a plot holds. They are counted when one more wants to come, again before one is
//! refused, and in between only added to: so a farm at its limit costs one count per second, and
//! beings that die or walk in are noticed.

use std::time::Duration;

use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::catalog::{Catalog, Harm};
use soulkit_protect::{Action, Case, Subject, What};
use soulkit_protect_server::{Protects as _, Refusal, refuse};
use soulkit_server::sdk::abi::Aabb;
use soulkit_server::sdk::abi::events::{gameplay_action, spawn_reason};
use soulkit_server::sdk::event::{
    ActionEvent, EntitySpawn, EntitySpawnEvent, Event as _, GameplayAction,
};
use soulkit_server::sdk::{Ctx, Key, Result, Uuid, Vec3, WorldHandle};
use soulkit_server::worlds;
use soulplots_core::caps::{Beings, Caps};
use soulplots_core::decide::Why;
use soulplots_core::grid::PlotId;
use soulplots_core::plot::{Lot, Plot};
use soulplots_core::set::Place;
use soulplots_core::view::{Here, View};

use super::{Handlers, Topic};
use crate::plugin::SoulPlots;
use crate::rights::key;

/// A count that leaves room holds so long.
const PERMITS: Duration = Duration::from_secs(30);
/// One that leaves none, for beings that come by themselves.
const REFUSES: Duration = Duration::from_secs(1);
/// The server searches boxes up to twice this length.
const SIDE: i32 = 1024;
/// Where the game can have blocks at all.
pub(super) const HEIGHT: [i32; 2] = [-2032, 2031];

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<EntitySpawn>(Topic::Caps, appear)?;
    handlers.add::<GameplayAction>(Topic::Caps, |plugin, ctx, event| match event.action() {
        gameplay_action::HANGING_PLACE | gameplay_action::ENTITY_PLACE => {
            place(plugin, ctx, event);
        }
        _ => {}
    })
}

fn appear(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut EntitySpawnEvent<'_>) {
    // It has been there before, as another being or in another world.
    if matches!(
        event.reason(),
        spawn_reason::CONVERSION | spawn_reason::DIMENSION_TRAVEL
    ) {
        return;
    }
    let (at, harm) = (event.at(), plugin.kept().catalog().harm(event.kind()));
    let at = (at.world, worlds::block(at.pos));
    let new = event.entity();
    if full(plugin, ctx, at, (new, harm), REFUSES).is_some() {
        event.cancel();
        return;
    }
    let view = plugin.rights.state.read();
    if let Some(here) = view.here(key(at.0), at.1) {
        plugin.memory.beings.change(here, |beings| beings.add(harm));
    }
}

/// Where something a player puts up will stand; `None` if the player is gone.
pub(super) fn put_up(ctx: &Ctx<'_>, event: &ActionEvent<'_>) -> Option<(WorldHandle, BlockPos)> {
    let from = ctx.entity(event.other()).location().ok()?;
    let at = event.pos();
    let side = match event.cause() {
        2 => [0, 0, -1],
        3 => [0, 0, 1],
        4 => [-1, 0, 0],
        5 => [1, 0, 0],
        _ => [0; 3],
    };
    Some((from.world, BlockPos::new(at.x, at.y, at.z).offset(side)))
}

/// Tells a player that there is no room for what they put up or place.
pub(super) fn tell(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    (player, action): (Uuid, Action),
    (world, at): (WorldHandle, BlockPos),
    why: Why,
) {
    let mut case = Case::new(action, What::Nothing);
    case.subject = Subject::Player(player.to_u128());
    let refusal = Refusal {
        world,
        case: &case,
        places: &[at],
        why,
    };
    refuse::report(plugin, ctx, &refusal);
}

/// Things a player puts up are refused before they use up the item.
fn place(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut ActionEvent<'_>) {
    let Some(there) = put_up(ctx, event) else {
        return;
    };
    let harm = plugin.kept().catalog().harm(event.kind());
    let new = (event.entity(), harm);
    if let Some(why) = full(plugin, ctx, there, new, Duration::ZERO) {
        event.cancel();
        tell(plugin, ctx, (event.other(), Action::PlaceThing), there, why);
    }
}

/// Why a plot has no room for a new being (nil if there is none yet); `None` if it has. It is
/// refused only after a count that is not older than this.
pub fn full(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    (world, at): (WorldHandle, BlockPos),
    (new, harm): (Uuid, Harm),
    age: Duration,
) -> Option<Why> {
    let (view, here, caps) = {
        let view = plugin.rights.state.read();
        let here = view.here(key(world), at)?;
        let caps = Caps::of(&view, here, harm)?;
        (plugin.rights.state.get(), here, caps)
    };
    if here.place == Place::Road {
        return None;
    }
    let known = &plugin.memory.beings;
    if let Some(beings) = known.get(here, PERMITS)
        && caps.full(&beings).is_none()
    {
        return None;
    }
    let beings = known.get(here, age).unwrap_or_else(|| {
        let beings = count(&plugin.kept().catalog(), &view, ctx, (world, here), new);
        known.put(here, beings);
        beings
    });
    caps.full(&beings).map(Why::Full)
}

/// Counts what is in the loaded chunks of a plot, its former road included. Nothing for a road.
/// The server lists a being already while it asks whether it may come: `but` is left out.
pub fn count(
    catalog: &Catalog,
    view: &View,
    ctx: &Ctx<'_>,
    (world, here): (WorldHandle, Here),
    but: Uuid,
) -> Beings {
    let mut beings = Beings::default();
    let Some(area) = view.area(here.area) else {
        return beings;
    };
    let ids: Vec<PlotId> = match here.place {
        Place::Plot(plot) => {
            let lots = area.plots.get(plot).map(Plot::lots);
            lots.unwrap_or_default().iter().map(Lot::id).collect()
        }
        Place::Unowned(id) => vec![id],
        Place::Road | Place::Outside => return beings,
    };
    for id in ids {
        let cell = area
            .plots
            .grid()
            .whole_cell(id)
            .between(HEIGHT[0], HEIGHT[1]);
        for part in parts(cell) {
            let found = ctx.world(world).entities_in(aabb(&part), Key::NONE);
            for being in found.unwrap_or_default() {
                let at = worlds::block(being.pos);
                // The search also finds what only reaches into the box.
                if being.uuid.to_u128() != but.to_u128()
                    && part.contains(at)
                    && view.here(key(world), at) == Some(here)
                {
                    beings.add(catalog.harm(being.kind));
                }
            }
        }
    }
    beings
}

/// Boxes the server can search, which together make up the whole.
pub(super) fn parts(whole: BlockBox) -> impl Iterator<Item = BlockBox> {
    let (min, max) = (whole.min(), whole.max());
    let steps = |low: i32, high: i32| {
        (low..=high)
            .step_by(SIDE as usize)
            .map(move |from| (from, high.min(from.saturating_add(SIDE - 1))))
    };
    steps(min.x, max.x).flat_map(move |x| {
        steps(min.z, max.z).flat_map(move |z| {
            steps(min.y, max.y).map(move |y| {
                BlockBox::new(BlockPos::new(x.0, y.0, z.0), BlockPos::new(x.1, y.1, z.1))
            })
        })
    })
}

pub(super) fn aabb(blocks: &BlockBox) -> Aabb {
    let corner = |at: BlockPos, more: f64| Vec3 {
        x: f64::from(at.x) + more,
        y: f64::from(at.y) + more,
        z: f64::from(at.z) + more,
    };
    Aabb {
        min: corner(blocks.min(), 0.0),
        max: corner(blocks.max(), 1.0),
    }
}
