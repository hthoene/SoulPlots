//! The generator of plot worlds: [`Blank`] as Soulshale asks for it.
//!
//! Worlds name it `plugin:soulplots:<area>`; the area is in `worlds.toml`, and its world has the
//! same name. Blocks with data, such as chests and signs, are left out: the server does not
//! make it for blocks of a generator. [`fresh`](crate::fresh) puts them in.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit::pos::ChunkPos;
use soulkit_protect::State;
use soulkit_protect_server::Wake;
use soulkit_server::sdk::abi::slots::{GenStepMask, gen_step};
use soulkit_server::sdk::abi::worlds::world_create_flag as flag;
use soulkit_server::sdk::slots::{self, ChunkGenerator, GenChunkView, GenWorldView};
use soulkit_server::sdk::{self, Error, NewWorld, Result, Vec3, World, WorldHandle};
use soulkit_server::{Texts, by_target};
use soulplots_core::blank::Blank;
use soulplots_core::schematic;
use soulplots_core::settings::{self, AreaSettings};

use crate::areas::Areas;
use crate::files::Files;
use crate::fresh::NewChunks;
use crate::regions;
use crate::rights::key;

/// What worlds call the generator.
pub const NAME: &str = "soulplots";
/// WASM plugins cannot describe worlds.
pub const IS_POSSIBLE: bool = by_target(true, false);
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
            loaded: Default::default(),
            new_chunks,
        });
        if IS_POSSIBLE {
            let asked = Arc::clone(&grounds);
            slots::Generator::named(NAME)
                .standalone_chunks()
                .register(move |world| asked.generator(world))?;
        }
        Ok(grounds)
    }

    /// Loads the worlds of all areas that are not loaded, and makes those that do not exist: the
    /// server itself does not load worlds a plugin has made. Belongs into `enable`.
    pub fn load_worlds(&self) {
        let areas = self.files().areas();
        let view = self.areas.get();
        for name in areas.names() {
            if areas.get(name).is_none_or(AreaSettings::is_partial) || World::find(name).is_ok() {
                continue;
            }
            if !IS_POSSIBLE {
                let what = Message::new("setup.no-worlds");
                return self.log(settings::Areas::problem(name, None, what));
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

    /// Adds an area. One with a world of its own waits until that is there. Touches files, and must
    /// not run within a tick.
    pub fn add(&self, name: &str, settings: &AreaSettings) -> std::result::Result<(), Message> {
        let own = || name.to_owned();
        if !settings.is_partial() && has_folder(self.files().home(), name) {
            return Err(Message::new("setup.folder-there").arg(own()));
        }
        self.areas.add(name, settings)?;
        if settings.is_partial() {
            if let Ok(world) = World::find(settings.world_of(name)) {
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

    /// The areas of a world that was loaded count now.
    pub fn loaded(&self) {
        let (lock, loaded) = &self.loaded;
        drop(lock.lock().unwrap_or_else(PoisonError::into_inner));
        loaded.notify_all();
    }

    fn load_world(&self, name: &str) -> Result<()> {
        // On the crossing of roads next to the middle of the world.
        let height = self.blank(name)?.surface(0, 0) + 1;
        let generator = format!("plugin:{NAME}:{name}");
        let spawn = Vec3 {
            x: 0.5,
            y: height.into(),
            z: 0.5,
        };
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
        areas.get(&area.name).filter(|area| !area.is_partial())?;
        Some(self.blanks().get(&area.name.to_ascii_lowercase())?.get())
    }

    /// Reads the schematics of an area again. New chunks have them from now on, and roads that are
    /// made anew. Touches files.
    pub fn renew(&self, area: &str) -> Result<()> {
        let areas = self.files().areas();
        let gone = || Error::msg(format!("no usable area {area}"));
        let settings = areas.get(area).filter(|_| areas.is_ground_known(area));
        let settings = settings.ok_or_else(gone)?;
        let state = self.make(area, settings)?;
        let next = self.build(area, settings)?;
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
        let blank = self.build(area, settings)?;
        if blank.has_contents() {
            self.new_chunks.wake(|_| true);
        }
        let blank = Arc::new(State::new(blank));
        blanks.insert(name, Arc::clone(&blank));
        Ok(blank)
    }

    /// The ground with its schematics. One that cannot be used is an error: without it wrong chunks
    /// would be made.
    fn build(&self, area: &str, settings: &AreaSettings) -> Result<Blank> {
        let files = self.files();
        let (tables, common) = (files.tables()?, files.settings());
        let blank = Blank::new(area, settings, &tables).map_err(|error| {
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
        if areas.get(area).is_some_and(AreaSettings::is_partial) {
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
