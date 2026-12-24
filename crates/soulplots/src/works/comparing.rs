//! Comparing the ground of areas that were taken over, before a work puts anything back there.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use souledit_core::common::state::StateId;
use soulkit::message::{Message, Tone};
use soulkit::pos::ChunkPos;
use soulkit_server::sdk::{Ctx, Error, Result, World, WorldHandle, error, scheduler};
use soulkit_server::worlds;

use soulplots_core::import::Staged;
use soulplots_core::settings;
use soulplots_core::store::Closed;
use soulplots_core::view::AreaNo;
use soulplots_core::work::Likeness;

use super::Works;

/// An area that is being compared.
struct Comparing {
    works: Works,
    area: AreaNo,
    name: Arc<str>,
    likeness: Likeness,
    /// Chunks that have not come yet.
    left: AtomicUsize,
}

impl Works {
    /// Looks at the areas of all loaded worlds nobody has compared yet, as their chunks come. Those
    /// whose ground is the one of their settings are open for all works then.
    pub fn compare_ground(&self) {
        let view = self.areas().get();
        for (number, area) in view.loaded() {
            if !area.is_unsure || !area.is_open || !self.compared().insert(Arc::clone(&area.name)) {
                continue;
            }
            if let Err(e) = self.compare(number) {
                error!("the ground of {} is not compared: {e}", area.name);
            }
        }
    }

    fn compare(&self, number: AreaNo) -> Result<()> {
        let view = self.areas().get();
        let gone = || Error::msg("the area is gone");
        let area = view.area(number).ok_or_else(gone)?;
        let world = view.world_of(number).ok_or_else(gone)?;
        let world = WorldHandle {
            index: world.index,
            generation: world.generation,
        };
        let likeness = Likeness::new(area, self.blank(area)?);
        let chunks = likeness.chunks().to_vec();
        let comparing = Arc::new(Comparing {
            works: self.clone(),
            area: number,
            name: Arc::clone(&area.name),
            likeness,
            left: AtomicUsize::new(chunks.len()),
        });
        for chunk in chunks {
            let this = Arc::clone(&comparing);
            let look = move |ctx: &Ctx<'_>| this.look(ctx, world, chunk);
            // New chunks fit in any case, so none are made for it.
            World(world).request_chunk(chunk.x, chunk.z, false, look)?;
        }
        Ok(())
    }
}

impl Comparing {
    /// The chunk is there, or cannot come.
    fn look(self: Arc<Self>, ctx: &Ctx<'_>, world: WorldHandle, chunk: ChunkPos) -> Result<()> {
        let place = ctx.world(world);
        if place.is_chunk_loaded(chunk.x, chunk.z)? {
            self.likeness.look(chunk, |at| {
                let state = place.block(worlds::sdk_block(at)).ok()?;
                StateId::new(state.0)
            });
        }
        if self.left.fetch_sub(1, Ordering::AcqRel) == 1 {
            scheduler::run_async(move || self.settle())?;
        }
        Ok(())
    }

    /// All chunks are compared.
    fn settle(&self) {
        let (areas, name) = (self.works.areas(), &*self.name);
        let what = if self.likeness.is_alike() {
            let folder = areas.files().folder("");
            if let Err(e) = Staged::of(&folder).check_off(name) {
                error!("{name} is compared again at the next start: {e}");
            }
            let opened: std::result::Result<_, Closed> = areas.change(|view| {
                view.area_mut(self.area).ok_or(Closed)?.is_unsure = false;
                Ok(())
            });
            if opened.is_err() {
                return;
            }
            Message::new("import.ground.alike").tone(Tone::Quiet)
        } else {
            Message::new("import.ground.other").arg(format!("/plot import agree {name}"))
        };
        self.works.log(settings::Areas::problem(name, None, what));
    }
}
