//! Plots and roads that become files, one after another.
//!
//! The engine copies the blocks between ticks, like everything on the ground; the file is written
//! in the background. Nothing is kept of it over a restart.

use std::collections::VecDeque;
use std::collections::hash_map::RandomState;
use std::fmt;
use std::fs;
use std::hash::BuildHasher as _;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use souledit_core::engine::{End, Progress, SessionId, Summary, Urgency};
use souledit_core::format::FormatError;
use souledit_world::{Listener, Order, Start, Work};
use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::Reply;
use soulkit_server::sdk::{Result, WorldHandle, error, scheduler, server};
use soulplots_commands::access::{self, Spot};
use soulplots_commands::{Export, ExportAnswer};
use soulplots_core::grid::PlotId;
use soulplots_core::schematic::{self, Copying, Name, Part, Task};
use soulplots_core::view::Area;

use crate::files;
use crate::generator::Grounds;
use crate::works::Works;

/// Far from the numbers of works.
const SESSION: u128 = 2 << 40;
/// The digits of a download's name that nobody can guess.
const DIGITS: usize = 32;
/// The seconds of a day.
const DAY: u64 = 24 * 60 * 60;

/// See the module. Copies share it.
#[derive(Clone)]
pub struct Archive(Arc<Inner>);

struct Inner {
    works: Works,
    grounds: Arc<Grounds>,
    waiting: Mutex<Waiting>,
}

#[derive(Default)]
struct Waiting {
    orders: VecDeque<Batch>,
    is_running: bool,
}

/// What one command has asked for.
struct Batch {
    left: VecDeque<Export>,
    done: Vec<std::result::Result<String, Message>>,
    answer: ExportAnswer,
    reply: Reply,
}

/// A part of the world on its way into a file.
struct Copied {
    area: Arc<str>,
    export: Export,
    part: Part,
    copying: Copying,
    batch: Batch,
}

/// Goes on when the engine is through.
struct Follow {
    archive: Archive,
    copied: Option<Copied>,
}

impl fmt::Debug for Archive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Archive").finish_non_exhaustive()
    }
}

impl fmt::Debug for Follow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Follow").finish_non_exhaustive()
    }
}

impl Listener for Follow {
    fn progress(&mut self, _: &Progress, _: usize) {}

    fn finished(&mut self, summary: &Summary) {
        let Some(copied) = self.copied.take() else {
            return;
        };
        let is_whole = summary.end == End::Done && summary.not_loaded == 0;
        if matches!(summary.end, End::Stopped) {
            return;
        }
        let archive = self.archive.clone();
        // This is within a tick.
        let next = move || archive.copied(copied, is_whole);
        if let Err(error) = scheduler::run_async(next) {
            error!("a schematic is not written: {error}");
        }
    }
}

impl Archive {
    pub fn new(works: Works, grounds: Arc<Grounds>) -> Self {
        Self(Arc::new(Inner {
            works,
            grounds,
            waiting: Mutex::default(),
        }))
    }

    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        let waiting = self.0.waiting.lock();
        waiting.unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes these files after those of earlier commands, and then answers.
    pub fn add(&self, files: Vec<Export>, answer: ExportAnswer, reply: Reply) -> Result<()> {
        let mut waiting = self.waiting();
        waiting.orders.push_back(Batch {
            done: Vec::with_capacity(files.len()),
            left: files.into(),
            answer,
            reply,
        });
        if !std::mem::replace(&mut waiting.is_running, true) {
            let this = self.clone();
            scheduler::run_async(move || this.next(None))
                .inspect_err(|_| waiting.is_running = false)?;
        }
        Ok(())
    }

    /// Goes on with these files, or with those of the next command. In the background.
    fn next(&self, mut batch: Option<Batch>) {
        loop {
            let Some(mut now) = batch.take().or_else(|| self.waiting().orders.pop_front()) else {
                let mut waiting = self.waiting();
                // Another one may have come in between.
                waiting.is_running = !waiting.orders.is_empty();
                if waiting.is_running {
                    continue;
                }
                return;
            };
            let Some(export) = now.left.pop_front() else {
                now.reply.send((now.answer)(now.done));
                continue;
            };
            let started = match &export {
                Export::Schematic(spot, _) | Export::Download(spot) | Export::World(spot) => {
                    self.copy(*spot, |spot, _| Part::Plot(spot.id))
                }
                Export::Roads(spot) => self.copy(*spot, |spot, low| Part::Sideroad(spot.id, low)),
            };
            match started {
                Ok(started) => return self.submit(started, export, now),
                Err(why) => {
                    now.done.push(Err(why));
                    batch = Some(now);
                }
            }
        }
    }

    /// What the engine needs to copy something.
    fn copy(
        &self,
        spot: Spot,
        part: impl FnOnce(Spot, i32) -> Part,
    ) -> std::result::Result<Started, Message> {
        let gone = || Message::new("file.no-plot").arg(spot.id.to_string());
        let not_read = |_| Message::new("file.not-read");
        let areas = self.0.works.areas();
        let view = areas.get();
        let area: &Area = view.area(spot.area).ok_or_else(gone)?;
        access::is_open(area)?;
        if area.locks.by(spot.id).is_some() {
            return Err(access::working(spot.id));
        }
        let world = view.world_of(spot.area);
        let world = world.ok_or_else(|| Message::new("file.not-loaded"))?;
        let blank = self.0.works.blank(area).map_err(not_read)?;
        let files = areas.files();
        let (tables, settings) = (files.tables().map_err(not_read)?, files.settings());
        let schematics = &settings.schematics;
        let part = part(spot, blank.roads_from(schematics.roads_from()));
        let most = schematics.most_bytes();
        let (copying, task) = Copying::new(part, area, &blank, &tables, most).ok_or_else(gone)?;
        Ok(Started {
            area: Arc::clone(&area.name),
            world: WorldHandle {
                index: world.index,
                generation: world.generation,
            },
            part,
            copying,
            task,
        })
    }

    fn submit(&self, started: Started, export: Export, batch: Batch) {
        let copied = Copied {
            area: started.area,
            export,
            part: started.part,
            copying: started.copying,
            batch,
        };
        let engine = match self.0.works.edits() {
            Ok(engine) => engine,
            Err(error) => {
                error!("a schematic is not written: {error}");
                return self.copied(copied, false);
            }
        };
        let is_road = !matches!(started.part, Part::Plot(_));
        engine.submit(Order {
            session: SessionId(SESSION),
            work: Work::Ready(Box::new(Start {
                whose: Sender::Console,
                world: started.world,
                urgency: Urgency::Bulk,
                operation: started.task.blocks,
                entities: started.task.beings,
                limit: None,
                generate: !is_road,
                allowed: None,
                forbidden: None,
                breaker: None,
                payment: None,
                updates: None,
                recorder: None,
            })),
            listener: Box::new(Follow {
                archive: self.clone(),
                copied: Some(copied),
            }),
        });
    }

    /// Writes what was copied, and goes on. In the background.
    fn copied(&self, copied: Copied, is_whole: bool) {
        let Copied {
            area,
            export,
            part,
            copying,
            mut batch,
        } = copied;
        let written = if is_whole {
            self.write(&area, &export, part, copying)
        } else {
            Err(Message::new("file.not-read"))
        };
        // The crossing belongs to the road.
        if let (Ok(_), Export::Roads(spot), Part::Sideroad(..)) = (&written, &export, part) {
            match self.copy(*spot, |spot, low| Part::Crossing(spot.id, low)) {
                Ok(started) => return self.submit(started, export, batch),
                Err(why) => batch.done.push(Err(why)),
            }
        } else {
            batch.done.push(written);
        }
        self.next(Some(batch));
    }

    fn write(
        &self,
        area: &str,
        export: &Export,
        part: Part,
        copying: Copying,
    ) -> std::result::Result<String, Message> {
        let files = self.0.works.areas().files();
        let settings = files.settings();
        let schematics = files.folder(&settings.paths.schematics);
        let downloads = files.folder(&settings.paths.downloads);
        let explain = |error: &FormatError| schematic::explain(error);
        let io = |error: io::Error| explain(&error.into());
        let tables = files.tables();
        let tables = tables.map_err(|_| Message::new("file.not-read"))?;
        let clip = copying.finish(part, &tables);
        let clip = clip.map_err(|missing| explain(&FormatError::NoContent(missing)))?;
        let (name, folder) = match (export, part) {
            (Export::Schematic(_, name), _) => (name.clone(), &schematics),
            (Export::Download(spot) | Export::World(spot), _) => {
                let days = u64::from(settings.downloads.keep_days);
                if days > 0 {
                    let most = Duration::from_secs(days * DAY);
                    tidy(&downloads, most).map_err(io)?;
                }
                let name = download_name(area, spot.id);
                let is_world = matches!(export, Export::World(_));
                let name = if is_world {
                    name.packed()
                } else {
                    name.written()
                };
                (name, &downloads)
            }
            (Export::Roads(_), Part::Crossing(..)) => {
                (schematic::road_file(area, "intersection"), &schematics)
            }
            (Export::Roads(_), _) => (schematic::road_file(area, "sideroad"), &schematics),
        };
        let path = name.below(folder);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(io)?;
        }
        let saved = if let Export::World(spot) = export {
            let game = server::version().map(|version| version.game);
            let title = schematic::Title {
                name: &format!("{area} {}_{}", spot.id.x, spot.id.z),
                game: &game.unwrap_or_default(),
            };
            schematic::save_world(&path, &clip, &tables, title, files::now_ms())
        } else {
            schematic::save(&path, &clip, &tables, files::now_ms())
        };
        saved.map_err(|error| explain(&error))?;
        if matches!(part, Part::Crossing(..)) {
            let renewed = self.0.grounds.renew(area);
            renewed.map_err(|error| Message::new("file.io").arg(error.to_string()))?;
        }
        Ok(name.text().to_owned())
    }
}

/// What [`Archive::copy`] has got ready.
struct Started {
    area: Arc<str>,
    world: WorldHandle,
    part: Part,
    copying: Copying,
    task: Task,
}

/// A name without an ending that is safe in an address and that nobody can guess.
fn download_name(area: &str, id: PlotId) -> Name {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let area = area.replace(|c| !is_plain(c), "_");
    // Each state has keys of its own from the system's source of randomness.
    let [high, low] = [0; 2].map(|_: u8| RandomState::new().hash_one(files::now_ms()));
    Name::of(&format!("{area}-{}_{}-{high:016x}{low:016x}", id.x, id.z))
}

/// Whether a file has a name of [`download_name`].
fn is_download(name: &str) -> bool {
    let token = name
        .strip_suffix(".schem")
        .or_else(|| name.strip_suffix(".zip"))
        .and_then(|name| name.rsplit_once('-'));
    token.is_some_and(|(_, token)| {
        token.len() == DIGITS && token.bytes().all(|digit| digit.is_ascii_hexdigit())
    })
}

/// Deletes downloads that are older than that.
fn tidy(folder: &Path, most: Duration) -> io::Result<()> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?;
        if !entry.file_name().to_str().is_some_and(is_download) {
            continue;
        }
        let made = entry.metadata()?.modified()?;
        let age = SystemTime::now().duration_since(made);
        if age.is_ok_and(|age| age > most) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_downloads_are_deleted() {
        let folder = soulkit::testing::folder("downloads");
        let id = PlotId::new(3, -2);
        let [one, two] = [0; 2].map(|_: u8| download_name("plot world", id));
        let (one, two) = (one.written(), two.packed());
        assert_ne!(one, two);
        assert!(one.text().starts_with("plot_world-3_-2-"), "{one:?}");
        let mine = ["house.schem", "a-1_1-0123.schem"];
        for name in [one.text(), two.text(), mine[0], mine[1]] {
            fs::write(folder.join(name), "").unwrap();
        }
        tidy(&folder, Duration::from_secs(60)).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 4);
        std::thread::sleep(Duration::from_millis(20));
        tidy(&folder, Duration::ZERO).unwrap();
        let left = fs::read_dir(&folder).unwrap();
        let mut left: Vec<_> = left.map(|file| file.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, [mine[1], mine[0]]);
        tidy(&folder.join("none"), Duration::ZERO).unwrap();
    }
}
