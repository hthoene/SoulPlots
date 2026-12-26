//! Removing the chunks of a world no plot needs, one region after another.
//!
//! The server takes that only from a thread of our own, because it waits for the disk and for ticks.
//! It writes the chunks of a region into a store before it removes them, so a crash leaves each one
//! either there or gone as a whole. The store of a region is deleted at once: nobody brings these
//! chunks back, and at most one region lies on the disk twice.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::abi::trim::{trim_folder, trim_keep};
use soulkit_server::sdk::raw::trim;
use soulkit_server::sdk::{Error, ErrorCode, WorldHandle, error};
use soulplots_commands::Trimming;
use soulplots_core::store::Closed;
use soulplots_core::view::{Area, AreaNo, WorkNo};
use soulplots_core::work::{Spare, WorkError};

use super::Works;
use super::runner::world_of;
use crate::generator;
use crate::rights::key;

/// How long to wait for a server whose ticks are slow, and how often to look whether a work is done.
const PAUSES: [Duration; 2] = [Duration::from_secs(1), Duration::from_millis(50)];
/// So much space stays free on the disk.
const RESERVE: u64 = 1 << 30;

/// The world that is being trimmed. One at a time: each waits for the disk most of the time.
#[derive(Debug, Default)]
pub struct Trims(Mutex<Option<Trimming>>);

/// One trim, on its thread.
struct Trim {
    works: Works,
    area: AreaNo,
    name: Arc<str>,
    world: WorldHandle,
    renews: bool,
    by: Option<u128>,
}

/// What has become of the chunks so far.
#[derive(Default)]
struct Tally {
    removed: u64,
    kept: u64,
    bytes: u64,
}

/// Why a trim ends early.
enum Halt {
    /// The plugin ends, and nobody needs to hear of it.
    Stopped,
    Failed(Message),
}

impl From<Closed> for Halt {
    fn from(error: Closed) -> Self {
        Self::Failed(error.into())
    }
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        Self::Failed(Message::text(error.to_string()))
    }
}

impl From<WorkError> for Halt {
    fn from(_: WorkError) -> Self {
        // It could be trimmed when this began.
        Self::Failed(Message::new("admin.trim.changed"))
    }
}

/// Lets others claim plots in a region again, whatever happens meanwhile.
struct Held<'a>(&'a Trim, WorkNo);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let Self(trim, lock) = self;
        let _: Result<(), Closed> = trim.works.areas().change(|view| {
            view.end_trim(trim.area, *lock);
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

/// As the server takes it: x in the low 32 bits, z in the high ones.
fn pack([x, z]: [i32; 2]) -> i64 {
    i64::from(x) & 0xFFFF_FFFF | i64::from(z) << 32
}

/// Whether the generator with this id makes the ground of an area.
pub fn makes(generator: &str, area: &str) -> bool {
    let own = generator.strip_prefix("plugin:");
    let own = own.and_then(|own| own.strip_prefix(generator::NAME));
    own.is_some_and(|rest| match rest.strip_prefix(':') {
        Some(id) => id.is_empty() || id.eq_ignore_ascii_case(area),
        None => rest.is_empty(),
    })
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
        // In the sandbox there are no worlds of plots, and no threads.
        if !generator::IS_POSSIBLE {
            return Err(unsupported());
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
        let trim = Trim {
            works: self.clone(),
            area,
            name,
            world,
            renews,
            by,
        };
        // It is not joined: at the end of the server it may wait for a tick that never comes, and the
        // server answers it that the world is gone.
        let thread = thread::Builder::new().name("soulplots-trim".to_owned());
        let begun = thread.spawn(move || {
            let turn = turn;
            trim.run(&regions, &turn);
        });
        begun.map_err(|error| Message::text(error.to_string()))?;
        Ok(all)
    }
}

impl Trim {
    fn run(&self, regions: &[[i32; 2]], turn: &Turn) {
        let mut tally = Tally::default();
        let end = self.all(regions, turn, &mut tally);
        let (removed, name) = (tally.removed.to_string(), self.name.to_string());
        let mut lines = Vec::new();
        match end {
            Err(Halt::Stopped) => return,
            Err(Halt::Failed(mut why)) => {
                if !self.is_loaded() {
                    why = Message::new("admin.trim.unloaded");
                }
                let texts = self.works.texts();
                error!("{name} is not trimmed further: {}", texts.plain(&why));
                let line = Message::new("admin.trim.ended").arg(name).arg(why);
                lines.push(line.arg(removed).tone(Tone::Error));
            }
            Ok(()) => {
                let line = Message::new("admin.trim.done").arg(name).arg(removed);
                let line = line.arg((tally.bytes >> 20).to_string());
                lines.push(line);
            }
        }
        if tally.kept > 0 {
            let line = Message::new("admin.trim.kept").arg(tally.kept.to_string());
            lines.push(line);
        }
        let whose = self.by.map_or(Sender::Console, Sender::Player);
        self.works.texts().send(whose, lines);
    }

    fn all(&self, all: &[[i32; 2]], turn: &Turn, tally: &mut Tally) -> Result<(), Halt> {
        for &region in all {
            self.rest()?;
            self.region(region, tally)?;
            if let Some(now) = &mut *turn.0.trims().now() {
                now.done += 1;
            }
        }
        if !self.renews {
            return Ok(());
        }
        // Only now, as the chunks around those it changes stay loaded for a while.
        for region in regions(self.world)? {
            self.rest()?;
            self.renew(region)?;
        }
        Ok(())
    }

    fn is_loaded(&self) -> bool {
        let world = world_of(&self.works.areas().get(), self.area);
        world.is_some_and(|world| key(world) == key(self.world))
    }

    /// Waits while ticks are slow. An error if there is nothing to go on with.
    fn rest(&self) -> Result<(), Halt> {
        loop {
            if self.works.is_stopped() {
                return Err(Halt::Stopped);
            }
            if !self.is_loaded() {
                return Err(Halt::Failed(Message::new("admin.trim.unloaded")));
            }
            if !trim::busy()? {
                return Ok(());
            }
            thread::sleep(PAUSES[0]);
        }
    }

    fn region(&self, at: [i32; 2], tally: &mut Tally) -> Result<(), Halt> {
        let world = self.world;
        if trim::world(world)?.free_bytes < RESERVE {
            return Err(Halt::Failed(Message::new("admin.trim.disk-full")));
        }
        let areas = self.works.areas();
        let Spare { lock, chunks } =
            areas.change(|view| Ok::<_, Halt>(view.trim(self.area, at)?))?;
        if chunks.is_empty() {
            return Ok(());
        }
        let _held = Held(self, lock);
        // A plot that was given up just now would have its owner back after a crash, but not its
        // ground.
        let (written, waits) = mpsc::channel();
        areas.files().saved(Box::new(move |_| {
            // Nobody may be waiting any more.
            let _ = written.send(());
        }));
        waits.recv().map_err(|_| Halt::Stopped)?;
        let chunks: Vec<_> = chunks.into_iter().map(pack).collect();
        let mut results = vec![trim_keep::NONE; chunks.len()];
        let store = trim::run_create(world)?;
        let removed = trim::remove_chosen(world, &store, &chunks, &mut results);
        if removed.as_ref().is_ok_and(|removed| removed.gone != 0) {
            // What it left behind is settled when the world is loaded again.
            return Err(Halt::Failed(Message::new("admin.trim.unloaded")));
        }
        let discarded = trim::run_remove(world, &store);
        let removed = removed?;
        discarded?;
        let is_kept = |keep: &&u32| ![trim_keep::NONE, trim_keep::MISSING].contains(keep);
        tally.kept += results.iter().filter(is_kept).count() as u64;
        tally.removed += removed.removed;
        tally.bytes += removed.freed;
        Ok(())
    }

    /// Makes the free ground of a region anew, as a work that also goes on after a crash, and waits
    /// for it: only there nobody can claim a plot meanwhile.
    fn renew(&self, at: [i32; 2]) -> Result<(), Halt> {
        let areas = self.works.areas();
        let begun =
            areas.change(|view| Ok::<_, Halt>(view.renew_unowned(self.area, at, self.by)?))?;
        let Some(work) = begun else {
            return Ok(());
        };
        let is_open = || {
            let view = areas.get();
            let work = view.works().get(work);
            work.is_some_and(|work| !work.is_settled())
        };
        while is_open() {
            thread::sleep(PAUSES[1]);
            self.rest()?;
        }
        Ok(())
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
            ("", false),
        ] {
            assert_eq!(makes(generator, "town"), is_it, "{generator}");
        }
    }
}
