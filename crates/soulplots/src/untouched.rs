//! Chunks no claimed plot needs, left out of the saves as long as they are as the generator made them
//! (`chunk-processor.auto-trim`). When they unload, everything in them is gone, and the generator makes
//! them again.
//!
//! So a chunk is saved again before anything in it can get lost:
//!
//! | What changes it | When it is noticed |
//! |---|---|
//! | plots, works, settings | with the new state of the plots |
//! | players, new beings and items, SoulEdit | in the event or question about it |
//! | anything else: other plugins, commands, beings that walk in | in rounds of [`ROUND`] steps, each chunk once per round |
//! | whatever has slipped through | in a last look once nobody can reach the chunk any more, before its world unloads and before the plugin ends |
//!
//! A look compares blocks, biomes, data and beings with what the generator would make.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use soulkit::pos::{BlockBox, ChunkPos};
use soulkit_protect::State;
use soulkit_server::sdk::abi::Aabb;
use soulkit_server::sdk::abi::events::interact;
use soulkit_server::sdk::chunk::{BiomeDetail, Biomes, ChunkRead, ChunkSections};
use soulkit_server::sdk::event::{
    BlockBreak, BlockPlace, ChunkLoad, ChunkUnload, EntitiesUnload, EntitySpawn, PlayerBucket,
    PlayerInteract,
};
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{ChunkCapture, ErrorCode, WorldHandle, error, raw, warn};
use soulkit_server::{by_target, worlds};
use soulplots_core::blank::{Blank, Made};
use soulplots_core::view::{View, WorldKey};

use crate::generator::Grounds;
use crate::handler::{Handlers, Topic};
use crate::rights::key;

/// Ticks between two steps of a round.
const PAUSE: u64 = 4;
/// Steps of a round: 30 seconds, as long as the server itself waits before it writes changes down.
const ROUND: usize = 150;
/// So many chunks around a player are saved when the plugin ends: people drop things as they are
/// disconnected, and go on building when only the plugin has ended, by an error of its own.
const NEAR: i32 = 2;
/// Where the game can have beings at all.
const HEIGHT: [f64; 2] = [-1024.0, 1024.0];
/// The layer for WASM has no such call.
const IS_POSSIBLE: bool = by_target(true, false);

type Chunk = [i32; 2];

/// The chunks that are not saved. Copies share them.
#[derive(Clone)]
pub struct Untouched(Arc<Inner>);

struct Inner {
    state: Arc<State<View>>,
    grounds: OnceLock<Arc<Grounds>>,
    worlds: Mutex<HashMap<WorldKey, Marks>>,
    /// How many chunks there are in all worlds. Mostly none, and then nothing else is asked.
    count: AtomicUsize,
    /// Somebody is about to go through all of them.
    is_due: AtomicBool,
    /// The server cannot do it, and the console knows.
    is_refused: AtomicBool,
    /// Memory for looks at chunks, for the next one.
    desks: Mutex<Vec<Desk>>,
}

#[derive(Default)]
struct Marks {
    chunks: HashMap<Chunk, Mark>,
    /// What is left of this round.
    round: Vec<Chunk>,
    is_watched: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Mark {
    /// Whether beings have gone into the chunk's data since, where nobody finds them any more.
    has_beings: bool,
    /// How often nobody could reach it any more. It unloads a while after the last time, and until then
    /// nothing in it changes.
    left: u32,
    /// Whether it was as it was made the last time.
    is_same: bool,
}

/// A chunk as it was at one moment, and if it was one at which it was left, which.
type Taken = (Chunk, ChunkCapture, Option<u32>);

/// What a look at a chunk needs.
#[derive(Default)]
struct Desk {
    made: Made,
    found: ChunkSections,
}

impl fmt::Debug for Untouched {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.0.count.load(Ordering::Relaxed);
        f.debug_tuple("Untouched").field(&count).finish()
    }
}

/// All of them run last, so that they see what other plugins have prevented or done.
pub fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    let (last, topic) = (Priority::MONITOR, Topic::Untouched);
    handlers.add_at::<ChunkLoad>(last, topic, |plugin, ctx, event| {
        if event.generated() {
            let untouched = &plugin.rights.untouched;
            untouched.leave_out(ctx, event.world(), [event.x(), event.z()]);
        }
    })?;
    handlers.add_at::<EntitiesUnload>(last, topic, |plugin, ctx, event| {
        let untouched = &plugin.rights.untouched;
        let (world, chunk) = (event.world(), [event.x(), event.z()]);
        if event.entities().is_empty() {
            untouched.leave(ctx, world, chunk);
        } else {
            untouched.fill(ctx, world, chunk);
        }
    })?;
    handlers.add_at::<ChunkUnload>(last, topic, |plugin, ctx, event| {
        let untouched = &plugin.rights.untouched;
        untouched.last_look(ctx, event.world(), [event.x(), event.z()]);
    })?;
    handlers.add_at::<BlockPlace>(last, topic, |plugin, ctx, event| {
        plugin
            .rights
            .untouched
            .touch(ctx, event.world(), event.pos());
    })?;
    handlers.add_at::<BlockBreak>(last, topic, |plugin, ctx, event| {
        plugin
            .rights
            .untouched
            .touch(ctx, event.world(), event.pos());
    })?;
    handlers.add_at::<PlayerBucket>(last, topic, |plugin, ctx, event| {
        plugin
            .rights
            .untouched
            .touch(ctx, event.world(), event.pos());
    })?;
    handlers.add_at::<PlayerInteract>(last, topic, |plugin, ctx, event| {
        if event.action() == interact::USE_ON_BLOCK {
            plugin
                .rights
                .untouched
                .touch(ctx, event.world(), event.pos());
        }
    })?;
    // Also what players drop and what falls out of blocks.
    handlers.add_at::<EntitySpawn>(last, topic, |plugin, ctx, event| {
        let at = event.at();
        let block = worlds::sdk_block(worlds::block(at.pos));
        plugin.rights.untouched.touch(ctx, at.world, block);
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
            desks: Mutex::default(),
        }))
    }

    /// What chunks look like. Without it none is left out.
    pub fn compare_with(&self, grounds: Arc<Grounds>) {
        self.0.grounds.get_or_init(|| grounds);
    }

    fn worlds(&self) -> MutexGuard<'_, HashMap<WorldKey, Marks>> {
        self.0.worlds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_empty(&self) -> bool {
        self.0.count.load(Ordering::Acquire) == 0
    }

    fn has(&self, world: WorldHandle, chunk: Chunk) -> bool {
        let worlds = self.worlds();
        let marks = worlds.get(&key(world));
        marks.is_some_and(|marks| marks.chunks.contains_key(&chunk))
    }

    /// Notes a chunk; answers whether somebody has to begin with the rounds of its world.
    fn note(&self, world: WorldHandle, chunk: Chunk) -> bool {
        let mut worlds = self.worlds();
        let marks = worlds.entry(key(world)).or_default();
        if marks.chunks.insert(chunk, Mark::default()).is_none() {
            self.0.count.fetch_add(1, Ordering::AcqRel);
        }
        !std::mem::replace(&mut marks.is_watched, true)
    }

    fn forget(&self, world: WorldHandle, chunk: Chunk) {
        let mut worlds = self.worlds();
        let marks = worlds.get_mut(&key(world));
        if marks.is_some_and(|marks| marks.chunks.remove(&chunk).is_some()) {
            self.0.count.fetch_sub(1, Ordering::AcqRel);
        }
    }

    /// Changes what is known of a chunk, if it is noted.
    fn change<R>(
        &self,
        world: WorldHandle,
        chunk: Chunk,
        change: impl FnOnce(&mut Mark) -> R,
    ) -> Option<R> {
        let mut worlds = self.worlds();
        let mark = worlds.get_mut(&key(world))?.chunks.get_mut(&chunk);
        mark.map(change)
    }

    /// Leaves a chunk that has just been made out of the saves, if nobody needs it.
    fn leave_out(&self, ctx: &Ctx<'_>, world: WorldHandle, chunk: Chunk) {
        let blank = self.0.grounds.get().and_then(|it| it.of_world(world));
        let is_plain = blank.is_some_and(|blank| blank.is_plain(pos(chunk)));
        if !IS_POSSIBLE || !is_plain || self.0.is_refused.load(Ordering::Relaxed) {
            return;
        }
        // Noted first: whoever changes the plots meanwhile finds it, or it is seen here.
        let is_first = self.note(world, chunk);
        if is_first {
            self.watch(world);
        }
        if !self.0.state.get().is_spare(key(world), chunk) {
            // The mark may be there from before.
            self.save(ctx, world, &[chunk]);
            return;
        }
        let [x, z] = chunk;
        match ctx.world(world).set_chunk_persistent(x, z, false) {
            Ok(true) => {}
            // The server has it on the disk already.
            Ok(false) => self.forget(world, chunk),
            // The game has loaded it in the middle of something.
            Err(e) if e.code() == ErrorCode::WrongOwner => {
                let this = self.clone();
                run(world, move |ctx| {
                    if ctx.world(world).is_chunk_loaded(x, z).unwrap_or(false) {
                        this.leave_out(ctx, world, chunk);
                    }
                });
            }
            Err(e) => {
                self.forget(world, chunk);
                match e.code() {
                    ErrorCode::NotLoaded => {}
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

    /// Has these chunks saved from now on, with everything in them.
    fn save(&self, ctx: &Ctx<'_>, world: WorldHandle, chunks: &[Chunk]) {
        let mut later = Vec::new();
        for &chunk in chunks.iter().filter(|chunk| self.has(world, **chunk)) {
            let [x, z] = chunk;
            match ctx.world(world).set_chunk_persistent(x, z, true) {
                Ok(_) => self.forget(world, chunk),
                Err(e) if e.code() == ErrorCode::NotLoaded => self.forget(world, chunk),
                Err(e) if e.code() == ErrorCode::WrongOwner => later.push(chunk),
                // It stays noted, so it is tried again.
                Err(e) => error!("chunk {x} {z} is not saved yet although it has changed: {e}"),
            }
        }
        self.save_soon(world, later);
    }

    /// The same in the next tick of the world, from any thread.
    pub fn save_soon(&self, world: WorldHandle, mut chunks: Vec<Chunk>) {
        if self.is_empty() {
            return;
        }
        chunks.retain(|chunk| self.has(world, *chunk));
        if !chunks.is_empty() {
            let this = self.clone();
            run(world, move |ctx| this.save(ctx, world, &chunks));
        }
    }

    /// Something is about to change at a block.
    fn touch(&self, ctx: &Ctx<'_>, world: WorldHandle, at: soulkit_server::sdk::BlockPos) {
        if !self.is_empty() {
            self.save(ctx, world, &[[at.x >> 4, at.z >> 4]]);
        }
    }

    /// Somebody may change something in a box.
    pub fn touch_box(&self, world: WorldHandle, within: &BlockBox) {
        if self.is_empty() {
            return;
        }
        let [low, high] = [within.min(), within.max()].map(|at| [at.x >> 4, at.z >> 4]);
        let is_in = |chunk: &Chunk| (0..2).all(|at| (low[at]..=high[at]).contains(&chunk[at]));
        self.save_soon(world, self.of(world).into_iter().filter(is_in).collect());
    }

    fn of(&self, world: WorldHandle) -> Vec<Chunk> {
        let worlds = self.worlds();
        let marks = worlds.get(&key(world));
        marks.map_or_else(Vec::new, |marks| marks.chunks.keys().copied().collect())
    }

    /// Beings are about to go into the data of a chunk.
    fn fill(&self, ctx: &Ctx<'_>, world: WorldHandle, chunk: Chunk) {
        if self.is_empty() {
            return;
        }
        self.change(world, chunk, |mark| mark.has_beings = true);
        self.save(ctx, world, &[chunk]);
    }

    /// Nobody can reach a chunk any more, and it unloads in a while: it is looked at beside the tick
    /// until then.
    fn leave(&self, ctx: &Ctx<'_>, world: WorldHandle, chunk: Chunk) {
        if self.is_empty() {
            return;
        }
        let left = self.change(world, chunk, |mark| {
            mark.is_same = false;
            mark.left = mark.left.wrapping_add(1);
            mark.left
        });
        if left.is_some()
            && let Some(capture) = take(ctx, world, chunk)
        {
            self.compare(world, vec![(chunk, capture, left)]);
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
            let worlds: Vec<_> = this.worlds().keys().copied().collect();
            for world in worlds {
                let needed = |chunk: &Chunk| !view.is_spare(world, *chunk);
                let chunks = this.of(handle(world)).into_iter().filter(needed);
                this.save_soon(handle(world), chunks.collect());
            }
        };
        if let Err(e) = scheduler::run_async(look) {
            self.0.is_due.store(false, Ordering::Release);
            error!("chunks of new plots are saved only with the next change: {e}");
        }
    }

    /// Goes on with the round of a world after a pause, as long as chunks are left out there.
    fn watch(&self, world: WorldHandle) {
        let this = self.clone();
        let step = move |ctx: &Ctx<'_>| {
            this.step(ctx, world);
            Ok(())
        };
        if let Err(e) = scheduler::run_on(Owner::World(world), PAUSE, step) {
            if let Some(marks) = self.worlds().get_mut(&key(world)) {
                marks.is_watched = false;
            }
            error!("chunks of plots are looked at only when they unload: {e}");
        }
    }

    fn step(&self, ctx: &Ctx<'_>, world: WorldHandle) {
        let chunks = {
            let mut worlds = self.worlds();
            let Some(marks) = worlds.get_mut(&key(world)) else {
                return;
            };
            if marks.chunks.is_empty() {
                worlds.remove(&key(world));
                return;
            }
            if marks.round.is_empty() {
                marks.round = marks.chunks.keys().copied().collect();
            }
            let count = marks.chunks.len().div_ceil(ROUND);
            let from = marks.round.len().saturating_sub(count);
            let mut chunks = marks.round.split_off(from);
            chunks.retain(|chunk| marks.chunks.contains_key(chunk));
            chunks
        };
        let (mut captures, mut changed) = (Vec::new(), Vec::new());
        for chunk in chunks {
            match look(ctx, world, chunk) {
                Some(capture) => captures.push((chunk, capture, None)),
                None => changed.push(chunk),
            }
        }
        self.save(ctx, world, &changed);
        self.watch(world);
        if !captures.is_empty() {
            self.compare(world, captures);
        }
    }

    /// Compares chunks with the ground beside the tick, and has those saved that have changed.
    fn compare(&self, world: WorldHandle, captures: Vec<Taken>) {
        let this = self.clone();
        let compare = move || {
            let blank = this.0.grounds.get().and_then(|it| it.of_world(world));
            let mut changed = Vec::new();
            for (chunk, capture, left) in captures {
                let is_same = |blank| this.is_as_made(blank, world, chunk, &capture);
                if !blank.as_deref().is_some_and(is_same) {
                    changed.push(chunk);
                } else if let Some(left) = left {
                    // Somebody may have been there again since.
                    this.change(world, chunk, |mark| mark.is_same = mark.left == left);
                }
            }
            this.save_soon(world, changed);
        };
        if let Err(e) = scheduler::run_async(compare) {
            error!("chunks of plots are looked at only when they unload: {e}");
        }
    }

    /// The chunk is about to unload: it is saved after all unless it is as it was made. Then it stays
    /// noted, as somebody may need it again before it has gone, and the mark is still on it. The next
    /// round forgets it otherwise.
    fn last_look(&self, ctx: &Ctx<'_>, world: WorldHandle, chunk: Chunk) {
        if self.is_empty() {
            return;
        }
        let Some(mark) = self.change(world, chunk, |mark| *mark) else {
            return;
        };
        let is_same = || {
            let blank = self.0.grounds.get()?.of_world(world)?;
            let capture = look(ctx, world, chunk)?;
            Some(self.is_as_made(&blank, world, chunk, &capture))
        };
        let is_spare = !mark.has_beings && self.0.state.get().is_spare(key(world), chunk);
        if is_spare && (mark.is_same || is_same() == Some(true)) {
            return;
        }
        let [x, z] = chunk;
        match ctx.world(world).set_chunk_persistent(x, z, true) {
            Ok(_) => self.forget(world, chunk),
            Err(e) => error!("what has changed in chunk {x} {z} is lost: {e}"),
        }
    }

    /// A world is about to unload.
    pub fn leave_world(&self, ctx: &Ctx<'_>, world: WorldHandle) {
        for chunk in self.of(world) {
            self.last_look(ctx, world, chunk);
            self.forget(world, chunk);
        }
        self.worlds().remove(&key(world));
    }

    /// The plugin ends, and nobody looks at the chunks any more: what has changed and what is near players
    /// is saved. Mostly the server stops, and then all of them would be too many.
    pub fn end(&self, ctx: &Ctx<'_>) {
        if self.is_empty() {
            return;
        }
        let players = Player::positions().unwrap_or_default();
        let worlds: Vec<_> = self.worlds().keys().copied().collect();
        for world in worlds {
            let here = players.iter().filter(|player| key(player.world) == world);
            let near: HashSet<Chunk> = here
                .flat_map(|player| {
                    let at = worlds::block(player.pos);
                    let around = -NEAR..=NEAR;
                    around.flat_map(move |x| {
                        (-NEAR..=NEAR).map(move |z| [(at.x >> 4) + x, (at.z >> 4) + z])
                    })
                })
                .collect();
            let near: Vec<_> = near.into_iter().collect();
            self.save(ctx, handle(world), &near);
            self.leave_world(ctx, handle(world));
        }
    }

    fn is_as_made(
        &self,
        blank: &Blank,
        world: WorldHandle,
        chunk: Chunk,
        capture: &ChunkCapture,
    ) -> bool {
        let desks = || self.0.desks.lock().unwrap_or_else(PoisonError::into_inner);
        let mut desk = desks().pop().unwrap_or_default();
        let is_same = desk.is_as_made(blank, world, chunk, capture);
        desks().push(desk);
        is_same.unwrap_or(false)
    }
}

impl Desk {
    fn is_as_made(
        &mut self,
        blank: &Blank,
        world: WorldHandle,
        chunk: Chunk,
        capture: &ChunkCapture,
    ) -> Result<bool> {
        let mut heights = 0..0;
        raw::worlds::info(world, &mut |info| {
            let low = info.min_y >> 4;
            heights = low..low + (info.height >> 4).cast_signed();
        })?;
        let read = ChunkRead::new().biomes(BiomeDetail::Cells);
        let Self { made, found } = self;
        capture.read(heights.clone(), read.block_entities(), found)?;
        if found.iter().len() != heights.len() || !found.block_entities()?.is_empty() {
            return Ok(false);
        }
        blank.make(pos(chunk), made);
        let mut palette = Vec::new();
        Ok(found.iter().all(|section| {
            palette.clear();
            palette.extend(section.palette().iter().map(|state| state.0));
            let biomes = section.biomes().is_some_and(|biomes| match biomes {
                Biomes::Cells(biomes) => made.has_biomes(biomes),
                Biomes::Blocks(biomes) => made.has_biomes(biomes),
            });
            let indices = section.indices().map(<[u16; 4096]>::as_slice);
            biomes && made.has_blocks(section.y(), &palette, indices.unwrap_or_default())
        }))
    }
}

/// The chunk as it is now; `None` if beings or data of other plugins are in it, or nobody knows.
fn look(ctx: &Ctx<'_>, world: WorldHandle, chunk: Chunk) -> Option<ChunkCapture> {
    let place = ctx.world(world);
    let [x, z] = chunk;
    let corner = |by: i32, y| Vec3 {
        x: f64::from((x + by) * 16),
        y,
        z: f64::from((z + by) * 16),
    };
    let whole = Aabb {
        min: corner(0, HEIGHT[0]),
        max: corner(1, HEIGHT[1]),
    };
    let player = Key::of("minecraft:player").ok()?.raw();
    let beings = place.entities_in(whole, Key::NONE).ok()?;
    // Those that only reach in from beside do not matter much: then it is saved without need.
    let is_empty = beings.iter().all(|being| being.kind == player);
    is_empty.then(|| take(ctx, world, chunk))?
}

/// The same without a question about beings.
fn take(ctx: &Ctx<'_>, world: WorldHandle, chunk: Chunk) -> Option<ChunkCapture> {
    let place = ctx.world(world);
    let [x, z] = chunk;
    let has_data = !place.chunk_data(x, z).data_keys().ok()?.is_empty();
    (!has_data).then(|| place.capture_chunk(x, z).ok())?
}

fn run(world: WorldHandle, task: impl FnOnce(&Ctx<'_>) + Send + 'static) {
    let task = move |ctx: &Ctx<'_>| {
        task(ctx);
        Ok(())
    };
    if let Err(e) = scheduler::run_on(Owner::World(world), 0, task) {
        // The last look still comes.
        error!("chunks of plots are looked at only when they unload: {e}");
    }
}

const fn handle(world: WorldKey) -> WorldHandle {
    WorldHandle {
        index: world.index,
        generation: world.generation,
    }
}

const fn pos([x, z]: Chunk) -> ChunkPos {
    ChunkPos::new(x, z)
}
