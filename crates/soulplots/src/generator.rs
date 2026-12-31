//! The generator of plot worlds: [`Blank`] as Soulshale asks for it.
//!
//! Worlds name it `plugin:soulplots:<area>`; the area is in `worlds.toml`, and its world has the
//! same name. Blocks with data, such as chests and signs, are left out: the server does not
//! make it for blocks of a generator. [`fresh`](crate::fresh) puts them in.
//!
//! In the sandbox of the WASM build nobody can make chunks. There the server gets one cell of the ground
//! as a pattern ([`Blank::describe`]) and repeats it by itself, also without the plugin. It keeps the
//! pattern with the world for good, and the plugin a copy in its folder `patterns`: by that both builds
//! know such a world, whose mixtures the server picks, and that its settings say something else by now.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use soulkit::files::{self, Problem};
use soulkit::message::{Message, Tone};
use soulkit::pos::ChunkPos;
use soulkit_protect::State;
use soulkit_protect_server::Wake;
use soulkit_server::grants::Grant;
use soulkit_server::sdk::abi::slots::{GenStepMask, gen_stage, gen_step};
use soulkit_server::sdk::abi::worlds::world_create_flag as flag;
use soulkit_server::sdk::slots::{self, ChunkGenerator, GenChunkView, GenWorldView, Populator};
use soulkit_server::sdk::{
    self, Ctx, Error, ErrorCode, NewWorld, Owner, Result, Vec3, World, WorldHandle, raw, scheduler,
};
use soulkit_server::{Texts, by_target};
use soulplots_core::blank::{Blank, Mixing, Unrepeatable, ores};
use soulplots_core::import::unchecked;
use soulplots_core::schematic;
use soulplots_core::settings::{self, AreaSettings};
use soulplots_core::view::Terrain;

use crate::areas::Areas;
use crate::files::Files;
use crate::fresh::NewChunks;
use crate::nature::{self, Landscape, Landscapes};
use crate::regions;
use crate::rights::key;
use crate::works::makes;

/// What worlds call the generator.
pub const NAME: &str = "soulplots";
/// The generator of the server that repeats a cell.
pub const PATTERN: &str = "pattern";
/// Whether the plugin itself makes chunks. In the sandbox the server repeats a pattern instead.
pub const MAKES_CHUNKS: bool = by_target(true, false);
/// Where the patterns of worlds are, below the plugin's folder.
const PATTERNS: &str = "patterns";
/// What the WASM build needs to make and load worlds of plots.
const WORLDS: Grant = Grant {
    name: "worlds.manage",
    without: "setup.without-worlds",
};
/// How long somebody waits for a new world.
const PATIENCE: Duration = Duration::from_secs(30);

/// The ground of all areas.
pub struct Grounds {
    areas: Areas,
    texts: Arc<Texts>,
    /// By the names of their areas in lower case.
    blanks: Mutex<BTreeMap<String, Arc<State<Blank>>>>,
    /// The areas whose ground a world has got from here, by their names in lower case.
    asked: Mutex<BTreeSet<String>>,
    /// The areas whose worlds repeat another ground than their settings say, in the same way.
    outdated: Mutex<BTreeSet<String>>,
    /// What new chunks of worlds get that the server itself generates.
    landscapes: Landscapes,
    /// Tells of each world that is loaded.
    loaded: (Mutex<()>, Condvar),
    /// Hears of new chunks if schematics have something for them.
    new_chunks: Wake<NewChunks>,
}

impl fmt::Debug for Grounds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Grounds")
            .field("areas", &self.areas)
            .finish_non_exhaustive()
    }
}

impl Grounds {
    /// Registers the generator. Belongs into `load`.
    pub fn load(
        areas: &Areas,
        texts: &Arc<Texts>,
        new_chunks: Wake<NewChunks>,
    ) -> Result<Arc<Self>> {
        let grounds = Arc::new(Self {
            areas: areas.clone(),
            texts: Arc::clone(texts),
            blanks: Mutex::default(),
            asked: Mutex::default(),
            outdated: Mutex::default(),
            landscapes: Landscapes::default(),
            loaded: Default::default(),
            new_chunks,
        });
        if MAKES_CHUNKS {
            let asked = Arc::clone(&grounds);
            slots::Generator::named(NAME)
                .standalone_chunks()
                .register(move |world| asked.generator(world))?;
            let (asked, settles) = (Arc::clone(&grounds), Arc::clone(&grounds));
            Populator::at(gen_stage::AFTER_FEATURES)
                .biomes()
                .when(move |world| asked.has_landscape(world))
                .register(move |world, chunks| {
                    if let Some(landscape) = settles.landscapes.get(world.uid().to_u128()) {
                        landscape.settle(chunks);
                    }
                    Ok(())
                })?;
        }
        Ok(grounds)
    }

    /// Loads the worlds of all areas that are not loaded, and makes those that do not exist: the
    /// server itself does not load worlds a plugin has made. Belongs into `enable`.
    pub fn load_worlds(&self) {
        let areas = self.files().areas();
        let view = self.areas.get();
        for name in areas.names() {
            let Some(area) = areas.get(name).filter(|area| !area.is_partial()) else {
                continue;
            };
            if !MAKES_CHUNKS && area.is_augmented() {
                // New chunks of it would be without roads.
                let what = Message::new("setup.no-landscapes");
                self.log(settings::Areas::problem(name, None, what));
                continue;
            }
            if let Ok(world) = World::find(name) {
                self.look_at_generator(name, world.0);
                self.know_repeated(world.0);
                continue;
            }
            if WORLDS.is_missing() {
                self.files().tell_missing(&WORLDS);
                return;
            }
            if view.find(name).is_some_and(|(_, area)| area.is_gone) {
                let what = Message::new("setup.world-deleted").tone(Tone::Quiet);
                self.log(settings::Areas::problem(name, None, what));
            } else if !areas.is_ground_known(name) {
                let what = Message::new("setup.closed").arg(name.to_owned());
                self.log(settings::Areas::problem(name, None, what));
            } else if let Err(error) = self.load_world(name) {
                let what = Message::new("setup.not-loaded");
                let what = what.arg(name.to_owned()).arg(error.to_string());
                self.log(settings::Areas::problem(name, None, what));
            }
        }
    }

    /// Adds an area. One with a world of its own waits until that is there. New chunks of a world that
    /// is loaded already get its roads only from the next time on that it is loaded. Touches files, and must
    /// not run within a tick.
    pub fn add(&self, name: &str, settings: &AreaSettings) -> std::result::Result<(), Message> {
        let own = || name.to_owned();
        let world = World::find(settings.world_of(name));
        let is_inside = settings.is_partial() || (settings.is_augmented() && world.is_ok());
        if !is_inside && !MAKES_CHUNKS {
            return self.add_repeated(name, settings);
        }
        if !is_inside && has_folder(self.files().home(), name) {
            return Err(Message::new("setup.folder-there").arg(own()));
        }
        self.areas.add(name, settings)?;
        if is_inside {
            if let Ok(world) = world {
                self.areas.loaded(world.0);
            }
            return Ok(());
        }
        self.load_world(name).map_err(|error| {
            let what = Message::new("setup.not-made").arg(own());
            what.arg(error.to_string())
        })?;
        let (lock, loaded) = &self.loaded;
        let is_missing = |(): &mut ()| {
            let view = self.areas.get();
            let area = view.find(name);
            area.is_none_or(|(area, _)| view.world_of(area).is_none())
        };
        let held = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let waited = loaded.wait_timeout_while(held, PATIENCE, is_missing);
        if waited.unwrap_or_else(PoisonError::into_inner).1.timed_out() {
            return Err(Message::new("setup.too-slow").arg(own()));
        }
        Ok(())
    }

    /// The same for a world the server repeats. Here nobody can wait until it is there, nor see its
    /// folder: the server makes only one that is new, and the area follows when that has begun.
    fn add_repeated(
        &self,
        name: &str,
        settings: &AreaSettings,
    ) -> std::result::Result<(), Message> {
        if WORLDS.is_missing() {
            return Err(needs(&WORLDS));
        }
        if settings.is_augmented() {
            return Err(Message::new("setup.no-landscapes"));
        }
        if let Some(refusal) = self.files().areas().refusal(name, settings) {
            return Err(refusal);
        }
        self.make_repeated(name, settings)?;
        self.areas.add(name, settings)?;
        if let Ok(world) = World::find(name) {
            self.areas.loaded(world.0);
            self.know_repeated(world.0);
        }
        Ok(())
    }

    /// Has the server make a new world that repeats the ground of an area. An error changes nothing.
    fn make_repeated(
        &self,
        name: &str,
        settings: &AreaSettings,
    ) -> std::result::Result<(), Message> {
        let failed = |error: Error| Message::text(error.to_string());
        let blank = self.build(name, settings, Mixing::Server).map_err(failed)?;
        let [lowest, highest] = overworld().map_err(failed)?;
        let [low, high] = blank.heights();
        if low < lowest || high > highest {
            let what = Message::new("setup.world-heights").arg(name.to_owned());
            return Err(what.arg(lowest).arg(highest));
        }
        let tables = self.files().tables().map_err(failed)?;
        let pattern = blank.describe(lowest, &tables);
        let pattern = pattern.map_err(Unrepeatable::message)?;
        // It is there before the world: without it nobody would know whose mixtures that has.
        let path = self.pattern(name);
        let old = fs::read(&path).ok();
        let written = files::write(&path, pattern.as_bytes());
        written.map_err(|error| Problem::failed(PATTERNS, &error).message())?;
        let made = NewWorld::new(name)
            .generator(PATTERN)
            .generator_settings(&pattern)
            .spawn(above(&blank), 0.0)
            .flags(flag::NO_STRUCTURES)
            .only_new()
            .create();
        let Err(error) = made else {
            // Whoever has asked for the ground before the world was there has got other mixtures.
            self.blanks().remove(&name.to_ascii_lowercase());
            return Ok(());
        };
        let back = old.map_or_else(|| fs::remove_file(&path), |old| files::write(&path, &old));
        if let Err(error) = back {
            self.log(Problem::failed(PATTERNS, &error));
        }
        Err(match error.code() {
            ErrorCode::Denied => Message::new("setup.folder-there").arg(name.to_owned()),
            _ => failed(error),
        })
    }

    /// The file with the pattern of an area's world.
    fn pattern(&self, area: &str) -> PathBuf {
        let name = format!("{}.json", area.to_ascii_lowercase());
        self.files().home().join(PATTERNS).join(name)
    }

    /// Whether the server repeats the ground of an area, which stays as it was at first.
    pub fn is_repeated(&self, area: &str) -> bool {
        self.pattern(area).is_file()
    }

    /// Notes whether new chunks of a repeated world are as its settings say, and tells the console.
    fn compare(&self, area: &str, blank: &Blank) {
        let Ok(pattern) = fs::read_to_string(self.pattern(area)) else {
            return;
        };
        let now = overworld().and_then(|[lowest, _]| {
            let tables = self.files().tables()?;
            Ok(blank.describe(lowest, &tables).ok())
        });
        let name = area.to_ascii_lowercase();
        if now.is_ok_and(|now| now.as_ref() == Some(&pattern)) {
            self.outdated().remove(&name);
        } else if self.outdated().insert(name) {
            let what = Message::new("setup.pattern-other").tone(Tone::Quiet);
            self.log(settings::Areas::problem(area, None, what));
        }
    }

    fn outdated(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.outdated.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Says so if a world is there that only the native build can go on with.
    fn look_at_generator(&self, area: &str, world: WorldHandle) {
        if MAKES_CHUNKS {
            return;
        }
        let has = raw::trim::generator(world);
        if has.is_ok_and(|has| has.starts_with("plugin:")) {
            let what = Message::new("setup.native-world");
            self.log(settings::Areas::problem(area, None, what));
        }
    }

    /// The areas of a world that was loaded count now.
    pub fn loaded(&self, world: WorldHandle) {
        self.know_repeated(world);
        let (lock, loaded) = &self.loaded;
        drop(lock.lock().unwrap_or_else(PoisonError::into_inner));
        loaded.notify_all();
    }

    /// Works out the ground of a world the server repeats: no generator asks for it, but its new
    /// chunks get what schematics have for them.
    fn know_repeated(&self, world: WorldHandle) {
        let view = self.areas.get();
        let area = view.world(key(world)).and_then(|areas| areas.first());
        let Some(area) = area.and_then(|area| view.area(*area)) else {
            return;
        };
        let areas = self.files().areas();
        let settings = areas.get(&area.name);
        let settings = settings.filter(|area| !area.is_partial() && !area.is_augmented());
        if let Some(settings) = settings.filter(|_| self.is_repeated(&area.name)) {
            // What is wrong is in the log already.
            let _ = self.make(&area.name, settings);
        }
    }

    /// A world could not be loaded, and the server has said why. For one that was taken over the
    /// reason can be its generator.
    pub fn failed(&self, dimension: &str) {
        let world = dimension.strip_prefix("minecraft:").unwrap_or(dimension);
        let areas = self.files().areas();
        let is_it = |area: &String| {
            area.eq_ignore_ascii_case(world)
                && (areas.get(area)).is_some_and(|area| !area.is_partial() && !area.is_augmented())
        };
        if !MAKES_CHUNKS {
            let mut names = areas.names().map(str::to_owned);
            if let Some(area) = names.find(is_it) {
                let what = Message::new("setup.native-world");
                self.log(settings::Areas::problem(&area, None, what));
            }
            return;
        }
        let taken = unchecked(self.files().home());
        if let Some(area) = taken.iter().find(|area| is_it(area)) {
            let what = Message::new("admin.generator.hint").arg(area.clone());
            self.log(settings::Areas::problem(area, None, what));
        }
    }

    /// Loads the world of an area with our generator in place of the one it has, which is another
    /// plugin's or the server's. Must not run within a tick.
    pub fn take_over(self: &Arc<Self>, name: &str) -> std::result::Result<(), Message> {
        let (this, own) = (Arc::clone(self), name.to_owned());
        let (tell, told) = mpsc::channel();
        // Everything stands still, so nobody comes in between, and each answer is there at once.
        let begun = scheduler::run_on(Owner::Exclusive, 0, move |ctx| {
            let _ = tell.send(this.take_over_now(ctx, &own));
            Ok(())
        });
        let failed = |error: &Error| {
            let line = Message::new("admin.generator.failed").arg(name.to_owned());
            line.arg(error.to_string())
        };
        begun.map_err(|error| failed(&error))?;
        match told.recv_timeout(PATIENCE) {
            Ok(Ok(true)) => Ok(()),
            Ok(Ok(false)) => Err(Message::new("admin.generator.is-ours").arg(name.to_owned())),
            Ok(Err(error)) => Err(failed(&error)),
            Err(_) => Err(Message::new("setup.too-slow").arg(name.to_owned())),
        }
    }

    /// `false` if it is ours already.
    fn take_over_now(&self, ctx: &Ctx<'_>, name: &str) -> Result<bool> {
        let spawn = self.spawn_of(name)?;
        let generator = format!("plugin:{NAME}:{name}");
        let ours = |from| {
            let world = NewWorld::new(name).generator(&generator).spawn(spawn, 0.0);
            let world = world.flags(flag::NO_STRUCTURES | flag::EXISTING);
            world.replace_generator(from).open(ctx).map(drop)
        };
        if let Ok(world) = World::find(name) {
            let has = raw::trim::generator(world.0)?;
            if makes(&has, name) {
                return Ok(false);
            }
            raw::worlds::unload_now(ctx, world.0, true)?;
            // Whoever fills the server's own generator is not named in the world's file.
            let is_servers = has.is_empty() || has.starts_with("chunk-generator:");
            let taken = ours(if is_servers { "server" } else { &has });
            if taken.is_err() {
                // As it was. Why it was refused is what counts.
                let _ = NewWorld::new(name).flags(flag::EXISTING).open(ctx);
            }
            return taken.map(|()| true);
        }
        // One that is missing, or the original's, which counts as there while the server runs
        // plugins for Bukkit.
        let first = match ours("") {
            Ok(()) => return Ok(true),
            Err(error) => error,
        };
        let with_id = format!("bukkit:PlotSquared:{name}");
        let is_taken = ["bukkit:PlotSquared", &with_id]
            .iter()
            .any(|from| ours(from).is_ok());
        if is_taken { Ok(true) } else { Err(first) }
    }

    fn spawn_of(&self, area: &str) -> Result<Vec3> {
        Ok(above(&*self.blank(area)?))
    }

    fn load_world(&self, name: &str) -> Result<()> {
        let areas = self.files().areas();
        if !MAKES_CHUNKS {
            let there = NewWorld::new(name).flags(flag::EXISTING).create();
            let is_missing = |error: &Error| error.code() == ErrorCode::NotFound;
            if !there.as_ref().is_err_and(is_missing) {
                return there.map(drop);
            }
            let settings = areas.get(name);
            let settings = settings.ok_or_else(|| Error::msg("the area is gone"))?;
            let made = self.make_repeated(name, settings);
            return made.map_err(|why| Error::msg(self.texts.plain(&why)));
        }
        if areas.get(name).is_some_and(AreaSettings::is_augmented) {
            // Its landscape must not be made without its roads.
            self.blank(name)?;
            return NewWorld::new(name).create().map(drop);
        }
        let spawn = self.spawn_of(name)?;
        let generator = format!("plugin:{NAME}:{name}");
        let world = NewWorld::new(name)
            .generator(&generator)
            .spawn(spawn, 0.0)
            .flags(flag::NO_STRUCTURES);
        world.create().map(drop)
    }

    /// The untouched ground of an area; an error if its settings are wrong or missing.
    pub fn blank(&self, area: &str) -> Result<Arc<Blank>> {
        let areas = self.files().areas();
        let settings = areas.get(area).filter(|_| areas.is_ground_known(area));
        let settings = settings.ok_or_else(|| Error::msg(format!("no usable area {area}")))?;
        Ok(self.make(area, settings)?.get())
    }

    /// The ground of a world that is one area, if that is in use. Areas inside of a world have no
    /// part in how its new chunks look.
    pub fn of_world(&self, world: WorldHandle) -> Option<Arc<Blank>> {
        let view = self.areas.get();
        let area = view.area(*view.world(key(world))?.first()?)?;
        let areas = self.files().areas();
        let is_ours = |area: &&AreaSettings| !area.is_partial() && !area.is_augmented();
        areas.get(&area.name).filter(is_ours)?;
        if self.outdated().contains(&area.name.to_ascii_lowercase()) {
            return None;
        }
        Some(self.blanks().get(&area.name.to_ascii_lowercase())?.get())
    }

    /// What new chunks of a world get that the server itself generates.
    pub fn landscape_of(&self, world: WorldHandle) -> Option<Arc<Landscape>> {
        // Its first chunks come before anybody hears that it is loaded.
        let mut id = 0;
        let read = World(world).info(|info| id = info.uid.to_u128());
        read.ok()?;
        self.landscapes.get(id)
    }

    /// Whether new chunks of an area that is a whole world with a landscape are as its settings say.
    pub fn has_roads(&self, area: &str) -> bool {
        let areas = self.files().areas();
        areas.get(area).is_some_and(AreaSettings::is_wild) || self.landscapes.of(area).is_some()
    }

    /// Whether new chunks of a world the server itself generates need roads or plots. Asked each time
    /// a world is loaded, also of all that are no areas.
    fn has_landscape(&self, world: &GenWorldView<'_>) -> bool {
        let areas = self.files().areas();
        let is_it = |name: &&str| {
            let is_augmented = areas.get(name).is_some_and(AreaSettings::is_augmented);
            is_augmented && is_called(world, name)
        };
        let found = areas.names().find(is_it).and_then(|area| {
            let refuse = |what: Message| {
                self.log(settings::Areas::problem(area, None, what));
            };
            let settings = areas.get(area).filter(|settings| !settings.is_wild())?;
            if !areas.is_ground_known(area) {
                refuse(Message::new("setup.closed").arg(area.to_owned()));
                return None;
            }
            // What is wrong is in the log already.
            let blank = self.make(area, settings).ok()?;
            let (lowest, height) = (world.min_y(), world.height().cast_signed());
            let highest = lowest + height - 1;
            let [low, high] = blank.get().heights();
            if low < lowest || high > highest {
                let what = Message::new("setup.world-heights").arg(area.to_owned());
                refuse(what.arg(lowest).arg(highest));
                return None;
            }
            Some(Landscape {
                area: area.to_owned(),
                blank,
                terrain: settings.generator.terrain,
                ores: ores(&self.files().tables().ok()?.states),
            })
        });
        let is_found = found.is_some();
        self.landscapes.set(world.uid().to_u128(), found);
        if is_found {
            self.new_chunks.wake(|_| true);
        }
        is_found
    }

    /// Reads the schematics of an area again. New chunks have them from now on, and roads that are
    /// made anew. Touches files.
    pub fn renew(&self, area: &str) -> Result<()> {
        let areas = self.files().areas();
        let gone = || Error::msg(format!("no usable area {area}"));
        let settings = areas.get(area).filter(|_| areas.is_ground_known(area));
        let settings = settings.ok_or_else(gone)?;
        let state = self.make(area, settings)?;
        let next = self.build(area, settings, self.mixing(area))?;
        self.compare(area, &next);
        if next.has_contents() {
            self.new_chunks.wake(|_| true);
        }
        let set = |_: &Blank| Ok::<_, std::convert::Infallible>((next, ()));
        let Ok(()) = state.change(&(), set);
        Ok(())
    }

    fn asked(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the generator has made the ground of an area for a world since the start.
    pub fn is_asked(&self, area: &str) -> bool {
        self.asked().contains(&area.to_ascii_lowercase())
    }

    fn blanks(&self) -> MutexGuard<'_, BTreeMap<String, Arc<State<Blank>>>> {
        self.blanks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn make(&self, area: &str, settings: &AreaSettings) -> Result<Arc<State<Blank>>> {
        let mut blanks = self.blanks();
        let name = area.to_ascii_lowercase();
        if let Some(blank) = blanks.get(&name) {
            return Ok(Arc::clone(blank));
        }
        let blank = self.build(area, settings, self.mixing(area))?;
        self.compare(area, &blank);
        if blank.has_contents() {
            self.new_chunks.wake(|_| true);
        }
        let blank = Arc::new(State::new(blank));
        blanks.insert(name, Arc::clone(&blank));
        Ok(blank)
    }

    /// Who has picked the mixtures of an area.
    fn mixing(&self, area: &str) -> Mixing {
        if self.is_repeated(area) {
            Mixing::Server
        } else {
            Mixing::Engine
        }
    }

    /// The ground with its schematics. One that cannot be used is an error: without it wrong chunks
    /// would be made.
    fn build(&self, area: &str, settings: &AreaSettings, mixing: Mixing) -> Result<Blank> {
        let files = self.files();
        let (tables, common) = (files.tables()?, files.settings());
        let blank = Blank::mixed(area, settings, &tables, mixing).map_err(|error| {
            self.log(error.problem(area));
            Error::msg(format!("the settings of area {area} are wrong"))
        })?;
        let refuse = |what: Message| {
            self.log(settings::Areas::problem(area, None, what));
            Error::msg(format!("a schematic of area {area} cannot be used"))
        };
        let folder = files.folder(&common.paths.schematics);
        let most = common.schematics.most_bytes();
        let designs = schematic::designs(&folder, area, &tables, most, &files.upgraders());
        let (mut designs, losses) = designs.map_err(|(file, error)| {
            let what = Message::new("setup.no-schematic").arg(file);
            refuse(what.arg(schematic::explain(&error)))
        })?;
        for (count, what) in [
            (losses.unknown, "setup.unknown-blocks"),
            (losses.not_upgraded, "setup.not-upgraded"),
        ] {
            if count > 0 {
                let what = Message::new(what).arg(count.to_string());
                self.log(settings::Areas::problem(area, None, what));
            }
        }
        if settings.generator.terrain == Terrain::Road {
            // Its plots have the landscape of the world.
            designs.plot = None;
        }
        designs.roads_from = common.schematics.roads_from();
        designs.plots_from = common.schematics.plots_from();
        blank
            .with_designs(area, &designs, &tables)
            .map_err(|misfit| {
                let [x, z] = misfit.size;
                let [wide, long] = misfit.wanted;
                let what = Message::new("setup.misfit").arg(misfit.name);
                refuse(
                    what.arg(format!("{x} x {z}"))
                        .arg(format!("{wide} x {long}")),
                )
            })
    }

    /// The generator of a world. An error keeps the world from being loaded, so that no wrong
    /// chunk is ever made.
    fn generator(&self, world: &GenWorldView<'_>) -> Result<Box<dyn ChunkGenerator>> {
        let area = match world.generator_id() {
            "" => world.name(),
            area => area,
        };
        let refuse = |what: Message| {
            self.log(settings::Areas::problem(area, None, what));
            Error::msg(format!("no ground for area {area}"))
        };
        let areas = self.files().areas();
        if areas.get(area).is_none() && world.generator_id().is_empty() && areas.is_whole() {
            // Made by other means, without a word about its ground.
            self.areas.set_up(area);
        }
        let areas = self.files().areas();
        let is_other = |area: &AreaSettings| area.is_partial() || area.is_augmented();
        if areas.get(area).is_some_and(is_other) {
            let what = Message::new("setup.no-area");
            return Err(refuse(
                what.arg(world.name().to_owned()).arg(area.to_owned()),
            ));
        }
        if !areas.is_ground_known(area) {
            let what = Message::new("setup.closed");
            return Err(refuse(what.arg(world.name().to_owned())));
        }
        let Some(settings) = areas.get(area) else {
            let what = Message::new("setup.no-area");
            return Err(refuse(
                what.arg(world.name().to_owned()).arg(area.to_owned()),
            ));
        };
        let state = self.make(area, settings)?;
        let blank = state.get();
        let (lowest, height) = (world.min_y(), world.height().cast_signed());
        let highest = lowest + height - 1;
        if blank.heights()[0] < lowest || blank.heights()[1] > highest {
            let what = Message::new("setup.world-heights");
            let what = what.arg(world.name().to_owned()).arg(lowest).arg(highest);
            return Err(refuse(what));
        }
        self.asked().insert(area.to_ascii_lowercase());
        Ok(Box::new(Ground(state)))
    }

    const fn files(&self) -> &Files {
        self.areas.files()
    }

    fn log(&self, problem: Problem) {
        self.texts.log(&[problem]);
    }
}

/// A refusal of the WASM build that names the grant it lacks.
pub fn needs(grant: &Grant) -> Message {
    Message::new("common.needs-grant")
        .arg(Message::new(grant.without))
        .arg(NAME)
        .arg(grant.name)
}

/// Above the ground on the crossing of roads next to the middle of the world.
fn above(blank: &Blank) -> Vec3 {
    let height = blank.surface(0, 0) + 1;
    Vec3 {
        x: 0.5,
        y: height.into(),
        z: 0.5,
    }
}

/// The lowest and the highest layer of worlds like the first one, as new ones are.
fn overworld() -> Result<[i32; 2]> {
    let world = World::find("minecraft:overworld")?;
    nature::heights(world.0).ok_or_else(|| Error::msg("the first world is not loaded"))
}

/// Whether an area with this name means a world that is about to be loaded. The dimensions of the first
/// world share its name, so the others of them go by their ids.
fn is_called(world: &GenWorldView<'_>, area: &str) -> bool {
    let (name, dimension) = (world.name(), world.dimension());
    let is = |other: &str| area.eq_ignore_ascii_case(other);
    // It is the first one that is loaded, with its dimensions.
    let first = World::find("minecraft:overworld").and_then(regions::folder);
    let is_first = first.is_ok_and(|folder| {
        let folder = Path::new(&folder);
        folder.iter().any(|part| part.eq_ignore_ascii_case(name))
    }) || World::find("minecraft:overworld").is_err();
    let is_overworld = dimension == "minecraft:overworld";
    (is(name) && (is_overworld || !is_first)) || (is_first && is(dimension))
}

/// Whether there is a folder where the server keeps a world of this name, or kept it earlier. It
/// would be loaded instead of a new world, with ground of its own.
fn has_folder(plugin: &Path, name: &str) -> bool {
    let world = World::find("minecraft:overworld");
    // Without an answer only the other place is looked at.
    let overworld = world.and_then(regions::folder).unwrap_or_default();
    // plugins/soulplots
    let Some(server) = plugin.parent().and_then(Path::parent) else {
        return false;
    };
    let beside = server
        .join(&overworld)
        .with_file_name(name.to_ascii_lowercase());
    server.join(name).exists() || (!overworld.is_empty() && beside.exists())
}

/// The ground of one world.
struct Ground(Arc<State<Blank>>);

impl ChunkGenerator for Ground {
    fn steps(&self) -> GenStepMask {
        GenStepMask {
            size: sdk::record_size::<GenStepMask>(),
            built_in: 0,
            // The server keeps biomes only from here: without terrain of its own it forgets those
            // of the step for biomes.
            plugin: gen_step::NOISE,
        }
    }

    fn step(&self, _: u32, chunks: &mut [GenChunkView<'_>]) -> Result<()> {
        let blank = self.0.get();
        for chunk in chunks {
            let (at, lowest) = (ChunkPos::new(chunk.x(), chunk.z()), chunk.min_y());
            let (blocks, biomes) = chunk.parts();
            blank.write(at, lowest, blocks);
            biomes.fill(blank.biome().get().into());
        }
        Ok(())
    }
}
