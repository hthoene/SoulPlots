//! What the generator cannot put into new chunks: blocks with data and beings of schematics. In a
//! landscape what has grown over from other chunks goes as well. They
//! come when the chunk has just been made, before anybody sees it.

use souledit_core::common::nbt::{NbtError, Tag};
use souledit_core::common::section::BlockEntity;
use souledit_core::common::state::StateId;
use souledit_core::world::Entity;
use soulkit::pos::{BlockPos, ChunkPos};
use soulkit_protect_server::{Handlers, Wake};
use soulkit_server::sdk::abi::Uuid;
use soulkit_server::sdk::abi::blocks::set_mode;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, Error, ErrorCode, WorldHandle, abi, error, raw};
use soulplots_core::blank::{BEING, Blank};
use soulplots_core::grid::Plan;

use crate::plugin::SoulPlots;

/// New chunks, as long as an area has something to do in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewChunks;

/// Registers the handler, which rests until [`Grounds`](crate::generator::Grounds) wakes it.
pub fn register(load: &mut Load<SoulPlots, Concurrent>) -> Result<Wake<NewChunks>> {
    let mut wake = Wake::default();
    let mut handlers = Handlers::new(load, &mut wake);
    handlers.add::<event::ChunkLoad>(NewChunks, |plugin, ctx, event| {
        if !event.generated() {
            return;
        }
        let (world, chunk) = (event.world(), ChunkPos::new(event.x(), event.z()));
        let landscape = plugin.grounds.landscape_of(world);
        if let Some(landscape) = &landscape
            && let Err(e) = landscape.tidy(ctx, world, chunk)
        {
            error!(
                "the roads of the new chunk {} {} are not cleared of what grew into them: {e}",
                chunk.x, chunk.z
            );
        }
        let blank = landscape.map(|landscape| landscape.blank.get());
        let Some(blank) = blank.or_else(|| plugin.grounds.of_world(world)) else {
            return;
        };
        if let Err(e) = fill(ctx, (world, chunk), &blank) {
            error!(
                "the schematics' contents are missing in chunk {} {}: {e}",
                chunk.x, chunk.z
            );
        }
    })?;
    wake.rest(|_| false);
    Ok(wake)
}

fn fill(ctx: &Ctx<'_>, (world, chunk): (WorldHandle, ChunkPos), blank: &Blank) -> Result<()> {
    let contents = blank.contents(chunk);
    let low = chunk.section(0).bounds();
    let here = Plan {
        min: [low.min().x, low.min().z],
        max: [low.max().x, low.max().z],
    };
    let beings = blank.beings(&here, |at| at.section().chunk() == chunk);
    if contents.is_empty() && beings.is_empty() {
        return Ok(());
    }
    for section in &contents {
        for entity in &section.block_entities {
            let at = chunk.section(section.y).block(entity.block);
            put(ctx, world, at, section.blocks.get(entity.block), entity)?;
        }
    }
    // One that fails does not keep the others away.
    let added = beings.iter().map(|being| add(ctx, world, being));
    added.fold(Ok(()), Result::and)
}

/// One by one: lists of entities want the whole world, and this event has only the region.
fn add(ctx: &Ctx<'_>, world: WorldHandle, being: &Entity) -> Result<()> {
    let uuid = Uuid::from_u128(being.uuid);
    match raw::entities::kind(ctx, uuid) {
        Err(e) if e.code() == ErrorCode::NotFound => {}
        is_there => return is_there.map(drop),
    }
    let wrong = |e: NbtError| Error::msg(e.to_string());
    let mut data = being.data.decode(BEING).map_err(wrong)?;
    let Some(Tag::String(kind)) = data.remove("id") else {
        return Err(Error::msg("a being without a type"));
    };
    let parts = being.uuid.to_be_bytes();
    let (parts, _) = parts.as_chunks();
    let id = parts.iter().map(|part| i32::from_be_bytes(*part));
    data.insert("UUID", Tag::IntArray(id.collect()));
    let [x, y, z] = being.pos;
    let at = abi::Vec3 { x, y, z };
    let world = ctx.world(world);
    world.spawn(Key::of(&kind)?, at, 0.0, 0.0, &data.to_string())?;
    Ok(())
}

/// Block by block: the server takes no whole sections in this event.
fn put(
    ctx: &Ctx<'_>,
    world: WorldHandle,
    at: BlockPos,
    state: StateId,
    entity: &BlockEntity,
) -> Result<()> {
    let at = abi::BlockPos {
        x: at.x,
        y: at.y,
        z: at.z,
    };
    let state = u32::from(state.get());
    raw::blocks::set(ctx, world, at, state, set_mode::NO_PHYSICS)?;
    // A compound without a name.
    let mut data = vec![10, 0, 0];
    data.extend(entity.data.as_bytes());
    raw::blocks::merge_entity_nbt_bytes(ctx, world, at, &data)
}
