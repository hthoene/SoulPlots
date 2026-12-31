//! The landscape the server itself generates: new chunks of a world that is one area get its roads and
//! plots.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use souledit_core::common::state::StateSet;
use soulkit::pos::ChunkPos;
use soulkit_protect::State;
use soulkit_server::sdk::abi::blocks::set_mode;
use soulkit_server::sdk::area::{AreaChunks, AreaOptions};
use soulkit_server::sdk::slots::GenChunkView;
use soulkit_server::sdk::{Ctx, Result, World, WorldHandle, abi, raw};
use soulplots_core::blank::Blank;
use soulplots_core::view::Terrain;

/// What new chunks of a world get.
pub struct Landscape {
    /// The name of its area.
    pub area: String,
    pub blank: Arc<State<Blank>>,
    pub terrain: Terrain,
    pub ores: StateSet,
}

/// Those of all worlds that were loaded since the start, by the ids of the worlds.
#[derive(Default)]
pub struct Landscapes(Mutex<BTreeMap<u128, Arc<Landscape>>>);

impl Landscapes {
    fn all(&self) -> MutexGuard<'_, BTreeMap<u128, Arc<Landscape>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set(&self, world: u128, landscape: Option<Landscape>) {
        let mut all = self.all();
        match landscape {
            Some(landscape) => drop(all.insert(world, Arc::new(landscape))),
            None => drop(all.remove(&world)),
        }
    }

    pub fn get(&self, world: u128) -> Option<Arc<Landscape>> {
        self.all().get(&world).cloned()
    }

    /// That of an area.
    pub fn of(&self, area: &str) -> Option<Arc<Landscape>> {
        let all = self.all();
        let mut all = all.values();
        all.find(|one| one.area.eq_ignore_ascii_case(area)).cloned()
    }
}

impl Landscape {
    /// Puts roads and plots into new chunks.
    pub fn settle(&self, chunks: &mut [GenChunkView<'_>]) {
        let blank = self.blank.get();
        for chunk in chunks {
            let (at, lowest) = (ChunkPos::new(chunk.x(), chunk.z()), chunk.min_y());
            let (blocks, biomes) = chunk.parts();
            blank.settle(at, lowest, (self.terrain, &self.ores), blocks);
            blank.settle_biomes(at, self.terrain, biomes);
        }
    }

    /// Takes away what the features of chunks beside a new one have put into it afterwards, such as
    /// the leaves of a tree over a road. Called before anybody sees the chunk.
    pub fn tidy(&self, ctx: &Ctx<'_>, world: WorldHandle, chunk: ChunkPos) -> Result<()> {
        let blank = self.blank.get();
        if blank.is_wild(chunk, self.terrain) {
            return Ok(());
        }
        let Some([low, high]) = heights(world) else {
            return Ok(());
        };
        let bounds = chunk.section(0).bounds();
        let area = abi::BlockBox {
            min: abi::BlockPos {
                x: bounds.min().x,
                y: low,
                z: bounds.min().z,
            },
            max: abi::BlockPos {
                x: bounds.max().x,
                y: high,
                z: bounds.max().z,
            },
        };
        let there = ctx.world(world).blocks(area)?;
        let there: Vec<u32> = there.into_iter().collect();
        let mut settled = there.clone();
        blank.settle(chunk, low, (self.terrain, &self.ores), &mut settled);
        // Without this a treasure whose chest has to go would lie on the road.
        let quietly = set_mode::NO_PHYSICS | set_mode::SKIP_BLOCK_ENTITY_DROPS;
        let layers = there
            .as_chunks::<256>()
            .0
            .iter()
            .zip(settled.as_chunks::<256>().0);
        for (y, (there, settled)) in (low..).zip(layers) {
            if there == settled {
                continue;
            }
            for (at, (_, state)) in there
                .iter()
                .zip(settled)
                .enumerate()
                .filter(|(_, (old, new))| old != new)
            {
                let along = |by: usize| i32::try_from(by).unwrap_or(0);
                let at = abi::BlockPos {
                    x: area.min.x + along(at % 16),
                    y,
                    z: area.min.z + along(at / 16),
                };
                raw::blocks::set(ctx, world, at, *state, quietly)?;
            }
        }
        Ok(())
    }
}

/// The lowest and the highest layer of a world; `None` if it is not loaded.
pub fn heights(world: WorldHandle) -> Option<[i32; 2]> {
    let mut heights = [0; 2];
    let read = World(world).info(|info| {
        heights = [info.min_y, info.min_y + info.height.cast_signed() - 1];
    });
    read.ok().map(|()| heights)
}

/// Whether the generator of a world works apart from it, so that ground can come back.
pub fn is_known(world: WorldHandle) -> bool {
    use soulkit_server::sdk::ErrorCode::{Unsupported, WorldUnsupported};

    let one = AreaChunks {
        x: 0,
        z: 0,
        width: 1,
        depth: 1,
    };
    let area = World(world).open_area(one, AreaOptions::new());
    !area.is_err_and(|error| matches!(error.code(), Unsupported | WorldUnsupported))
}

impl fmt::Debug for Landscapes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Landscapes").finish_non_exhaustive()
    }
}
