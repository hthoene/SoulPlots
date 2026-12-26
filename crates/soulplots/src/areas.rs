//! The areas as they are now, and the worlds they lie in.

use std::io;
use std::sync::{Arc, OnceLock, Weak};

use soulkit::message::{Message, Tone};
use soulkit_api::panel::News;
use soulkit_server::panel::Pages;
use soulkit_server::sdk::{Result, World, WorldHandle, error, scheduler};
use soulkit_server::worlds;
use soulplots_commands::{Changer, Renewed};
use soulplots_core::flag::Foreign;
use soulplots_core::original::Originals;
use soulplots_core::settings::{self, AreaSettings, Edit};
use soulplots_core::store::{Closed, Exchanged};
use soulplots_core::view::{AreaNo, Identified, View};

use crate::changers::{self, Changers};
use crate::contract::Events;
use crate::expiry::Expiry;
use crate::files::{Described, Files, NotChanged};
use crate::foreign;
use crate::needs::Handlers;
use crate::rights::key;
use crate::roads::Roads;
use crate::untouched::Untouched;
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
    /// What a panel shows of them.
    pages: Arc<OnceLock<Pages>>,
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
            pages: Arc::default(),
        }
    }

    /// From now on these are told what has changed.
    pub fn show_with(&self, pages: Pages) {
        self.pages.get_or_init(|| pages);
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

    /// The chunks that are not saved.
    pub fn untouched(&self) -> &Untouched {
        self.handlers.untouched()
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
        let pages = self.pages.get().filter(|pages| pages.is_followed());
        let mut states = None;
        let result = self.files.change(&*self.handlers, |view| {
            let before = view.works().clone();
            let is_followed = self.changers.is_following() || pages.is_some();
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
            if self.changers.is_following() {
                self.changers.changed(&old, &new, who);
            }
            if let Some(pages) = pages {
                foreign::tell(pages, &old, &new, &changers::name(who));
            }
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
            self.tell_all();
        }
        described
    }

    /// Reads the plots, and finds the areas of all worlds that are loaded. Belongs into `enable`.
    pub fn enable(&self) -> Result<()> {
        self.files.enable(&*self.handlers);
        self.follow_settings();
        for world in World::all()? {
            if let Some(identity) = self.count(world.0) {
                self.files.exchange(&*self.handlers, identity);
            }
        }
        Ok(())
    }

    /// Reads settings and areas again; see [`Files::reload`].
    pub fn reload(&self) -> Renewed {
        let renewed = self.files.reload(&*self.handlers);
        self.follow_settings();
        // Of areas that were closed nobody knows yet whose plots they have, and an exchange that
        // has failed may go now.
        for world in World::all().unwrap_or_default() {
            let waits = self.count(world.0);
            if let Some(identity) = waits.or_else(|| self.waiting_for(world.0)) {
                self.exchange(identity);
            }
        }
        if let Some(works) = self.works.get() {
            // Those of areas that were closed can go on, and what made others fail may be mended.
            works.retry();
            works.compare_ground();
        }
        self.tell(&foreign::SETTINGS_PAGES);
        renewed
    }

    /// Follows new tags of data packs in the background; see [`Files::read_tags`].
    pub fn read_tags(&self) -> Result<()> {
        let areas = self.clone();
        scheduler::run_async(move || match areas.files.read_tags(&*areas.handlers) {
            // Works of areas that were closed can go on.
            Ok(opens) => {
                if let Some(works) = areas.works.get().filter(|_| opens) {
                    works.retry();
                }
            }
            Err(e) => error!("the new tags cannot be read, the old ones stay: {e}"),
        })?;
        Ok(())
    }

    /// Lets settings count that were changed on a page; see [`Files::follow_config`].
    pub fn follow_config(&self) {
        self.files.follow_config(&*self.handlers);
        self.follow_settings();
    }

    /// Changes what areas say themselves; see [`Files::edit_areas`].
    pub fn edit<E>(
        &self,
        is_dry: bool,
        plan: impl FnOnce(&settings::Areas) -> std::result::Result<Vec<Edit>, E>,
    ) -> std::result::Result<(), NotChanged<E>> {
        self.files.edit_areas(&*self.handlers, is_dry, plan)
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
        self.tell(&foreign::SETTINGS_PAGES);
    }

    /// Adds an area somebody asks for; see [`Files::add`].
    pub fn add(&self, name: &str, settings: &AreaSettings) -> std::result::Result<(), Message> {
        self.files.add(&*self.handlers, name, settings)?;
        self.tell(&foreign::SETTINGS_PAGES);
        Ok(())
    }

    /// The areas of this world count from now on. If it starts empty, those with the
    /// plots of another world are closed for the moment it takes to put these aside.
    pub fn loaded(&self, world: WorldHandle) {
        if let Some(identity) = self.count(world) {
            let areas = self.clone();
            // Fails only while the plugin ends.
            let _ = scheduler::run_async(move || areas.exchange(identity));
        }
    }

    /// Puts plots of other worlds aside, see [`Files::exchange`]. Touches files.
    fn exchange(&self, identity: u128) {
        if self.files.exchange(&*self.handlers, identity) {
            self.look_again();
        }
    }

    /// Gives an area the plots that were put aside; see [`Files::take_back`].
    pub fn take_back(&self, area: AreaNo) -> io::Result<Vec<Exchanged>> {
        let done = self.files.take_back(&*self.handlers, area)?;
        if !done.is_empty() {
            self.look_again();
        }
        Ok(done)
    }

    /// Puts aside what belonged to a world that has gone on purpose; see [`Files::part`].
    pub fn part(&self, world: &str, gone: u128, next: Option<(u128, &str)>) -> io::Result<()> {
        let done = self.files.part(&*self.handlers, world, gone, next)?;
        if !done.is_empty() {
            self.look_again();
        }
        Ok(())
    }

    /// Gives a world what was put aside for the `former` one; see [`Files::bring_back`].
    pub fn bring_back(&self, world: &str, former: (&str, u128), is_copy: bool) -> io::Result<()> {
        let handlers = &*self.handlers;
        let done = self.files.bring_back(handlers, world, former, is_copy)?;
        if !done.is_empty() {
            self.look_again();
        }
        Ok(())
    }

    /// Gives a copy of a world the same plots; see [`View::copy`]. Touches files.
    pub fn copy(&self, former: &str, world: &str) -> io::Result<()> {
        let copied: std::result::Result<_, Closed> =
            self.change(|view| Ok(view.copy(former, world)));
        let copied = copied.map_err(|_| io::Error::other("the areas are closed"))?;
        if copied.is_empty() {
            return Ok(());
        }
        let originals = Originals::of(self.files.home());
        for (area, from) in &copied {
            let what = Message::new("store.copied").arg(&**from);
            self.files.log(area, what.tone(Tone::Quiet));
            originals.copy(from, area)?;
        }
        self.look_again();
        Ok(())
    }

    /// Areas have other plots than before.
    fn look_again(&self) {
        // Nobody has changed those.
        self.changers.forget();
        self.tell_all();
        if let Some(works) = self.works.get() {
            works.look();
            works.compare_ground();
            works.look_at_arrivals();
        }
    }

    /// Anything can be different about the plots a panel shows.
    fn tell_all(&self) {
        self.tell(&[foreign::PLOTS_PAGE]);
    }

    fn tell(&self, pages: &[&str]) {
        if let Some(panel) = self.pages.get() {
            for page in pages {
                panel.changed(News::new(*page));
            }
        }
    }

    /// The identity of a loaded world for which areas are closed.
    fn waiting_for(&self, world: WorldHandle) -> Option<u128> {
        let view = self.files.plots();
        let mut areas = view.world(key(world))?.iter();
        areas.find_map(|&area| view.area(area)?.replaced_by)
    }

    /// The areas of this world count from now on. Answers with its identity if the plots of another
    /// one have to be put aside.
    fn count(&self, world: WorldHandle) -> Option<u128> {
        let view = self.files.plots();
        let is_it =
            |name: &&Arc<str>| World::find(name).is_ok_and(|found| key(found.0) == key(world));
        let name = view.areas().map(|(_, area)| &area.world).find(is_it)?;
        let identity = worlds::identity(World(world));
        let found: std::result::Result<Identified, Closed> = self.change(|view| {
            view.load(key(world), name);
            let found = identity.map(|identity| view.identify(key(world), identity));
            Ok(found.unwrap_or_default())
        });
        let found = found.unwrap_or_default();
        if !found.kept.is_empty() {
            self.files.tell_kept(name, &found.kept);
        }
        if let Some((_, roads)) = self.keepers.get() {
            roads.follow();
        }
        identity.filter(|_| found.is_other)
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
