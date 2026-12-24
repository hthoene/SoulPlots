//! The areas as they are now, and the worlds they lie in.

use std::sync::Arc;

use soulkit_protect::State;
use soulkit_server::sdk::{Result, World, WorldHandle, scheduler};
use soulplots_commands::Saved;
use soulplots_core::view::View;

use crate::needs::Handlers;
use crate::rights::key;

/// The state of all areas. Whoever claims, sets a flag or reads files changes it here, and the
/// handlers follow. Copies share it.
#[derive(Clone, Debug)]
pub struct Areas {
    state: Arc<State<View>>,
    handlers: Arc<Handlers>,
}

impl Areas {
    /// The handlers follow this state from now on.
    pub fn new(state: Arc<State<View>>, handlers: Handlers) -> Self {
        Self {
            state,
            handlers: Arc::new(handlers),
        }
    }

    /// Changes a copy of the newest state, which then counts. An error changes nothing. `edit` must
    /// not call the server. A new area in a loaded world counts from [`Self::loaded`] on.
    pub fn change<R, E>(
        &self,
        edit: impl FnOnce(&mut View) -> std::result::Result<R, E>,
    ) -> std::result::Result<R, E> {
        self.state.change(&*self.handlers, |view| {
            let mut next = view.clone();
            let result = edit(&mut next)?;
            Ok((next, result))
        })
    }

    /// Runs something off the tick with the newest state once all changes up to now are saved.
    pub fn saved(&self, then: Saved) {
        let state = Arc::clone(&self.state);
        // Fails only while the plugin ends.
        let _ = scheduler::run_async(move || then(&state.get()));
    }

    /// Finds the areas of all worlds that are loaded. Belongs into `enable`, when the areas are
    /// known.
    pub fn enable(&self) -> Result<()> {
        for world in World::all()? {
            self.loaded(world.0);
        }
        Ok(())
    }

    /// The areas of this world count from now on.
    pub fn loaded(&self, world: WorldHandle) {
        let view = self.state.get();
        let is_it =
            |name: &&Arc<str>| World::find(name).is_ok_and(|found| key(found.0) == key(world));
        let Some(name) = view.areas().map(|(_, area)| &area.world).find(is_it) else {
            return;
        };
        let Ok(()) = self.change(|view| {
            view.load(key(world), name);
            Ok::<_, std::convert::Infallible>(())
        });
    }

    /// The world is not loaded any more, its areas stay.
    pub fn unloaded(&self, world: WorldHandle) {
        if self.state.read().world(key(world)).is_none() {
            return;
        }
        let Ok(()) = self.change(|view| {
            view.unload(world.index);
            Ok::<_, std::convert::Infallible>(())
        });
    }
}
