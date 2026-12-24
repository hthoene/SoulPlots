//! The areas as they are now, and the worlds they lie in.

use std::sync::Arc;

use soulkit_server::sdk::{Result, World, WorldHandle};
use soulplots_commands::Renewed;
use soulplots_core::store::Closed;
use soulplots_core::view::View;

use crate::files::Files;
use crate::needs::Handlers;
use crate::rights::key;

/// All areas. Whoever claims, sets a flag or reads files changes them here: the handlers follow,
/// and the change is written down. Copies share it.
#[derive(Clone, Debug)]
pub struct Areas {
    files: Files,
    handlers: Arc<Handlers>,
}

impl Areas {
    /// The handlers follow the state of these files from now on.
    pub fn new(files: Files, handlers: Handlers) -> Self {
        Self {
            files,
            handlers: Arc::new(handlers),
        }
    }

    /// Settings and files.
    pub const fn files(&self) -> &Files {
        &self.files
    }

    /// Changes a copy of the newest state, which then counts and is on the disk within a second.
    /// An error changes nothing, and so does a change of plots in a closed area. `edit` must not
    /// call the server. A new area in a loaded world counts from [`Self::loaded`] on.
    pub fn change<R, E: From<Closed>>(
        &self,
        edit: impl FnOnce(&mut View) -> std::result::Result<R, E>,
    ) -> std::result::Result<R, E> {
        self.files.change(&*self.handlers, edit)
    }

    /// Reads the plots, and finds the areas of all worlds that are loaded. Belongs into `enable`.
    pub fn enable(&self) -> Result<()> {
        self.files.enable(&*self.handlers);
        self.follow_settings();
        for world in World::all()? {
            self.loaded(world.0);
        }
        Ok(())
    }

    /// Reads settings and areas again; see [`Files::reload`].
    pub fn reload(&self) -> Renewed {
        let renewed = self.files.reload(&*self.handlers);
        self.follow_settings();
        renewed
    }

    /// What the handlers ask of the settings.
    fn follow_settings(&self) {
        let acting = self.files.settings().acting();
        let _: std::result::Result<(), Closed> = self.change(|view| {
            view.acting = acting;
            Ok(())
        });
    }

    /// Adds an area with the default settings; see [`Files::set_up`].
    pub fn set_up(&self, name: &str) {
        self.files.set_up(&*self.handlers, name);
    }

    /// The areas of this world count from now on.
    pub fn loaded(&self, world: WorldHandle) {
        let view = self.files.plots();
        let is_it =
            |name: &&Arc<str>| World::find(name).is_ok_and(|found| key(found.0) == key(world));
        let Some(name) = view.areas().map(|(_, area)| &area.world).find(is_it) else {
            return;
        };
        let _: std::result::Result<(), Closed> = self.change(|view| {
            view.load(key(world), name);
            Ok(())
        });
    }

    /// The world is not loaded any more, its areas stay.
    pub fn unloaded(&self, world: WorldHandle) {
        if self.files.plots().world(key(world)).is_none() {
            return;
        }
        let _: std::result::Result<(), Closed> = self.change(|view| {
            view.unload(world.index);
            Ok(())
        });
    }
}
