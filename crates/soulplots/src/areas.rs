//! The areas as they are now, and the worlds they lie in.

use std::sync::{Arc, OnceLock, Weak};

use soulkit::message::Message;
use soulkit_server::sdk::{Result, World, WorldHandle};
use soulplots_commands::{Changer, Renewed};
use soulplots_core::flag::Foreign;
use soulplots_core::settings::AreaSettings;
use soulplots_core::store::Closed;
use soulplots_core::view::View;

use crate::changers::Changers;
use crate::contract::Events;
use crate::expiry::Expiry;
use crate::files::{Described, Files};
use crate::needs::Handlers;
use crate::rights::key;
use crate::roads::Roads;
use crate::visit::Visits;
use crate::works::Works;

/// All areas. Whoever claims, sets a flag or reads files changes them here: the handlers follow,
/// and the change is written down. Copies share it.
#[derive(Clone, Debug)]
pub struct Areas {
    files: Files,
    handlers: Arc<Handlers>,
    /// Does what changes leave to do on the ground.
    works: Arc<OnceLock<Works>>,
    /// What runs in the background as long as a setting asks for it.
    keepers: Arc<OnceLock<(Expiry, Roads)>>,
    /// Who has changed plots lately.
    changers: Changers,
}

impl Areas {
    /// The handlers follow the state of these files from now on.
    pub fn new(files: Files, handlers: Handlers) -> Self {
        Self {
            files,
            handlers: Arc::new(handlers),
            works: Arc::default(),
            keepers: Arc::default(),
            changers: Changers::default(),
        }
    }

    /// Settings and files.
    pub const fn files(&self) -> &Files {
        &self.files
    }

    /// From now on these are told of new works.
    pub fn follow_with(&self, works: Works) {
        self.works.get_or_init(|| works);
    }

    /// From now on these hear of new settings and worlds.
    pub fn keep_with(&self, expiry: Expiry, roads: Roads) {
        self.keepers.get_or_init(|| (expiry, roads));
    }

    /// From now on players online get what changes around them.
    pub fn follow_players(&self, visits: Visits) {
        self.handlers.follow_with(visits);
    }

    /// The handlers, for what they themselves have.
    pub fn handlers(&self) -> Weak<Handlers> {
        Arc::downgrade(&self.handlers)
    }

    /// What tells other plugins of plots.
    pub fn events(&self) -> Events {
        self.handlers.events()
    }

    /// Something else holds for this player.
    pub fn look_at(&self, player: u128) {
        self.handlers.look_at(player);
    }

    /// What happens on the ground, once that is known.
    pub fn works(&self) -> Option<&Works> {
        self.works.get()
    }

    /// What the handlers that are awake are for.
    pub fn awake(&self) -> Vec<String> {
        self.handlers.awake()
    }

    /// Who has changed plots lately.
    pub const fn changers(&self) -> &Changers {
        &self.changers
    }

    /// All areas as they are now.
    pub fn get(&self) -> Arc<View> {
        self.files.plots()
    }

    /// Changes a copy of the newest state, which then counts and is on the disk within a second.
    /// An error changes nothing, and so does a change of plots in a closed area. `edit` must not
    /// call the server. A new area in a loaded world counts from [`Self::loaded`] on.
    pub fn change<R, E: From<Closed>>(
        &self,
        edit: impl FnOnce(&mut View) -> std::result::Result<R, E>,
    ) -> std::result::Result<R, E> {
        self.change_by(&Changer::Own, edit)
    }

    /// The same for anybody, which others are told.
    pub fn change_by<R, E: From<Closed>>(
        &self,
        who: &Changer,
        edit: impl FnOnce(&mut View) -> std::result::Result<R, E>,
    ) -> std::result::Result<R, E> {
        let mut has_work = false;
        // Without a listener nobody wants to know.
        let by = who.plugin().filter(|_| self.events().tells_plots());
        let mut states = None;
        let result = self.files.change(&*self.handlers, |view| {
            let before = view.works().clone();
            let is_followed = self.changers.is_following();
            let old = (by.is_some() || is_followed).then(|| view.clone());
            let result = edit(view)?;
            if let Some(old) = old {
                if let Some(plugin) = by {
                    self.handlers.note(plugin, &old, view);
                }
                states = is_followed.then(|| (old, view.clone()));
            }
            has_work = !view.works().is_same(&before);
            Ok::<_, E>(result)
        })?;
        if let Some((old, new)) = states {
            self.changers.changed(&old, &new, who);
        }
        if let Some(works) = self.works.get().filter(|_| has_work) {
            works.look();
        }
        Ok(result)
    }

    /// Takes in the flags a plugin adds; see [`Files::describe`].
    pub fn describe(&self, plugin: &str, flags: Vec<Foreign>) -> Described {
        let described = self.files.describe(&*self.handlers, plugin, flags);
        if !described.0.is_empty() {
            // They count for `flags` of each plot that has them, and nobody has changed those.
            self.changers.forget();
        }
        described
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
        if let Some(works) = self.works.get() {
            // Those of areas that were closed can go on, and what made others fail may be mended.
            works.retry();
            works.compare_ground();
        }
        renewed
    }

    /// What the handlers ask of the settings.
    fn follow_settings(&self) {
        let acting = self.files.settings().acting();
        let _: std::result::Result<(), Closed> = self.change(|view| {
            view.acting = acting;
            Ok(())
        });
        if let Some((expiry, roads)) = self.keepers.get() {
            expiry.follow();
            roads.follow();
        }
    }

    /// Adds an area with the default settings; see [`Files::set_up`].
    pub fn set_up(&self, name: &str) {
        self.files.set_up(&*self.handlers, name);
    }

    /// Adds an area somebody asks for; see [`Files::add`].
    pub fn add(&self, name: &str, settings: &AreaSettings) -> std::result::Result<(), Message> {
        self.files.add(&*self.handlers, name, settings)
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
        if let Some((_, roads)) = self.keepers.get() {
            roads.follow();
        }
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
        if let Some((_, roads)) = self.keepers.get() {
            roads.follow();
        }
    }
}
