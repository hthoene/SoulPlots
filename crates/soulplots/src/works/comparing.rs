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
use soulplots_core::view::{Area, AreaNo};
use soulplots_core::work::{Likeness, Order};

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
    /// whose ground is the one of their settings are open for all works then. Of single plots it looks
    /// for the file with the ground from before.
    pub fn compare_ground(&self) {
        let view = self.areas().get();
        for (number, area) in view.loaded() {
            if area.is_single() {
                self.look_for_original(number, area);
                continue;
            }
            if !area.is_unsure || !area.is_open || !self.compared().insert(Arc::clone(&area.name)) {
                continue;
            }
            if let Err(e) = self.compare(number) {
                error!("the ground of {} is not compared: {e}", area.name);
            }
        }
    }

    /// Looks whether the ground a single plot had before is in its file, off the tick. If it never was
    /// and nobody has the plot yet, it is written down now.
    fn look_for_original(&self, number: AreaNo, area: &Area) {
        let view = self.areas().get();
        let work = area.locks.any().and_then(|work| view.works().get(work));
        let is_noting = work.is_some_and(|work| work.order == Order::Note);
        if !area.is_unsure || !area.is_open || is_noting {
            return;
        }
        let (this, name) = (self.clone(), Arc::clone(&area.name));
        let look = move || {
            let view = this.areas().get();
            let Some(area) = view.area(number).filter(|area| area.name == name) else {
                return;
            };
            let found = this.original(area);
            let is_there = matches!(found, Ok(Some(_)));
            let is_new = matches!(found, Ok(None)) && area.plots.is_empty();
            if is_there || is_new {
                let done: std::result::Result<_, Message> = this.areas().change(|view| {
                    if is_new {
                        let begun = view.note_ground(number, None);
                        return begun.map_err(|why| Message::text(format!("{why:?}")));
                    }
                    view.area_mut(number).ok_or(Closed)?.is_unsure = false;
                    Ok(())
                });
                if let Err(e) = done {
                    error!("the ground of {name} is not written down: {e:?}");
                }
                return;
            }
            let why = match found {
                Err(error) => Message::text(error.to_string()),
                Ok(_) => Message::new("setup.single.lost.other"),
            };
            let what = Message::new("setup.single.lost")
                .arg(this.originals().path(&name).display().to_string())
                .arg(why)
                .arg(format!("/plot import agree {name}"));
            this.log(settings::Areas::problem(&name, None, what));
        };
        if let Err(e) = scheduler::run_async(look) {
            error!("the ground of {} is not looked for: {e}", area.name);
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
            Message::new("import.ground.other").arg(name)
        };
        self.works.log(settings::Areas::problem(name, None, what));
    }
}
