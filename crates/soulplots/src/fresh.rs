//! What the generator cannot put into new chunks: blocks with data and beings of schematics. They
//! come when the chunk has just been made, before anybody sees it.

use std::sync::Arc;

use souledit_core::common::section::BlockEntity;
use souledit_core::common::state::{Fact, StateId};
use souledit_core::world::{WorldAccess as _, WorldError};
use souledit_world::{Arrivals, Buffers, LiveWorld};
use soulkit::pos::{BlockPos, ChunkPos};
use soulkit_protect_server::{Handlers, Wake};
use soulkit_server::sdk::abi::blocks::set_mode;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, Error, WorldHandle, abi, error, raw};
use soulplots_core::blank::Blank;
use soulplots_core::grid::Plan;

use crate::plugin::SoulPlots;

/// New chunks, as long as an area has something for them.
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
        let Some(blank) = plugin.grounds.of_world(world) else {
            return;
        };
        if let Err(e) = fill(plugin, ctx, (world, chunk), &blank) {
            error!(
                "the schematics' contents are missing in chunk {} {}: {e}",
                chunk.x, chunk.z
            );
        }
    })?;
    wake.rest(|_| false);
    Ok(wake)
}

fn fill(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    (world, chunk): (WorldHandle, ChunkPos),
    blank: &Blank,
) -> Result<()> {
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
    let tables = plugin.areas.files().tables()?;
    let with_data = tables.states.with_fact(Fact::BlockEntity);
    for section in &contents {
        for entity in &section.block_entities {
            let at = chunk.section(section.y).block(entity.block);
            put(ctx, world, at, section.blocks.get(entity.block), entity)?;
        }
    }
    let (mut buffers, arrivals) = (Buffers::default(), Arc::new(Arrivals::default()));
    let mut live = LiveWorld::new(ctx, world, with_data, &mut buffers, &arrivals)?;
    let mut added = live.add_entities(&beings).into_iter();
    added.try_for_each(|is_added| {
        let failed = |e: WorldError| Error::msg(e.to_string());
        is_added.map(drop).map_err(failed)
    })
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
