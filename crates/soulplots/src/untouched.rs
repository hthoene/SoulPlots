//! Chunks no claimed plot needs, left out of the saves until something in them changes
//! (`chunk-processor.auto-trim`). The generator makes them again whenever they load.
//!
//! The server itself notices each change and saves the chunk from then on. What it cannot know is
//! that a chunk has to stay as it is because somebody has claimed a plot there: the settings the
//! generator follows may be others later. Such a chunk is saved with the new state of the plots.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use soulkit::pos::ChunkPos;
use soulkit_protect::State;
use soulkit_server::by_target;
use soulkit_server::sdk::event::{ChunkLoad, ChunkUnload};
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{ErrorCode, WorldHandle, error, warn};
use soulplots_core::view::{View, WorldKey};

use crate::generator::Grounds;
use crate::handler::{Handlers, Topic};
use crate::rights::key;

/// The layer for WASM has no such call.
const IS_POSSIBLE: bool = by_target(true, false);

/// So long after the event a chunk has gone, or somebody has needed it again.
const GONE_TICKS: u64 = 20;

type Chunk = [i32; 2];

/// The chunks that are not saved as long as nothing in them changes. Copies share them.
#[derive(Clone)]
pub struct Untouched(Arc<Inner>);

struct Inner {
    state: Arc<State<View>>,
    grounds: OnceLock<Arc<Grounds>>,
    /// Those that are loaded. In some something may have changed since.
    worlds: Mutex<HashMap<WorldKey, HashSet<Chunk>>>,
    /// How many chunks there are in all worlds. Mostly none, and then nothing else is asked.
    count: AtomicUsize,
    /// Somebody is about to go through all of them.
    is_due: AtomicBool,
    /// The server cannot do it, and the console knows.
    is_refused: AtomicBool,
}

impl fmt::Debug for Untouched {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.0.count.load(Ordering::Relaxed);
        f.debug_tuple("Untouched").field(&count).finish()
    }
}

pub fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    let topic = Topic::Untouched;
    // First: what others change in the chunk before counts as made by the generator.
    handlers.add_at::<ChunkLoad>(Priority::LOWEST, topic, |plugin, ctx, event| {
        if event.generated() {
            let untouched = &plugin.rights.untouched;
            untouched.leave_out(ctx, event.world(), [event.x(), event.z()]);
        }
    })?;
    handlers.add_at::<ChunkUnload>(Priority::MONITOR, topic, |plugin, _, event| {
        let untouched = &plugin.rights.untouched;
        untouched.unload(event.world(), [event.x(), event.z()]);
    })
}

impl Untouched {
    pub fn new(state: Arc<State<View>>) -> Self {
        Self(Arc::new(Inner {
            state,
            grounds: OnceLock::new(),
            worlds: Mutex::default(),
            count: AtomicUsize::new(0),
            is_due: AtomicBool::new(false),
            is_refused: AtomicBool::new(false),
        }))
    }

    /// Which chunks have only blocks. Without it none is left out.
    pub fn look_at(&self, grounds: Arc<Grounds>) {
        self.0.grounds.get_or_init(|| grounds);
    }

    fn worlds(&self) -> MutexGuard<'_, HashMap<WorldKey, HashSet<Chunk>>> {
        self.0.worlds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_empty(&self) -> bool {
        self.0.count.load(Ordering::Acquire) == 0
    }

    fn note(&self, world: WorldHandle, chunk: Chunk) {
        if self.worlds().entry(key(world)).or_default().insert(chunk) {
            self.0.count.fetch_add(1, Ordering::AcqRel);
        }
    }

    fn forget(&self, world: WorldHandle, chunk: Chunk) {
        if self.is_empty() {
            return;
        }
        let mut worlds = self.worlds();
        let chunks = worlds.get_mut(&key(world));
        if chunks.is_some_and(|chunks| chunks.remove(&chunk)) {
            self.0.count.fetch_sub(1, Ordering::AcqRel);
        }
    }

    /// A chunk is about to go. The server can still keep it, if somebody needs it again.
    fn unload(&self, world: WorldHandle, chunk: Chunk) {
        if self.is_empty() {
            return;
        }
        let this = self.clone();
        let look = move |ctx: &Ctx<'_>| {
            if !ctx.world(world).is_chunk_loaded(chunk[0], chunk[1])? {
                this.forget(world, chunk);
            }
            Ok(())
        };
        // This fails only while the plugin ends or the world goes.
        let _ = scheduler::run_on(Owner::World(world), GONE_TICKS, look);
    }

    /// Leaves a chunk that has just been made out of the saves, if nobody needs it.
    fn leave_out(&self, ctx: &Ctx<'_>, world: WorldHandle, chunk: Chunk) {
        let blank = self.0.grounds.get().and_then(|it| it.of_world(world));
        let [x, z] = chunk;
        let is_plain = blank.is_some_and(|blank| blank.is_plain(ChunkPos::new(x, z)));
        if !IS_POSSIBLE || !is_plain || self.0.is_refused.load(Ordering::Relaxed) {
            return;
        }
        // Noted first: whoever changes the plots meanwhile finds it, or it is seen here.
        self.note(world, chunk);
        if !self.0.state.get().is_spare(key(world), chunk) {
            return self.forget(world, chunk);
        }
        match ctx.world(world).save_chunk_from_first_change(x, z) {
            Ok(true) => {}
            Ok(false) => self.forget(world, chunk),
            Err(e) => {
                self.forget(world, chunk);
                match e.code() {
                    // The game has loaded it in the middle of an action, as for `/forceload`. It is
                    // saved as always: a later call would lose what that action changes.
                    ErrorCode::NotLoaded | ErrorCode::WrongOwner => {}
                    ErrorCode::Unsupported => self.refuse(),
                    _ => error!("chunk {x} {z} is saved although nobody needs it: {e}"),
                }
            }
        }
    }

    /// Tells once that the setting does nothing here.
    fn refuse(&self) {
        if !self.0.is_refused.swap(true, Ordering::Relaxed) {
            warn!(
                "chunk-processor.auto-trim does nothing: this Soulshale cannot leave chunks out of \
                 the saves for this build of SoulPlots"
            );
        }
    }

    /// The plots, works or settings are others now: what somebody needs is saved.
    pub fn follow(&self, view: &View) {
        if view.acting.skips_untouched && !IS_POSSIBLE {
            self.refuse();
        }
        if self.is_empty() || self.0.is_due.swap(true, Ordering::AcqRel) {
            return;
        }
        let this = self.clone();
        let look = move || {
            this.0.is_due.store(false, Ordering::Release);
            let view = this.0.state.get();
            let mut needed: HashMap<WorldKey, Vec<Chunk>> = HashMap::new();
            for (world, chunks) in &*this.worlds() {
                let chunks = chunks
                    .iter()
                    .filter(|chunk| !view.is_spare(*world, **chunk));
                needed.insert(*world, chunks.copied().collect());
            }
            for (world, chunks) in needed {
                this.save(world, chunks);
            }
        };
        if let Err(e) = scheduler::run_async(look) {
            self.0.is_due.store(false, Ordering::Release);
            error!("chunks of new plots are saved only with the next change: {e}");
        }
    }

    /// Has these chunks saved from now on, whether they change or not.
    fn save(&self, world: WorldKey, chunks: Vec<Chunk>) {
        if chunks.is_empty() {
            return;
        }
        let world = WorldHandle {
            index: world.index,
            generation: world.generation,
        };
        let this = self.clone();
        let task = move |ctx: &Ctx<'_>| {
            for [x, z] in chunks {
                match ctx.world(world).set_chunk_persistent(x, z, true) {
                    Err(e) if e.code() != ErrorCode::NotLoaded => {
                        // It stays noted, so the next change of the plots tries again.
                        error!("chunk {x} {z} of a plot is saved only once it changes: {e}");
                    }
                    _ => this.forget(world, [x, z]),
                }
            }
            Ok(())
        };
        if let Err(e) = scheduler::run_on(Owner::World(world), 0, task) {
            error!("chunks of new plots are saved only with the next change: {e}");
        }
    }

    /// A world is about to unload.
    pub fn leave_world(&self, world: WorldHandle) {
        if let Some(chunks) = self.worlds().remove(&key(world)) {
            self.0.count.fetch_sub(chunks.len(), Ordering::AcqRel);
        }
    }
}
