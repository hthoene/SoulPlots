//! The generator of plot worlds: [`Blank`] as Soulshale asks for it.
//!
//! Worlds name it `plugin:soulplots:<area>`; the area is in `worlds.toml`, and its world has the
//! same name. Blocks with data, such as chests and signs, stay without it: the server does not
//! make it for blocks of a generator.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::pos::ChunkPos;
use soulkit_server::sdk::abi::slots::{GenStepMask, gen_step};
use soulkit_server::sdk::abi::worlds::{WorldCreate, environment, world_create_flag as flag};
use soulkit_server::sdk::slots::{self, ChunkGenerator, GenChunkView, GenWorldView};
use soulkit_server::sdk::{self, Error, Result, Vec3, World, raw};
use soulkit_server::{Texts, by_target};
use soulplots_core::blank::Blank;
use soulplots_core::settings::{self, AreaSettings};

use crate::areas::Areas;
use crate::files::Files;

/// What worlds call the generator.
const NAME: &str = "soulplots";
/// WASM plugins cannot describe worlds.
const IS_POSSIBLE: bool = by_target(true, false);

/// The ground of all areas.
pub struct Grounds {
    areas: Areas,
    texts: Arc<Texts>,
    /// By the names of their areas in lower case.
    blanks: Mutex<BTreeMap<String, Arc<Blank>>>,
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
    pub fn load(areas: &Areas, texts: &Arc<Texts>) -> Result<Arc<Self>> {
        let grounds = Arc::new(Self {
            areas: areas.clone(),
            texts: Arc::clone(texts),
            blanks: Mutex::default(),
        });
        if IS_POSSIBLE {
            let asked = Arc::clone(&grounds);
            slots::generator(NAME, false, move |world| asked.generator(world))?;
        }
        Ok(grounds)
    }

    /// Loads the worlds of all areas that are not loaded, and makes those that do not exist: the
    /// server itself does not load worlds a plugin has made. Belongs into `enable`.
    pub fn load_worlds(&self) {
        let areas = self.files().areas();
        for name in areas.names() {
            if World::find(name).is_ok() {
                continue;
            }
            if !IS_POSSIBLE {
                let what = Message::new("setup.no-worlds");
                return self.log(settings::Areas::problem(name, None, what));
            }
            if !areas.is_ground_known(name) {
                let what = Message::new("setup.closed").arg(name.to_owned());
                self.log(settings::Areas::problem(name, None, what));
            } else if let Err(error) = self.load_world(name) {
                let what = Message::new("setup.not-loaded");
                let what = what.arg(name.to_owned()).arg(error.to_string());
                self.log(settings::Areas::problem(name, None, what));
            }
        }
    }

    fn load_world(&self, name: &str) -> Result<()> {
        // On the crossing of roads next to the middle of the world.
        let height = self.blank(name)?.surface(0, 0) + 1;
        let generator = format!("plugin:{NAME}:{name}");
        let world = WorldCreate {
            size: sdk::record_size::<WorldCreate>(),
            name: sdk::abi::Str::new(name),
            environment: environment::NORMAL,
            generator: sdk::abi::Str::new(&generator),
            seed: 0,
            flags: flag::NO_STRUCTURES | flag::SPAWN,
            dimension_type: sdk::abi::Str::new(""),
            spawn: Vec3 {
                x: 0.5,
                y: height.into(),
                z: 0.5,
            },
            spawn_yaw: 0.0,
        };
        raw::worlds::create(&world).map(drop)
    }

    /// The untouched ground of an area; an error if its settings are wrong or missing.
    pub fn blank(&self, area: &str) -> Result<Arc<Blank>> {
        let areas = self.files().areas();
        let settings = areas.get(area).filter(|_| areas.is_ground_known(area));
        let settings = settings.ok_or_else(|| Error::msg(format!("no usable area {area}")))?;
        self.make(area, settings)
    }

    fn make(&self, area: &str, settings: &AreaSettings) -> Result<Arc<Blank>> {
        let mut blanks = self.blanks.lock().unwrap_or_else(PoisonError::into_inner);
        let name = area.to_ascii_lowercase();
        if let Some(blank) = blanks.get(&name) {
            return Ok(Arc::clone(blank));
        }
        let blank = Blank::new(area, settings, self.files().tables()?);
        let blank = Arc::new(blank.map_err(|error| {
            self.log(error.problem(area));
            Error::msg(format!("the settings of area {area} are wrong"))
        })?);
        blanks.insert(name, Arc::clone(&blank));
        Ok(blank)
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
        let blank = self.make(area, settings)?;
        let (lowest, height) = (world.min_y(), world.height().cast_signed());
        let highest = lowest + height - 1;
        if blank.heights()[0] < lowest || blank.heights()[1] > highest {
            let what = Message::new("setup.world-heights");
            let what = what.arg(world.name().to_owned()).arg(lowest).arg(highest);
            return Err(refuse(what));
        }
        Ok(Box::new(Ground(blank)))
    }

    const fn files(&self) -> &Files {
        self.areas.files()
    }

    fn log(&self, problem: Problem) {
        self.texts.log(&[problem]);
    }
}

/// The ground of one world.
struct Ground(Arc<Blank>);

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
        for chunk in chunks {
            let (at, lowest) = (ChunkPos::new(chunk.x(), chunk.z()), chunk.min_y());
            let (blocks, biomes) = chunk.parts();
            self.0.write(at, lowest, blocks);
            biomes.fill(self.0.biome().get().into());
        }
        Ok(())
    }
}
