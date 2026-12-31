//! Which parts of a world exist.

use std::collections::BTreeSet;
use std::sync::mpsc::sync_channel;
use std::time::Duration;

use soulkit_server::sdk::abi::trim::trim_folder;
use soulkit_server::sdk::{Ctx, Error, Owner, Result, World, WorldHandle, raw, scheduler};
use soulplots_core::grid::Plan;

/// Nobody waits longer for an answer.
const PATIENCE: Duration = Duration::from_secs(10);
/// Blocks and chunks of a region in x and z.
const BLOCKS: i32 = 512;
const CHUNKS: i32 = 32;

/// Where a world has its regions, seen from the server's folder.
#[allow(unsafe_code, reason = "the SDK has no safe call for it")]
pub fn folder(world: World) -> Result<String> {
    let mut folder = String::new();
    world.info(|info| {
        // SAFETY: the server's texts are valid until this returns.
        let name = unsafe { info.dimension_dir.to_str() };
        name.unwrap_or_default().clone_into(&mut folder);
    })?;
    Ok(folder)
}

/// The regions of a world with chunks, on the disk or only in the memory. Waits for the world, so
/// never within a tick.
pub fn of(world: WorldHandle) -> Result<Vec<Plan>> {
    let (answer, waits) = sync_channel(1);
    scheduler::run_on(Owner::World(world), 0, move |ctx| {
        // Nobody may be waiting any more.
        let _ = answer.try_send(loaded(ctx, world)?);
        Ok(())
    })?;
    let found = waits.recv_timeout(PATIENCE);
    let found = found.map_err(|_| Error::msg("the world does not answer"))?;
    with_saved(world, found)
}

/// The same without a wait: `then` gets them, off the tick.
pub fn look(
    world: WorldHandle,
    then: impl FnOnce(Result<Vec<Plan>>) + Send + 'static,
) -> Result<()> {
    let ask = move |ctx: &Ctx<'_>| {
        let found = loaded(ctx, world)?;
        scheduler::run_concurrent(move || then(with_saved(world, found))).map(drop)
    };
    scheduler::run_on(Owner::World(world), 0, ask).map(drop)
}

/// The regions with chunks in the memory.
fn loaded(ctx: &Ctx<'_>, world: WorldHandle) -> Result<BTreeSet<[i32; 2]>> {
    let mut found = BTreeSet::new();
    raw::chunks::loaded(ctx, world, &mut |chunk| {
        let [x, z] = crate::works::unpack(*chunk);
        found.insert([x.div_euclid(CHUNKS), z.div_euclid(CHUNKS)]);
    })?;
    Ok(found)
}

/// Adds those on the disk.
fn with_saved(world: WorldHandle, mut found: BTreeSet<[i32; 2]>) -> Result<Vec<Plan>> {
    raw::trim::regions(world, trim_folder::REGION, &mut |region| {
        found.insert([region.x, region.z]);
    })?;
    let part = |[x, z]: [i32; 2]| {
        let min = [x, z].map(|at| at.saturating_mul(BLOCKS));
        Plan {
            min,
            max: min.map(|at| at.saturating_add(BLOCKS - 1)),
        }
    };
    Ok(found.into_iter().map(part).collect())
}
