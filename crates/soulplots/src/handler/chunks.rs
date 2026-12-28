//! How many blocks with contents and how many beings a chunk of an area holds: what
//! `chunk-processor` limits. Counted like the beings of a plot, see `caps`. Nothing of this is asked
//! while the setting is off.

use std::collections::HashMap;
use std::time::Duration;

use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::Action;
use soulkit_protect::catalog::{Catalog, Harm};
use soulkit_protect_server::Protects as _;
use soulkit_server::sdk::abi::BlockState;
use soulkit_server::sdk::abi::data::block_type_flag;
use soulkit_server::sdk::abi::entities::EntityInfo;
use soulkit_server::sdk::abi::events::{gameplay_action, spawn_reason};
use soulkit_server::sdk::event::{
    ActionEvent, BlockPlace, ChunkEntitiesEvent, EntitiesLoad, EntitySpawn, EntitySpawnEvent,
    Event as _, GameplayAction, PlayerBlockEvent,
};
use soulkit_server::sdk::scheduler;
use soulkit_server::sdk::{self, Ctx, Key, Owner, Result, Uuid, WorldHandle, error, info, raw};
use soulkit_server::worlds;
use soulplots_core::caps::is_counted;
use soulplots_core::decide::Why;
use soulplots_core::view::{PerChunk, WorldKey};

use super::caps::{HEIGHT, aabb, parts, put_up, tell};
use super::{Handlers, Lately, Topic};
use crate::plugin::SoulPlots;
use crate::rights::key;
use crate::roads::is_dear;

/// A count that leaves room holds so long.
const PERMITS: Duration = Duration::from_secs(30);
/// One that leaves none, for beings that come by themselves.
const REFUSES: Duration = Duration::from_secs(1);

/// A chunk by its place.
type Chunk = (WorldKey, [i32; 2]);

/// What was counted in chunks.
#[derive(Debug, Default)]
pub(super) struct Counts {
    blocks: Lately<Chunk, u32>,
    beings: Lately<Chunk, u32>,
}

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<BlockPlace>(Topic::Chunks, place)?;
    handlers.add::<EntitySpawn>(Topic::Chunks, appear)?;
    handlers.add::<GameplayAction>(Topic::Chunks, |plugin, ctx, event| match event.action() {
        gameplay_action::HANGING_PLACE | gameplay_action::ENTITY_PLACE => {
            put(plugin, ctx, event);
        }
        _ => {}
    })?;
    handlers.add::<EntitiesLoad>(Topic::Chunks, load)
}

/// The limits and the chunk, if the place is in an area.
fn limits(plugin: &SoulPlots, world: WorldHandle, at: BlockPos) -> Option<(PerChunk, Chunk)> {
    let view = plugin.rights.state.read();
    let limits = view.acting.chunks?;
    view.here(key(world), at)?;
    Some((limits, (key(world), [at.x >> 4, at.z >> 4])))
}

/// Whether there are as many as there may be: by a count that is not older than this if it says so.
fn is_full(
    known: &Lately<Chunk, u32>,
    chunk: Chunk,
    (most, age): (u32, Duration),
    count: impl FnOnce() -> u32,
) -> bool {
    if known.get(chunk, PERMITS).is_some_and(|count| count < most) {
        return false;
    }
    let count = known.get(chunk, age).unwrap_or_else(|| {
        let count = count();
        known.put(chunk, count);
        count
    });
    count >= most
}

fn place(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut PlayerBlockEvent<'_>) {
    if event.is_cancelled() || !has_data(plugin, event.state()) {
        return;
    }
    let (world, at) = (event.world(), event.pos());
    let at = BlockPos::new(at.x, at.y, at.z);
    let Some((limits, chunk)) = limits(plugin, world, at) else {
        return;
    };
    let known = &plugin.memory.chunks.blocks;
    let count = || blocks(plugin, ctx, world, chunk.1);
    if is_full(known, chunk, (limits.most_blocks, Duration::ZERO), count) {
        event.cancel();
        let why = Why::ChunkFull("chunk-processor.max-tiles");
        tell(
            plugin,
            ctx,
            (event.player(), Action::Place),
            (world, at),
            why,
        );
    } else {
        known.change(chunk, |count| *count += 1);
    }
}

fn appear(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut EntitySpawnEvent<'_>) {
    // It has been there before, as another being or in another world.
    if event.is_cancelled()
        || matches!(
            event.reason(),
            spawn_reason::CONVERSION | spawn_reason::DIMENSION_TRAVEL
        )
    {
        return;
    }
    let at = event.at();
    let there = (at.world, worlds::block(at.pos));
    if has_room(plugin, ctx, there, (event.entity(), event.kind()), REFUSES) == Some(false) {
        event.cancel();
    }
}

/// Things a player puts up are refused before they use up the item. When they appear, they are
/// asked for again and counted then.
fn put(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut ActionEvent<'_>) {
    if event.is_cancelled() {
        return;
    }
    let Some(there) = put_up(ctx, event) else {
        return;
    };
    let new = (event.entity(), event.kind());
    if has_room(plugin, ctx, there, new, Duration::ZERO) == Some(false) {
        event.cancel();
        let why = Why::ChunkFull("chunk-processor.max-entities");
        tell(plugin, ctx, (event.other(), Action::PlaceThing), there, why);
    }
}

/// Whether a new being has room there, which is counted at once; `None` if nothing limits it.
fn has_room(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    (world, at): (WorldHandle, BlockPos),
    (new, kind): (Uuid, u32),
    age: Duration,
) -> Option<bool> {
    let catalog = plugin.kept().catalog();
    if !is_counted(catalog.harm(kind)) {
        return None;
    }
    let (limits, chunk) = limits(plugin, world, at)?;
    let known = &plugin.memory.chunks.beings;
    // The server lists it already.
    let count = || {
        let beings = beings(ctx, &catalog, world, chunk.1);
        whole(
            beings
                .iter()
                .filter(|being| being.uuid.to_u128() != new.to_u128())
                .count(),
        )
    };
    let is_full = is_full(known, chunk, (limits.most_beings, age), count);
    if !is_full && !age.is_zero() {
        known.change(chunk, |count| *count += 1);
    }
    Some(!is_full)
}

/// When a chunk comes with more beings than it may hold, some go, as soon as the tick lets them.
fn load(plugin: &SoulPlots, _: &Ctx<'_>, event: &mut ChunkEntitiesEvent<'_>) {
    let chunk = [event.x(), event.z()];
    let (world, count) = (event.world(), whole(event.entities().len()));
    // The corners: an area inside of a world may begin or end within the chunk.
    let corners = [[0, 0], [15, 0], [0, 15], [15, 15]];
    let mut corners = corners.map(|[x, z]| BlockPos::new(chunk[0] * 16 + x, 64, chunk[1] * 16 + z));
    let Some((limits, _)) = corners.iter_mut().find_map(|at| limits(plugin, world, *at)) else {
        return;
    };
    if count <= limits.most_beings {
        return;
    }
    let rights = plugin.rights.clone();
    let thin = move |ctx: &Ctx<'_>| {
        let catalog = rights.kept.catalog();
        let state = rights.state.get();
        let mut found = beings(ctx, &catalog, world, chunk);
        let surplus = found.len().saturating_sub(limits.most_beings as usize);
        found.retain(|being| {
            let is_ours = state.here(key(world), worlds::block(being.pos)).is_some();
            is_ours && order(catalog.harm(being.kind)).is_some()
        });
        found.sort_by_key(|being| order(catalog.harm(being.kind)));
        let going = found.iter().filter(|being| {
            !is_dear(&rights, ctx, being.uuid) && ctx.entity(being.uuid).remove().is_ok()
        });
        let gone = going.take(surplus).count();
        if gone > 0 {
            let [x, z] = chunk;
            info!("chunk {x}, {z} had {surplus} beings too many: {gone} have been removed");
        }
        Ok(())
    };
    if let Err(error) = scheduler::run_on(Owner::World(world), 1, thin) {
        error!("a chunk keeps more beings than it may hold: {error}");
    }
}

/// Which beings go first; `None` for things somebody has put up, which all stay.
const fn order(harm: Harm) -> Option<u8> {
    Some(match harm {
        Harm::Shot => 0,
        Harm::Monster => 1,
        Harm::Animal => 2,
        Harm::Villager => 3,
        _ => return None,
    })
}

/// The beings and things in a chunk that count.
fn beings(
    ctx: &Ctx<'_>,
    catalog: &Catalog,
    world: WorldHandle,
    [x, z]: [i32; 2],
) -> Vec<EntityInfo> {
    let min = BlockPos::new(x * 16, HEIGHT[0], z * 16);
    let whole = BlockBox::new(min, BlockPos::new(min.x + 15, HEIGHT[1], min.z + 15));
    let mut beings = Vec::new();
    for part in parts(whole) {
        let found = ctx.world(world).entities_in(aabb(&part), Key::NONE);
        // The search also finds what only reaches into the box.
        beings.extend(found.unwrap_or_default().into_iter().filter(|being| {
            is_counted(catalog.harm(being.kind)) && part.contains(worlds::block(being.pos))
        }));
    }
    beings
}

/// How many blocks of a loaded chunk have contents or data of their own.
fn blocks(plugin: &SoulPlots, ctx: &Ctx<'_>, world: WorldHandle, [x, z]: [i32; 2]) -> u32 {
    let mut height = [0; 2];
    let is_known = raw::worlds::info(world, &mut |info| {
        height = [
            info.min_y,
            info.min_y.saturating_add_unsigned(info.height) - 1,
        ];
    });
    let corner = |by: i32, y: i32| sdk::BlockPos {
        x: x * 16 + by,
        y,
        z: z * 16 + by,
    };
    let all = sdk::BlockBox {
        min: corner(0, height[0]),
        max: corner(15, height[1]),
    };
    let states = is_known.and_then(|()| ctx.world(world).blocks(all));
    let mut known: HashMap<BlockState, bool> = HashMap::new();
    let mut last = (sdk::abi::block_state::NONE, false);
    let with_data = states.unwrap_or_default().into_iter().filter(|&state| {
        if state != last.0 {
            last = (
                state,
                *known
                    .entry(state)
                    .or_insert_with(|| has_data(plugin, state)),
            );
        }
        last.1
    });
    whole(with_data.count())
}

/// Whether a block has contents or data of its own.
fn has_data(plugin: &SoulPlots, state: BlockState) -> bool {
    if let Some(answer) = plugin.areas.files().has_data(state) {
        return answer;
    }
    let kind = sdk::BlockState(state).kind();
    let info = kind.and_then(|kind| raw::data::block_type(kind.raw()));
    info.is_ok_and(|info| info.flags & block_type_flag::BLOCK_ENTITY != 0)
}

fn whole(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
