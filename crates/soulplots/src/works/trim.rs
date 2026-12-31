//! Removing the chunks of a world no plot needs, one region after another.
//!
//! A trim goes from step to step, each off the tick. The native build waits for the server in the step
//! that removes chunks; the WASM build must not wait and is told when they are gone. The server writes
//! the chunks of a region into a store before it removes them, so a crash leaves each one either there
//! or gone as a whole. The store of a region is deleted at once: nobody brings these chunks back, and
//! at most one region lies on the disk twice.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::vec;

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::by_target;
use soulkit_server::grants::Grant;
use soulkit_server::sdk::abi::trim::{trim_folder, trim_keep};
use soulkit_server::sdk::raw::trim;
use soulkit_server::sdk::trims::{self, TrimEnd, TrimTo};
use soulkit_server::sdk::{Ctx, Error, ErrorCode, Owner, WorldHandle, error, scheduler};
use soulplots_commands::Trimming;
use soulplots_core::store::Closed;
use soulplots_core::view::{Area, AreaNo, WorkNo};
use soulplots_core::work::{Spare, WorkError};

use super::Works;
use super::runner::world_of;
use crate::generator;
use crate::rights::key;

/// What the WASM build needs to remove chunks and to delete the store they go to.
const GRANTS: [Grant; 2] = [
    Grant {
        name: "trim.manage",
        without: "admin.trim.without",
    },
    Grant {
        name: "trim.delete",
        without: "admin.trim.without",
    },
];
/// How many ticks to wait for a server whose ticks are slow, and until the next look whether a work
/// is done.
const PAUSES: [u64; 2] = [20, 1];
/// Whether a call can wait for the world. In the sandbox the server would wait for the plugin
/// meanwhile, and refuses.
const CAN_WAIT: bool = by_target(true, false);
/// So much space stays free on the disk.
const RESERVE: u64 = 1 << 30;

/// The world that is being trimmed. One at a time: each waits for the disk most of the time.
#[derive(Debug, Default)]
pub struct Trims(Mutex<Option<Trimming>>);

/// One trim. It ends with this, whoever holds it.
struct Trim {
    works: Works,
    area: AreaNo,
    name: Arc<str>,
    world: WorldHandle,
    by: Option<u128>,
    /// The regions to come, and whether the free ground beside plots follows.
    left: vec::IntoIter<[i32; 2]>,
    renews: bool,
    /// Whether that has begun.
    is_renewing: bool,
    tally: Tally,
    _turn: Turn,
}

/// What has become of the chunks so far.
#[derive(Default)]
struct Tally {
    removed: u64,
    kept: u64,
    bytes: u64,
}

/// Why a trim ends early.
struct Halt(Message);

impl From<Closed> for Halt {
    fn from(error: Closed) -> Self {
        Self(error.into())
    }
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        Self(Message::text(error.to_string()))
    }
}

impl From<WorkError> for Halt {
    fn from(_: WorkError) -> Self {
        // It could be trimmed when this began.
        Self(Message::new("admin.trim.changed"))
    }
}

/// Lets others claim plots in a region again, whatever happens meanwhile.
struct Held {
    works: Works,
    area: AreaNo,
    lock: WorkNo,
}

impl Drop for Held {
    fn drop(&mut self) {
        let _: Result<(), Closed> = self.works.areas().change(|view| {
            view.end_trim(self.area, self.lock);
            Ok(())
        });
    }
}

/// Lets the next trim begin, even after a panic.
struct Turn(Works);

impl Drop for Turn {
    fn drop(&mut self) {
        *self.0.trims().now() = None;
    }
}

impl Trims {
    fn now(&self) -> MutexGuard<'_, Option<Trimming>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is being trimmed now.
    pub fn get(&self) -> Option<Trimming> {
        self.now().clone()
    }
}

/// Whether the generator with this id makes the ground of an area. A pattern is one the server repeats
/// for us.
pub fn makes(generator: &str, area: &str) -> bool {
    if generator == generator::PATTERN {
        return true;
    }
    let own = generator.strip_prefix("plugin:");
    let own = own.and_then(|own| own.strip_prefix(generator::NAME));
    own.is_some_and(|rest| match rest.strip_prefix(':') {
        Some(id) => id.is_empty() || id.eq_ignore_ascii_case(area),
        None => rest.is_empty(),
    })
}

type Chunks = Vec<[i32; 2]>;

/// What has become of the chunks of a region.
struct Gone {
    /// The store they are in; empty if there is none.
    store: String,
    results: Vec<u32>,
    removed: u64,
    /// So much smaller the files are.
    bytes: u64,
    /// Nobody knows it before the world is loaded again.
    is_unsettled: bool,
    /// Why not all of them were looked at.
    error: Option<String>,
}

impl Gone {
    fn of(world: WorldHandle, end: TrimEnd) -> Self {
        // By how much the files shrink nobody says, and the store has what was in them.
        let store = trim::run_info(world, &end.run);
        Self {
            bytes: store.map_or(0, |store| store.bytes),
            store: end.run,
            results: end.results,
            removed: end.changed,
            is_unsettled: end.gone,
            error: end.error.map(|error| error.to_string()),
        }
    }
}

/// Removes chunks and waits until they are gone.
fn remove(world: WorldHandle, chunks: &[[i32; 2]]) -> Result<Gone, Error> {
    let chunks: Vec<_> = chunks.iter().copied().map(pack).collect();
    let mut results = vec![trim_keep::NONE; chunks.len()];
    let store = trim::run_create(world)?;
    let removed = trim::remove_chosen(world, &store, &chunks, &mut results);
    let (gone, error) = match removed {
        Ok(gone) => (Some(gone), None),
        Err(error) => (None, Some(error.to_string())),
    };
    Ok(Gone {
        store,
        results,
        removed: gone.as_ref().map_or(0, |gone| gone.removed),
        bytes: gone.as_ref().map_or(0, |gone| gone.freed),
        is_unsettled: gone.is_some_and(|gone| gone.gone != 0),
        error,
    })
}

/// As the server takes it: x in the low 32 bits, z in the high ones.
fn pack([x, z]: [i32; 2]) -> i64 {
    i64::from(x) & 0xFFFF_FFFF | i64::from(z) << 32
}

/// The regions of a world with chunks on the disk.
fn regions(world: WorldHandle) -> Result<Vec<[i32; 2]>, Error> {
    let mut regions = Vec::new();
    trim::regions(world, trim_folder::REGION, &mut |region| {
        regions.push([region.x, region.z]);
    })?;
    Ok(regions)
}

/// Deletes the stores a crash has left behind. All of them are ours: the server shows no others but
/// those of its oldest versions, which name nobody.
fn tidy(world: WorldHandle) -> Result<(), Error> {
    for run in trim::runs(world)?.lines() {
        let facts = trim::run_read(world, run)?;
        let facts = String::from_utf8_lossy(&facts);
        if facts.contains(&format!("\"{}\"", env!("CARGO_PKG_NAME"))) {
            trim::run_remove(world, run)?;
        }
    }
    Ok(())
}

impl Works {
    /// Begins to remove the chunks of a world no plot needs. See
    /// [`Server::trim`](soulplots_commands::Server::trim).
    pub fn trim(&self, area: AreaNo, renews: bool, by: Option<u128>) -> Result<usize, Message> {
        let unsupported = || Message::new("admin.trim.unsupported");
        if let Some(grant) = GRANTS.iter().find(|grant| grant.is_missing()) {
            return Err(generator::needs(grant));
        }
        let view = self.areas().get();
        let world = world_of(&view, area).ok_or_else(|| Message::new("admin.trim.no-world"))?;
        let name = view.area(area).map(|area: &Area| Arc::clone(&area.name));
        let name = name.unwrap_or_default();
        let failed = |error: Error| match error.code() {
            ErrorCode::Unsupported => unsupported(),
            _ => Message::text(error.to_string()),
        };
        let generator = trim::generator(world).map_err(failed)?;
        // Up to beta.39 the server does not say so of a world that was made since its start.
        let is_augmented = view.area(area).is_some_and(|area| area.rules.is_augmented);
        if !is_augmented && generator.is_empty() && self.grounds().is_asked(&name) {
            return Err(unsupported());
        }
        let is_same = if is_augmented {
            generator.is_empty() && self.grounds().has_roads(&name)
        } else {
            makes(&generator, &name)
        };
        if !is_same {
            let line = Message::new("admin.trim.other-ground");
            return Err(line.arg(name.to_string()));
        }
        {
            let mut now = self.trims().now();
            if now.is_some() {
                return Err(Message::new("admin.trim.busy"));
            }
            *now = Some(Trimming {
                area: Arc::clone(&name),
                done: 0,
                all: 0,
            });
        }
        let turn = Turn(self.clone());
        // Only a server that can remove the chunks makes a store for them.
        let store = trim::run_create(world).map_err(failed)?;
        trim::run_remove(world, &store).map_err(failed)?;
        tidy(world).map_err(failed)?;
        let regions = regions(world).map_err(failed)?;
        let all = regions.len();
        if let Some(now) = &mut *self.trims().now() {
            now.all = all;
        }
        Trim {
            works: self.clone(),
            area,
            name,
            world,
            by,
            left: regions.into_iter(),
            renews,
            is_renewing: false,
            tally: Tally::default(),
            _turn: turn,
        }
        .soon()
        .map_err(|error| Message::text(error.to_string()))?;
        Ok(all)
    }
}

impl Trim {
    /// The next step, off the tick. While the plugin ends nobody takes it, and the trim is over.
    fn soon(self) -> Result<(), Error> {
        scheduler::run_concurrent(move || self.next()).map(drop)
    }

    /// The next step after so many ticks.
    fn later(self, ticks: u64) {
        // This fails only while the plugin ends.
        let _ = scheduler::run_on(Owner::Global, ticks, move |_| self.soon());
    }

    fn next(mut self) {
        if self.works.is_stopped() {
            // Nobody needs to hear of it.
            return;
        }
        if !self.is_loaded() {
            return self.fail(Message::new("admin.trim.unloaded"));
        }
        match trim::busy() {
            Ok(false) => {}
            Ok(true) => return self.later(PAUSES[0]),
            Err(error) => return self.fail(Halt::from(error).0),
        }
        let Some(region) = self.left.next() else {
            if !self.renews || self.is_renewing {
                return self.end(None);
            }
            // Only now, as the chunks around those it changes stay loaded for a while.
            self.is_renewing = true;
            match regions(self.world) {
                Ok(regions) => self.left = regions.into_iter(),
                Err(error) => return self.fail(Halt::from(error).0),
            }
            return self.later(0);
        };
        if self.is_renewing {
            return match self.renew(region) {
                Ok(work) => self.wait_for(work),
                Err(Halt(why)) => self.fail(why),
            };
        }
        match self.free(region) {
            Ok(None) => self.go_on(),
            Ok(Some((held, chunks))) => self.remove(held, chunks),
            Err(Halt(why)) => self.fail(why),
        }
    }

    /// A region is done.
    fn go_on(self) {
        if let Some(now) = &mut *self.works.trims().now() {
            now.done += 1;
        }
        // This fails only while the plugin ends.
        let _ = self.soon();
    }

    /// Keeps the chunks of a region free nobody needs; `None` if there are none.
    fn free(&self, at: [i32; 2]) -> Result<Option<(Held, Chunks)>, Halt> {
        if trim::world(self.world)?.free_bytes < RESERVE {
            return Err(Halt(Message::new("admin.trim.disk-full")));
        }
        let areas = self.works.areas();
        let Spare { lock, chunks } =
            areas.change(|view| Ok::<_, Halt>(view.trim(self.area, at)?))?;
        if chunks.is_empty() {
            return Ok(None);
        }
        let held = Held {
            works: self.works.clone(),
            area: self.area,
            lock,
        };
        Ok(Some((held, chunks)))
    }

    /// Has the server remove these chunks, and goes on when they are gone.
    fn remove(self, held: Held, chunks: Chunks) {
        let works = self.works.clone();
        // A plot that was given up just now would have its owner back after a crash, but not its
        // ground.
        let go = move || {
            if CAN_WAIT {
                match remove(self.world, &chunks) {
                    Ok(gone) => self.removed(&gone, held),
                    Err(error) => self.fail(Halt::from(error).0),
                }
            } else {
                self.order(held, &chunks);
            }
        };
        works.areas().files().saved(Box::new(move |_| {
            // Others wait for the file as well. This fails only while the plugin ends.
            let _ = scheduler::run_concurrent(go);
        }));
    }

    /// The same without a wait: the server says when it is done.
    fn order(self, held: Held, chunks: &[[i32; 2]]) {
        let world = self.world;
        let chunks: Vec<_> = chunks.iter().map(|&[x, z]| (x, z)).collect();
        let trim = Arc::new(Mutex::new(Some(self)));
        let take =
            |trim: &Mutex<Option<Self>>| trim.lock().unwrap_or_else(PoisonError::into_inner).take();
        let waits = Arc::clone(&trim);
        // The server itself notes whose store it is.
        let begun = trims::remove_chosen(world, TrimTo::New("{}"), &chunks, move |_, end| {
            let Some(trim) = take(&waits) else {
                return Ok(());
            };
            // The store is deleted off the tick.
            let gone = move || trim.removed(&Gone::of(world, end), held);
            scheduler::run_concurrent(gone).map(drop)
        });
        if let Err(error) = begun
            && let Some(trim) = take(&trim)
        {
            trim.fail(Halt::from(error).0);
        }
    }

    fn removed(mut self, gone: &Gone, held: Held) {
        if gone.is_unsettled {
            // What it left behind is settled when the world is loaded again.
            return self.fail(Message::new("admin.trim.unloaded"));
        }
        let discarded = if gone.store.is_empty() {
            Ok(())
        } else {
            trim::run_remove(self.world, &gone.store)
        };
        self.tally.removed += gone.removed;
        self.tally.bytes += gone.bytes;
        if let Some(why) = &gone.error {
            return self.fail(Message::text(why.clone()));
        }
        let is_kept = |keep: &&u32| ![trim_keep::NONE, trim_keep::MISSING].contains(keep);
        self.tally.kept += gone.results.iter().filter(is_kept).count() as u64;
        drop(held);
        match discarded {
            Ok(()) => self.go_on(),
            Err(error) => self.fail(Halt::from(error).0),
        }
    }

    /// Makes the free ground of a region anew, as a work that also goes on after a crash: only there
    /// nobody can claim a plot meanwhile.
    fn renew(&self, at: [i32; 2]) -> Result<Option<WorkNo>, Halt> {
        let areas = self.works.areas();
        areas.change(|view| Ok::<_, Halt>(view.renew_unowned(self.area, at, self.by)?))
    }

    /// Goes on as soon as a work is done.
    fn wait_for(self, work: Option<WorkNo>) {
        let is_open = |work| {
            let view = self.works.areas().get();
            let work = view.works().get(work);
            work.is_some_and(|work| !work.is_settled())
        };
        if !work.is_some_and(is_open) {
            // This fails only while the plugin ends.
            return drop(self.soon());
        }
        if self.works.is_stopped() {
            return;
        }
        if !self.is_loaded() {
            return self.fail(Message::new("admin.trim.unloaded"));
        }
        let wait = move |_: &Ctx<'_>| {
            self.wait_for(work);
            Ok(())
        };
        let _ = scheduler::run_on(Owner::Global, PAUSES[1], wait);
    }

    fn is_loaded(&self) -> bool {
        let world = world_of(&self.works.areas().get(), self.area);
        world.is_some_and(|world| key(world) == key(self.world))
    }

    fn fail(self, why: Message) {
        self.end(Some(why));
    }

    /// Tells whoever has begun it.
    fn end(self, why: Option<Message>) {
        if why.is_some() && self.works.is_stopped() {
            // The server stops, so the world is gone. That is no mistake, and nobody needs to hear of it.
            return;
        }
        let Tally {
            removed,
            kept,
            bytes,
        } = self.tally;
        let (removed, name) = (removed.to_string(), self.name.to_string());
        let mut lines = Vec::new();
        if let Some(mut why) = why {
            if !self.is_loaded() {
                why = Message::new("admin.trim.unloaded");
            }
            let texts = self.works.texts();
            error!("{name} is not trimmed further: {}", texts.plain(&why));
            let line = Message::new("admin.trim.ended").arg(name).arg(why);
            lines.push(line.arg(removed).tone(Tone::Error));
        } else {
            let line = Message::new("admin.trim.done").arg(name).arg(removed);
            lines.push(line.arg((bytes >> 20).to_string()));
        }
        if kept > 0 {
            lines.push(Message::new("admin.trim.kept").arg(kept.to_string()));
        }
        let whose = self.by.map_or(Sender::Console, Sender::Player);
        self.works.texts().send(whose, lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::unpack;

    #[test]
    fn chunks_are_packed_with_their_signs() {
        for chunk in [[0, 0], [-3, 2], [5, -1], [i32::MIN, i32::MAX]] {
            assert_eq!(unpack(pack(chunk)), chunk);
        }
    }

    #[test]
    fn only_the_generator_of_the_area_counts() {
        for (generator, is_it) in [
            ("plugin:soulplots:town", true),
            ("plugin:soulplots:Town", true),
            ("plugin:soulplots", true),
            ("plugin:soulplots:city", false),
            ("plugin:soulplotsx:town", false),
            ("plugin:bukkit:town", false),
            ("pattern", true),
            ("", false),
        ] {
            assert_eq!(makes(generator, "town"), is_it, "{generator}");
        }
    }
}
