//! Which work begins when, and what follows when it is over.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use souledit_core::clipboard::{Regenerate, Room, Vault};
use souledit_core::common::state::Fact;
use souledit_core::common::storage::Folder;
use souledit_core::engine::{Memory, Recorder, SessionId, Settings, Updates, Urgency};
use souledit_core::history::HistoryError;
use souledit_core::op::{Operation, Unsettled};
use souledit_world::{Config, Edits, Generator, Order, Start, Work as Task};
use soulkit::command::Sender;
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::{Ctx, Error, Owner, Result, WorldHandle, error, scheduler};
use soulkit_server::{Texts, target, who};
use soulplots_commands::seen::Trouble;
use soulplots_core::backup::Backups;
use soulplots_core::blank::{Blank, Levels};
use soulplots_core::grid::{Grid, Joins, PlotId};
use soulplots_core::original::Originals;
use soulplots_core::plot::Plot;
use soulplots_core::schematic::{self, Name};
use soulplots_core::settings;
use soulplots_core::store::Closed;
use soulplots_core::view::{Area, AreaNo, View, WorkNo, WorldKey};
use soulplots_core::work::{
    self, Chunks, Job, JobError, Keeper, Kept, Materials, Part, SignLine, SignText, Tables, Which,
    Work,
};

use super::arrivals::Arrivals;
use super::landing::{Asking, Landing};
use super::listener::{Changed, Follow, Made, Over, Run};
use super::shelf::Shelf;
use super::trim::Trims;
use super::{condense, guests, roads};
use crate::areas::Areas;
use crate::files;
use crate::foreign::Orders;
use crate::generator::Grounds;
use crate::nature;
use crate::rights::key;

/// Only this build can be stopped while the server goes on.
const IS_WASM: bool = target::by_target(false, true);
/// Works up to so many blocks go before larger ones.
const SMALL: u64 = 32 * 1024;
/// So many run side by side, small and large ones.
const MOST: [usize; 2] = [16, 4];
/// So many works without a place are looked at in one go to learn how large they are. After a purge
/// thousands wait.
const LOOKS: usize = 32;
/// The memory for all works together.
const MEMORY: usize = 64 << 20;
/// The memory for ground that was generated and is not in the world yet, and the most bytes of one part
/// of a work on the disk, if that is not enough.
const GROUND_MEMORY: usize = 64 << 20;
const GROUND_FILE: u64 = 1 << 30;
/// After so many attempts the player is told, and a work that has changed nothing yet is given up.
const TRIES: u32 = 3;
/// Seconds until a work is tried the second time. The pause doubles with each attempt up to the
/// longest one: whatever is wrong, nobody has to restart the server, and it costs next to nothing.
const PAUSES: [u64; 2] = [5, 600];
/// How often it is looked for backups that are too old, at most.
const TIDY: Duration = Duration::from_secs(3600);
/// The places of a work, in the order in which [`Known::changed`] has them.
const PLACES: [Which; 2] = [Which::Here, Which::Goal];

/// Does the works in the state. Copies share it.
#[derive(Clone)]
pub struct Works(Arc<Inner>);

struct Inner {
    areas: Areas,
    grounds: Arc<Grounds>,
    texts: Arc<Texts>,
    /// For blocks that do not fit into memory.
    folder: PathBuf,
    shelf: Shelf,
    /// Made for the first work.
    edits: OnceLock<Edits>,
    /// Where generated ground waits, made for the first work that needs some.
    room: OnceLock<Room>,
    state: Mutex<State>,
    /// One looks for works at a time.
    looking: Mutex<Folders>,
    /// The areas whose old ground has been compared since the start. One compares at a time.
    compared: Mutex<BTreeSet<Arc<str>>>,
    /// What has arrived before a crash and is still to be looked at.
    arrivals: Mutex<Arrivals>,
    orders: Orders,
    trims: Trims,
}

#[derive(Default)]
pub(super) struct State {
    /// The works this server has begun, until they are forgotten.
    pub(super) known: BTreeMap<WorkNo, Known>,
    pub(super) is_stopped: bool,
    /// Whether the server stops, too. Only the WASM build is told.
    is_server_stopping: bool,
    /// Whether the ground of works is on the disk.
    pub(super) asking: Asking,
}

/// What is known about the files of works.
#[derive(Default)]
struct Folders {
    /// The works that have a folder; `None` until somebody has looked.
    works: Option<BTreeSet<WorkNo>>,
    /// When backups were looked through the last time.
    tidied: Option<Instant>,
}

pub(super) struct Known {
    pub(super) phase: Phase,
    /// `None` as long as nobody has worked out how much it is.
    is_large: Option<bool>,
    /// How many attempts at its present part have failed.
    tries: u32,
    /// Whether the player knows of that.
    is_told: bool,
    /// Why the last one failed, and when the next one follows.
    failure: Option<(String, Instant)>,
    /// At both places.
    changed: [Changed; 2],
    /// While its ground is done and not on the disk.
    pub(super) landing: Option<Landing>,
    /// Whether the chunks of one that was done before this start have said which of them are.
    is_read: bool,
    /// The attempt that counts. One in a world that was unloaded does not any more.
    run: Option<Arc<Run>>,
}

/// How far a work is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    Waiting,
    Running,
    /// It is tried again until it works.
    Failing {
        /// Why it has failed the last time.
        why: String,
        next: Duration,
    },
}

/// An edit that is ready for the engine.
struct Edit {
    which: Which,
    world: WorldHandle,
    grid: Grid,
    part: Part,
    /// Which part of the work it is, and of how many.
    number: [usize; 2],
    /// `None` for one that changes something.
    keeper: Option<Keeper>,
}

/// An operation, what still has to react after it, and what was generated for it.
type Prepared = (Operation, Option<Updates>, Option<Made>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    /// Its turn comes when nothing is in the way.
    Waiting,
    /// The engine has it, or its files are being put where they belong.
    Running,
    /// It failed. Its plots stay locked, and its next attempt follows after a pause.
    Failed,
    /// Its ground is done, and not all of it is on the disk.
    Settled,
    /// The same for one that brings plots elsewhere: they stay locked until it is on the disk.
    Landing,
}

impl fmt::Debug for Works {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Works")
            .field("known", &self.state().known.len())
            .finish_non_exhaustive()
    }
}

impl Works {
    /// Nothing runs until the first [`Self::look`].
    pub fn new(
        areas: Areas,
        grounds: Arc<Grounds>,
        texts: Arc<Texts>,
        (folder, shelf): (PathBuf, Shelf),
        orders: Orders,
    ) -> Self {
        Self(Arc::new(Inner {
            areas,
            grounds,
            texts,
            folder,
            shelf,
            edits: OnceLock::new(),
            room: OnceLock::new(),
            state: Mutex::default(),
            looking: Mutex::default(),
            compared: Mutex::default(),
            arrivals: Mutex::default(),
            orders,
            trims: Trims::default(),
        }))
    }

    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn settings(&self) -> Arc<settings::Settings> {
        self.0.areas.files().settings()
    }

    /// Whether the plugin ends.
    pub(super) fn is_stopped(&self) -> bool {
        self.state().is_stopped
    }

    pub(super) fn grounds(&self) -> &Grounds {
        &self.0.grounds
    }

    pub fn trims(&self) -> &Trims {
        &self.0.trims
    }

    pub fn texts(&self) -> &Texts {
        &self.0.texts
    }

    /// The time between two reports of progress.
    pub fn pause(&self) -> Duration {
        Duration::from_millis(self.settings().queue.notify_interval.into())
    }

    /// Begins what can begin, as soon as the state is on the disk. From any thread.
    pub fn look(&self) {
        let this = self.clone();
        self.0
            .areas
            .files()
            .saved(Box::new(move |view| this.go_on(view)));
    }

    /// Begins the works of a state that is on the disk. In the background.
    fn go_on(&self, view: &View) {
        let mut folders = self
            .0
            .looking
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut free = MOST;
        {
            let mut state = self.state();
            if state.is_stopped {
                return;
            }
            state.known.retain(|number, known| {
                // One that is not in this state yet has just begun in a later one.
                known.phase == Phase::Running || view.works().get(*number).is_some()
            });
            let is_running = |known: &&Known| known.phase == Phase::Running;
            for known in state.known.values().filter(is_running) {
                let kind = usize::from(known.is_large == Some(true));
                free[kind] = free[kind].saturating_sub(1);
            }
        }
        self.clean(&mut folders, view);
        let mut looked = 0;
        let mut works = view.works().iter();
        let running = works
            .find(|(number, work)| roads::part(work).is_some() && self.is_running(*number))
            .map(|(_, work)| &**work);
        let mut busy: BTreeMap<&str, Busy> = BTreeMap::new();
        for (number, work) in view.works().iter() {
            let (phase, is_large) = {
                let state = self.state();
                let known = state.known.get(&number);
                (
                    known.map(|known| known.phase),
                    known.and_then(|known| known.is_large),
                )
            };
            let is_other = roads::part(work).is_some() || condense::is_one(work);
            if matches!(phase, Some(Phase::Settled | Phase::Landing)) || is_other {
                continue;
            }
            // Works that touch each other go one after another, also those that lock nothing.
            let mut is_free = !running.is_some_and(|roads| roads::meet(view, work, roads));
            let is_all = work.order == work::Order::Ground;
            for place in work.places() {
                let busy = busy.entry(&*place.area).or_default();
                is_free &= busy.is_free(is_all, &place.lots);
            }
            for place in work.places() {
                let busy = busy.entry(&*place.area).or_default();
                busy.is_all |= is_all;
                busy.plots
                    .extend(place.lots.iter().flat_map(|&(id, _)| around(id)));
            }
            let is_waiting = phase.is_none_or(|phase| phase == Phase::Waiting);
            // Thousands can wait for the few places there are for large ones.
            let has_place = is_large.map_or(free != [0, 0] && looked < LOOKS, |large| {
                free[usize::from(large)] > 0
            });
            if !is_free || !is_waiting || !is_there(view, work) || !has_place {
                continue;
            }
            if !self.is_as_now(number, work) {
                continue;
            }
            if !work.is_prepared {
                let known = folders.works.as_mut();
                known.map(|works| works.insert(number));
            }
            if !self.start(view, number, work, &mut free) {
                looked += 1;
            }
        }
        if running.is_none() {
            let is_over = |number| {
                let phase = self.phase(number);
                matches!(phase, Some(Phase::Settled | Phase::Landing | Phase::Failed))
            };
            let next = roads::next(view, is_over);
            if let Some((number, work)) =
                next.filter(|(number, work)| self.is_as_now(*number, work))
            {
                self.start(view, number, work, &mut free);
            }
        }
        self.condense(view);
    }

    /// Whether a work of the state on the disk is still the same. If not, it is over or has gone on
    /// meanwhile, and that state comes here as well.
    fn is_as_now(&self, number: WorkNo, work: &Arc<Work>) -> bool {
        let view = self.0.areas.get();
        let now = view.works().get(number);
        now.is_some_and(|now| Arc::ptr_eq(now, work))
    }

    /// How many works wait, run, have failed, and are done but not saved with their chunks yet.
    pub fn phases(&self) -> [usize; 4] {
        let view = self.0.areas.get();
        let state = self.state();
        let mut count = [0; 4];
        for (number, _) in view.works().iter() {
            let phase = state.known.get(&number).map(|known| known.phase);
            let at = match phase.unwrap_or(Phase::Waiting) {
                Phase::Waiting => 0,
                Phase::Running => 1,
                Phase::Failed => 2,
                Phase::Settled | Phase::Landing => 3,
            };
            count[at] += 1;
        }
        count
    }

    /// Those that have failed so often that somebody should look.
    pub fn troubles(&self) -> Vec<Trouble> {
        let view = self.0.areas.get();
        let state = self.state();
        let failed = state.known.iter().filter_map(|(number, known)| {
            let (why, next) = known.failure.as_ref()?;
            let work = view.works().get(*number)?;
            (known.phase == Phase::Failed).then(|| Trouble {
                work: Arc::clone(work),
                tries: known.tries,
                why: why.clone(),
                next: next.saturating_duration_since(Instant::now()),
            })
        });
        failed.collect()
    }

    /// Tries the works that have failed again now.
    pub fn retry(&self) {
        for known in self.state().known.values_mut() {
            if known.phase == Phase::Failed {
                known.phase = Phase::Waiting;
            }
        }
        self.look();
    }

    /// Whether a work on plots runs, or could as soon as it is its turn. Making all roads takes hours,
    /// and nobody waits for that. Condensing an area only begins others.
    pub fn is_busy(&self) -> bool {
        let view = self.0.areas.get();
        let state = self.state();
        let mut works = view.works().iter();
        works.any(|(number, work)| {
            if roads::part(work).is_some() || condense::is_one(work) {
                return false;
            }
            let phase = state.known.get(&number).map(|known| known.phase);
            match phase.unwrap_or(Phase::Waiting) {
                Phase::Running => true,
                Phase::Waiting => is_there(&view, work),
                Phase::Failed | Phase::Settled | Phase::Landing => false,
            }
        })
    }

    fn phase(&self, number: WorkNo) -> Option<Phase> {
        self.state().known.get(&number).map(|known| known.phase)
    }

    /// How far a work is that is not over.
    pub fn progress(&self, number: WorkNo) -> Progress {
        let state = self.state();
        let Some(known) = state.known.get(&number) else {
            return Progress::Waiting;
        };
        match (known.phase, &known.failure) {
            (Phase::Failed, Some((why, next))) => Progress::Failing {
                why: why.clone(),
                next: next.saturating_duration_since(Instant::now()),
            },
            (Phase::Waiting | Phase::Failed, _) => Progress::Waiting,
            (Phase::Running | Phase::Settled | Phase::Landing, _) => Progress::Running,
        }
    }

    /// Whether the roads of a work are being made now.
    pub fn is_running(&self, number: WorkNo) -> bool {
        self.phase(number) == Some(Phase::Running)
    }

    /// Begins the next part of a work if there is room for its size, and answers whether there was.
    fn start(&self, view: &View, number: WorkNo, work: &Arc<Work>, free: &mut [usize; 2]) -> bool {
        if work.is_settled() && work.mark.is_some() && !self.state().known(number).is_read {
            let run = Run::new(self.clone(), number, Arc::clone(work), 0);
            {
                let mut state = self.state();
                if state.is_stopped {
                    return true;
                }
                let known = state.known(number);
                (known.phase, known.run) = (Phase::Running, Some(Arc::clone(&run)));
            }
            self.read_marks(&run);
            return true;
        }
        let edits = self.edits_for(view, number, work);
        let size: u64 = edits.iter().flatten().map(|edit| edit.part.size).sum();
        let is_large = size > SMALL;
        self.state().known(number).is_large = Some(is_large);
        let left = &mut free[usize::from(is_large)];
        if *left == 0 {
            return false;
        }
        *left -= 1;
        let count = edits.as_ref().map_or(0, Vec::len);
        let run = Run::new(self.clone(), number, Arc::clone(work), count);
        let changed = {
            let mut state = self.state();
            if state.is_stopped {
                return true;
            }
            let known = state.known(number);
            known.phase = Phase::Running;
            known.run = Some(Arc::clone(&run));
            known.changed.clone()
        };
        match edits {
            Err(error) => self.failed(&run, &error.to_string(), true),
            Ok(edits) if edits.is_empty() => self.ended(&run),
            Ok(edits) => self.begin(&run, edits, &changed),
        }
        true
    }

    /// Deletes files of works that are over, and backups that are too old.
    fn clean(&self, folders: &mut Folders, view: &View) {
        // If the plots could not be read, nobody knows which works there are.
        if view.areas().any(|(_, area)| !area.is_open) {
            return;
        }
        let shelf = &self.0.shelf;
        if folders.works.is_none() {
            match shelf.numbers() {
                Ok(numbers) => folders.works = Some(numbers),
                Err(error) => error!("the folder with works cannot be read: {error}"),
            }
        }
        if let Some(works) = &mut folders.works {
            works.retain(|&number| {
                let is_needed = view.works().has(number);
                if !is_needed && let Err(error) = shelf.remove(number) {
                    error!("files of work {} are still there: {error}", number.0);
                }
                is_needed
            });
        }
        if folders.tidied.is_none_or(|last| last.elapsed() > TIDY) {
            folders.tidied = Some(Instant::now());
            let limits = self.settings().backup.limits();
            if let Err(error) = shelf.tidy(&limits, files::now_ms()) {
                error!("old backups could not be deleted: {error}");
            }
        }
    }

    /// The edits for the next part of a work.
    fn edits_for(&self, view: &View, number: WorkNo, work: &Work) -> Result<Vec<Edit>> {
        let wrong = |error: &dyn fmt::Display| Error::msg(error.to_string());
        let shelf = &self.0.shelf;
        if !work.is_prepared {
            shelf.begin(number).map_err(|error| wrong(&error))?;
        }
        let files = self.0.areas.files();
        let tables = files.tables()?;
        let settings = self.settings().schematics.clone();
        let mut schematic = None;
        if work.is_prepared && work.order.lays_schematic() {
            let path = shelf.schematic(number);
            let loaded = schematic::load(&path, &tables, settings.most_bytes(), &files.upgraders());
            let loaded = loaded.map_err(|error| wrong(&error))?;
            schematic = Some((loaded.clip, settings.plots_from()));
        }
        let mut edits = Vec::new();
        for which in PLACES {
            let place = work.place(which);
            let Some((area, world)) = place.and_then(|place| self::place(view, place)) else {
                continue;
            };
            let blank = self.blank(area)?;
            let sign = |plot: &Plot| self.sign(plot);
            let mut original = None;
            if work.is_prepared && work.restores_original(which, area) {
                let kept = self.original(area).map_err(|error| wrong(&error))?;
                let kept = kept.ok_or_else(|| wrong(&JobError::Original))?;
                original = Some((Arc::new(kept), number.0.into()));
            }
            let with = Materials {
                schematic: schematic.clone(),
                original,
                heights: area.is_natural().then(|| nature::heights(world)).flatten(),
                ..self.materials(&blank, &tables, &sign)
            };
            let mut keeper = None;
            let job = if work.is_prepared {
                let open = |which| shelf.open(number, which, &tables);
                let job = work.job(which, area, &with, &open);
                job.map_err(|error| wrong(&error))?
            } else {
                let job = work.saving(which, area, &with, |ground| {
                    let folder = shelf.ground(number, which);
                    let made = Keeper::new(&folder, ground, &tables)?;
                    Ok(keeper.insert(made).clone())
                });
                job.map_err(|error| wrong(&error))?
            };
            let parts = job.map(Job::into_parts).unwrap_or_default();
            edits.extend(parts.into_iter().map(|part| Edit {
                which,
                world,
                grid: *area.plots.grid(),
                part,
                number: [0; 2],
                keeper: keeper.take(),
            }));
        }
        let count = edits.len();
        for (number, edit) in edits.iter_mut().enumerate() {
            edit.number = [number, count];
        }
        Ok(edits)
    }

    /// Where the ground the generator of a world makes waits until it is in the world.
    fn room(&self) -> Room {
        let room = self.0.room.get_or_init(|| {
            let vault = Vault::new(Folder::new(self.0.folder.join("ground")));
            if let Err(error) = vault.clear_but(None) {
                error!("old generated ground is not deleted: {error}");
            }
            Room {
                memory: Arc::new(Memory::new(GROUND_MEMORY)),
                spare: 0,
                vault: Some(vault),
                max_file: GROUND_FILE,
            }
        });
        if let Some(vault) = &room.vault {
            vault.tidy();
        }
        room.clone()
    }

    /// The operation for a part of a work, with everything that has to go before it and follows it.
    fn operation(&self, part: Part, world: WorldHandle) -> Prepared {
        let blocks = Operation::Column(part.blocks);
        let Some(wanted) = part.wanted else {
            return (blocks, None, None);
        };
        let unsettled = Arc::new(Unsettled::default());
        let made = Made {
            trouble: Arc::default(),
            ground: Arc::clone(&wanted.clipboard),
        };
        let generated = Regenerate {
            clipboard: wanted.clipboard,
            shape: wanted.shape,
            terrain: Arc::new(Generator(world)),
            seed: None,
            side: wanted.side,
            biomes: true,
            entities: None,
            room: self.room(),
            max_block_entities: u64::MAX,
            then: Some(blocks),
            unsettled: Some(Arc::clone(&unsettled)),
            trouble: Arc::clone(&made.trouble),
        };
        let updates = Updates::Unsettled(unsettled);
        (generated.into_operation(), Some(updates), Some(made))
    }

    /// The ground a single plot had before; `None` if there is no file, or it is about other blocks.
    /// Touches files.
    pub(super) fn original(&self, area: &Area) -> std::result::Result<Option<Kept>, HistoryError> {
        let path = self.0.shelf.originals().path(&area.name);
        if !path.try_exists()? {
            return Ok(None);
        }
        let tables = self.0.areas.files().tables();
        let tables = tables.map_err(|error| std::io::Error::other(error.to_string()))?;
        Kept::open(&path, &tables).map(|kept| Some(kept).filter(|kept| kept.is_of(area)))
    }

    fn first_report(&self) -> Option<Duration> {
        let queue = &self.settings().queue;
        let wait = Duration::from_millis(queue.notify_wait.into());
        queue.notify_progress.then_some(wait)
    }

    /// The untouched ground of an area.
    pub fn blank(&self, area: &Area) -> Result<Arc<Blank>> {
        self.0.grounds.blank(&area.name)
    }

    /// The heights of an area; `None` if its settings cannot be used.
    pub fn levels(&self, area: &Area) -> Option<Levels> {
        Some(self.blank(area).ok()?.levels())
    }

    /// The ground single plots had before.
    pub(super) fn originals(&self) -> &Originals {
        self.0.shelf.originals()
    }

    /// The backups of plots.
    pub fn backups(&self) -> &Backups {
        self.0.shelf.backups()
    }

    pub(super) fn materials<'a>(
        &'a self,
        blank: &'a Arc<Blank>,
        tables: &'a Tables,
        sign: &'a dyn Fn(&Plot) -> SignText,
    ) -> Materials<'a> {
        Materials {
            blank,
            tables,
            continues_walls: self.settings().general.merge_replace_wall,
            sign,
            schematic: None,
            heights: None,
            original: None,
        }
    }

    pub(super) fn arrivals(&self) -> MutexGuard<'_, Arrivals> {
        self.0
            .arrivals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn shelf(&self) -> &Shelf {
        &self.0.shelf
    }

    pub(super) fn compared(&self) -> MutexGuard<'_, BTreeSet<Arc<str>>> {
        self.0
            .compared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes this into the log.
    pub(super) fn log(&self, problem: Problem) {
        self.0.texts.log(&[problem]);
    }

    pub fn areas(&self) -> &Areas {
        &self.0.areas
    }

    fn sign(&self, plot: &Plot) -> SignText {
        let owners = plot
            .owners()
            .map(|owner| who::name(owner).unwrap_or_default());
        let owners: Vec<_> = owners.filter(|name| !name.is_empty()).collect();
        let (id, owners) = (plot.id().to_string(), owners.join(", "));
        let settings = self.settings();
        let colors = &settings.colors;
        let line = |key: &'static str, look, value: &str, value_look| {
            let words = Message::new(key).arg(SignLine::VALUE.to_string());
            SignLine::new(&self.0.texts.plain(&words), look, value, value_look)
        };
        let (label, of_id, of_owner) = (colors.sign_label, colors.sign_id, colors.sign_owner);
        [
            line("work.sign.id", label, &id, of_id),
            line("work.sign.owner", label, &id, of_id),
            line("work.sign.name", of_owner, &owners, of_owner),
            line("work.sign.claimed", colors.sign_claimed, &id, of_id),
        ]
    }

    /// Closes open menus and hands the edits to the engine, both within a tick of their world.
    fn begin(&self, run: &Arc<Run>, edits: Vec<Edit>, changed: &[Changed; 2]) {
        let engine = match self.edits() {
            Ok(engine) => engine,
            Err(error) => return self.failed(run, &error.to_string(), false),
        };
        // One report is enough, whatever the other edits do.
        let is_road = roads::part(&run.work).is_some();
        let first = self.first_report().filter(|_| !is_road);
        let is_all = run.work.order == work::Order::Ground;
        for edit in edits {
            let recorder: Box<dyn Recorder> = match edit.keeper {
                Some(keeper) => Box::new(keeper),
                None => Box::new(changed[usize::from(edit.which == Which::Goal)].clone()),
            };
            let (which, world, grid, mut part) = (edit.which, edit.world, edit.grid, edit.part);
            let (size, beings) = (part.size, part.beings.take());
            // A road in a landscape that is not generated yet would never come.
            let generates = !is_road || grid.extent().is_some();
            let (operation, updates, made) = self.operation(part, world);
            let follow = Follow {
                run: Arc::clone(run),
                next: first.filter(|_| is_all || edit.number[0] == 0),
                part: edit.number,
                made,
            };
            let (engine, run) = (engine.clone(), Arc::clone(run));
            let again = Arc::clone(&run);
            let task = move |ctx: &Ctx<'_>| {
                let work = &run.work;
                let place = work.place(which).filter(|_| work.order.locks());
                let parts = place.map(|place| guests::plans(work, place, &grid));
                let closed = guests::close_menus(ctx, &parts.unwrap_or_default(), world);
                if let Err(error) = closed {
                    // Somebody could take things out that are written down already.
                    let why = format!("menus cannot be closed: {error}");
                    run.works.over(&run, Over::Failed(why));
                    return Ok(());
                }
                let start = Start {
                    whose: run.work.by.map_or(Sender::Console, Sender::Player),
                    world,
                    urgency: if size > SMALL {
                        Urgency::Bulk
                    } else {
                        Urgency::Interactive
                    },
                    operation,
                    entities: beings,
                    limit: None,
                    // Without that a chunk nobody has seen would later come without the joined
                    // roads. Those of a whole world would never end with it.
                    generate: generates,
                    allowed: None,
                    forbidden: None,
                    breaker: None,
                    payment: None,
                    updates,
                    recorder: Some(recorder),
                };
                let order = Order {
                    session: session(run.number),
                    work: Task::Ready(Box::new(start)),
                    listener: Box::new(follow),
                };
                engine.submit_here(order, ctx);
                Ok(())
            };
            if let Err(error) = scheduler::run_on(Owner::World(world), 0, task) {
                self.over(&again, Over::Failed(error.to_string()));
            }
        }
    }

    /// The engine, for what else happens on the ground.
    pub fn edits(&self) -> Result<&Edits> {
        if let Some(edits) = self.0.edits.get() {
            return Ok(edits);
        }
        let config = Config {
            workers: target::default_workers(),
            memory_bytes: MEMORY,
            settings: Settings {
                budget_ns: u64::from(self.settings().queue.max_iteration_time) * 1_000_000,
                ..Settings::default()
            },
        };
        let with_data = self
            .0
            .areas
            .files()
            .tables()?
            .states
            .with_fact(Fact::BlockEntity)
            .clone();
        // Two at a time would be two pools of memory.
        Ok(self
            .0
            .edits
            .get_or_init(|| Edits::new(config, with_data, self.0.folder.clone())))
    }

    /// The engine is through with an edit. From any thread.
    pub(super) fn over(&self, run: &Arc<Run>, end: Over) {
        match run.over(end) {
            Some(Over::Done) => {
                let has_files = !run.work.is_prepared || run.work.order.replaces_ground();
                if !has_files {
                    return self.ended(run);
                }
                // Not within a tick.
                let this = Arc::clone(run);
                let task = scheduler::run_async(move || this.works.ended(&this));
                if let Err(error) = task {
                    self.failed(run, &error.to_string(), false);
                }
            }
            Some(Over::Failed(why)) => self.failed(run, &why, false),
            Some(Over::Stopped) | None => {}
        }
    }

    /// An attempt has done what it was for. Off the tick if there are files.
    fn ended(&self, run: &Arc<Run>) {
        let (number, work, shelf) = (run.number, &run.work, &self.0.shelf);
        if work.is_prepared {
            if let Err(error) = shelf.give(number, work) {
                return self.failed(run, &error.to_string(), false);
            }
            let when = (&self.settings().backup, files::now_ms());
            if let Err(error) = shelf.arrive(number, work, when) {
                // The plot has its ground, and only a crash could still take it.
                error!("{} is not kept as it came: {error}", named(number, work));
            }
            return self.done(run);
        }
        let tables = self.0.areas.files().tables();
        let tables = tables.map_err(|error| (error.to_string(), false));
        let settings = self.settings();
        let taken = self.take_schematic(run, &settings);
        if let Err(why) = taken {
            return self.failed(run, &why, true);
        }
        let is_ready = tables.and_then(|tables| {
            let when = (&settings.backup, files::now_ms());
            let ready = shelf.prepare(number, work, when, &tables);
            // Another attempt would find the same.
            ready.map_err(|error| {
                (
                    error.to_string(),
                    matches!(work.order, work::Order::Load { .. }),
                )
            })
        });
        if let Err((why, is_hopeless)) = is_ready {
            return self.failed(run, &why, is_hopeless);
        }
        let is_all = work.order.only_saves();
        {
            let mut state = self.state();
            let Some(known) = state.current(run) else {
                return;
            };
            (known.tries, known.is_told) = (0, false);
            if is_all {
                (known.phase, known.run) = (Phase::Settled, None);
            }
        }
        let _: std::result::Result<(), Closed> = self.0.areas.change(|view| {
            if is_all {
                view.end_work(number);
                let noted = view
                    .find(&work.at.area)
                    .filter(|_| work.order == work::Order::Note);
                if let Some(area) = noted
                    .map(|(area, _)| area)
                    .and_then(|area| view.area_mut(area))
                {
                    area.is_unsure = false;
                }
            } else {
                view.prepared_work(number);
            }
            Ok(())
        });
        if !is_all {
            // Only now, or it would be prepared once more.
            if let Some(known) = self.state().current(run) {
                (known.phase, known.run) = (Phase::Waiting, None);
            }
            self.look();
        }
        if is_all {
            let line = if work.order == work::Order::Note {
                Message::new("work.noted").arg(work.at.area.to_string())
            } else {
                Message::new("work.saved")
            };
            self.tell(work, line);
        }
    }

    /// Takes the file of a schematic along, if the work has one. That of a backup may have to make room
    /// for a newer one.
    fn take_schematic(
        &self,
        run: &Run,
        settings: &settings::Settings,
    ) -> std::result::Result<(), String> {
        let at = &run.work.at;
        let (file, backup) = match &run.work.order {
            work::Order::Paste { file, .. } => (file, None),
            work::Order::Load { file, .. } if run.work.order.lays_schematic() => {
                let backups = self.0.shelf.backups();
                (file, Some(backups.path(&at.area, at.id(), file)))
            }
            _ => return Ok(()),
        };
        if let Some(backup) = backup {
            // Nobody has looked at it so far, and later the ground has changed already.
            let files = self.0.areas.files();
            let tables = files.tables().map_err(|error| error.to_string())?;
            let most = settings.schematics.most_bytes();
            let read = schematic::load(&backup, &tables, most, &files.upgraders());
            read.map_err(|error| format!("{file}: {error}"))?;
            let taken = self.0.shelf.take(run.number, &backup);
            return taken.map_err(|error| format!("{file}: {error}"));
        }
        let name = Name::parse(file).map_err(|_| format!("{file} is no name of a schematic"))?;
        let folder = self.0.areas.files().folder(&settings.paths.schematics);
        let name = name.find(&folder);
        let name = name.ok_or_else(|| format!("there is no schematic {file}"))?;
        let taken = self.0.shelf.take(run.number, &name.below(&folder));
        taken.map_err(|error| format!("{file}: {error}"))
    }

    /// An attempt has come to nothing. `is_hopeless`: another one soon would as well.
    pub(super) fn failed(&self, run: &Arc<Run>, why: &str, is_hopeless: bool) {
        let (number, work) = (run.number, &run.work);
        let (tries, pause, is_news) = {
            let mut state = self.state();
            if state.is_stopped {
                return;
            }
            let Some(known) = state.current(run) else {
                // Its world was unloaded. It goes on when that is back.
                return;
            };
            known.tries = known.tries.saturating_add(1);
            let pause = pause(known.tries);
            known.failure = Some((why.to_owned(), Instant::now() + pause));
            (known.phase, known.run) = (Phase::Failed, None);
            let is_news = !known.is_told && (is_hopeless || known.tries >= TRIES);
            known.is_told |= is_news;
            (known.tries, pause, is_news)
        };
        // The plots are as before, so nothing has to stay locked.
        let is_over = is_news && !work.is_prepared && work.order.can_be_dropped();
        let what = named(number, work);
        if is_over {
            error!("{what} is given up, and nothing was changed: {why}");
            let ended = self.0.areas.change(|view| {
                let ended = view.end_order(number, Some(why));
                view.end_work(number);
                Ok::<_, Closed>(ended)
            });
            self.0
                .orders
                .ended(self.0.areas.files(), ended.ok().flatten());
        } else {
            let seconds = pause.as_secs();
            error!("{what} is tried again in {seconds} s, or at once with /plot reload: {why}");
            self.wait(number, tries, pause);
        }
        let line = |key| Message::new(key).tone(Tone::Error);
        match roads::part(work) {
            _ if !is_news => {}
            Some(_) if matches!(work.order, work::Order::Unowned { .. }) => {
                self.say(work, line("work.unowned-failed"));
            }
            Some(_) => self.say(work, line("work.roads-failed")),
            None if is_over => self.tell(work, line("work.given-up")),
            None if work.order == work::Order::Ground => self.tell(work, line("work.failed-area")),
            None => self.tell(work, line("work.failed")),
        }
        // Others may have waited for the place it had in the engine.
        self.look();
    }

    /// Lets a work that has failed wait for its turn again after a pause.
    fn wait(&self, number: WorkNo, tries: u32, pause: Duration) {
        let this = self.clone();
        let again = move |_: &Ctx<'_>| {
            let is_due = {
                let mut state = this.state();
                // It may have been tried meanwhile, and then it waits for another time.
                let known = state.known.get_mut(&number);
                let known = known.filter(|it| it.phase == Phase::Failed && it.tries == tries);
                known.map(|known| known.phase = Phase::Waiting).is_some()
            };
            if is_due {
                this.look();
            }
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::Background, pause.as_secs() * 20, again) {
            error!(
                "work {} is only tried again with /plot reload: {error}",
                number.0
            );
        }
    }

    fn done(&self, run: &Arc<Run>) {
        let changed = {
            let mut state = self.state();
            let Some(known) = state.current(run) else {
                return;
            };
            let changed = known.changed.each_ref().map(Changed::chunks);
            let is_landing = run.work.order.goes_elsewhere();
            if is_landing && changed.iter().any(|left| !left.is_empty()) {
                (known.phase, known.run) = (Phase::Landing, None);
                drop(state);
                return self.land(run, changed);
            }
            changed
        };
        if run.work.mark.is_some() && !run.work.order.goes_elsewhere() {
            self.leave_marks(run, changed);
        } else {
            self.free(run, changed);
        }
    }

    /// The ground of a work is done, and these chunks at its places say so: its plots are free. It stays
    /// noted until they are on the disk.
    pub(super) fn free(&self, run: &Arc<Run>, changed: [Chunks; 2]) {
        {
            let mut state = self.state();
            let Some(known) = state.current(run) else {
                return;
            };
            // Not forgotten yet: the state on the disk still has it.
            (known.phase, known.run) = (Phase::Settled, None);
        }
        self.settle(run.number, &run.work, changed.clone());
        self.lift(&run.work);
        self.wait_for_disk(run.number, changed);
    }

    /// A work was done before the start, and these of its chunks still have its ground. The others follow.
    /// The `unsaved` ones have it only in memory, so the work stays noted until they are on the disk.
    pub(super) fn resume(&self, run: &Arc<Run>, marked: &[Chunks; 2], unsaved: [Chunks; 2]) {
        let mut places = run.work.places();
        let left = [0, 1].map(|at| {
            let place = places.next();
            place.map_or_else(Chunks::new, |place| &place.left - &marked[at])
        });
        {
            let mut state = self.state();
            let Some(known) = state.current(run) else {
                return;
            };
            (known.phase, known.run, known.is_read) = (Phase::Waiting, None, true);
            let is_done = left.iter().all(Chunks::is_empty);
            if is_done && unsaved.iter().any(|unsaved| !unsaved.is_empty()) {
                known.phase = Phase::Settled;
                drop(state);
                let _: std::result::Result<(), Closed> = self.0.areas.change(|view| {
                    view.settle_work(run.number, unsaved.clone());
                    Ok(())
                });
                self.wait_for_disk(run.number, unsaved);
                return self.look();
            }
            for (changed, unsaved) in known.changed.iter().zip(unsaved) {
                changed.add(unsaved);
            }
        }
        if marked.iter().any(|marked| !marked.is_empty()) {
            let _: std::result::Result<(), Closed> = self.0.areas.change(|view| {
                view.resume_work(run.number, left);
                Ok(())
            });
        }
        self.look();
    }

    /// The plots of a work are free for the next one, and everybody hears of it.
    pub(super) fn settle(&self, number: WorkNo, work: &Arc<Work>, changed: [Chunks; 2]) {
        // Closed areas keep their plots, but works in them can end.
        let ended = self.0.areas.change(|view| {
            let ended = view.end_order(number, None);
            view.settle_work(number, changed);
            Ok::<_, Closed>(ended)
        });
        self.0
            .orders
            .ended(self.0.areas.files(), ended.ok().flatten());
        // Roads are not the ground of a plot.
        if roads::part(work).is_none() {
            let areas = &self.0.areas;
            areas.events().ground_done(work, &areas.get());
        }
        let (is_wild, keeps) = {
            let view = self.0.areas.get();
            let area = view.find(&work.at.area).map(|(_, area)| area);
            let is = |what: fn(&Area) -> bool| area.is_some_and(what);
            (is(Area::is_wild), is(Area::keeps_ground))
        };
        let key = match work.order {
            work::Order::Ground => {
                let name = Message::new("work.ground").arg(work.at.area.to_string());
                return self.tell(work, name);
            }
            work::Order::Delete if keeps => "work.freed",
            // There are no roads and walls that could change.
            work::Order::Merge | work::Order::Unlink if is_wild => return,
            work::Order::Clear => "work.cleared",
            work::Order::Delete => "work.deleted",
            work::Order::Merge => "work.merged",
            work::Order::Unlink => "work.unlinked",
            work::Order::Set { .. } => "work.set",
            work::Order::Biome(_) => "work.biome",
            work::Order::Copy { .. } => "work.copied",
            work::Order::Move { .. } => "work.moved",
            work::Order::Swap { .. } => "work.swapped",
            work::Order::Load {
                only_missing: true, ..
            } => "work.returned",
            work::Order::Load { .. } => "work.loaded",
            work::Order::Paste { .. } => "work.pasted",
            work::Order::Roads { .. } => return self.roads_done(work),
            // What the player was told at once is all of it, or somebody waits for the end.
            work::Order::Save
            | work::Order::Note
            | work::Order::Release
            | work::Order::Frame
            | work::Order::Signs
            | work::Order::Unowned { .. }
            | work::Order::Condense { .. } => {
                return;
            }
        };
        self.tell(work, Message::new(key));
    }

    /// Lifts players out of blocks that have come where they stand.
    pub(super) fn lift(&self, work: &Arc<Work>) {
        if let Err(error) = self.lift_players(work) {
            error!("players could not be lifted out of blocks: {error}");
        }
    }

    fn lift_players(&self, work: &Arc<Work>) -> Result<()> {
        let view = self.0.areas.get();
        for which in PLACES {
            let Some(place) = work.place(which) else {
                continue;
            };
            let Some((area, world)) = self::place(&view, place) else {
                continue;
            };
            let parts = guests::plans(work, place, area.plots.grid());
            if parts.is_empty() {
                continue;
            }
            let areas = self.0.areas.clone();
            let task =
                move |ctx: &Ctx<'_>| guests::lift(ctx, &parts, world, &areas.files().tables()?);
            scheduler::run_on(Owner::World(world), 0, task)?;
        }
        Ok(())
    }

    pub(super) fn tell(&self, work: &Work, what: Message) {
        if let Some(player) = work.by {
            self.0.texts.send(Sender::Player(player), vec![what]);
        }
    }

    /// Forgets the works that are done and not in the state any more.
    pub(super) fn drop_known(&self) {
        let view = self.0.areas.get();
        self.state().known.retain(|number, known| {
            known.phase != Phase::Settled || view.works().get(*number).is_some()
        });
    }

    /// A world is about to be unloaded. What is done there says so once it is back.
    pub fn leave_world(&self, world: WorldHandle) {
        let view = self.0.areas.get();
        let Some(name) = name_of(&view, key(world)) else {
            return;
        };
        let (mut over, mut suspended) = (Vec::new(), Vec::new());
        let (mut running, mut has_waited) = (Vec::new(), false);
        {
            let mut state = self.state();
            for (number, work) in view.works().iter() {
                let here = places_in(&view, work, name);
                let Some(known) = state.known.get_mut(&number).filter(|_| !here.is_empty()) else {
                    continue;
                };
                has_waited |= known.landing.take().is_some();
                if known.phase == Phase::Settled {
                    if work.mark.is_none() {
                        over.push(number);
                        continue;
                    }
                    suspended.push(number);
                }
                if known.run.take().is_some() {
                    running.push(number);
                }
                (known.phase, known.tries, known.is_read) = (Phase::Waiting, 0, false);
                for at in here {
                    known.changed[at] = Changed::default();
                }
            }
        }
        self.forget(&over);
        if !suspended.is_empty() {
            let _: std::result::Result<(), Closed> = self.0.areas.change(|view| {
                for number in suspended {
                    view.suspend_work(number);
                }
                Ok(())
            });
        }
        if has_waited {
            self.ask_others();
        }
        if let Some(edits) = self.0.edits.get() {
            edits.leave_world(world);
            for number in running {
                // It may have a part in another world. All of it begins again.
                edits.cancel(session(number));
            }
        }
    }

    /// The server stops, and saves its worlds after the plugins.
    pub fn server_stops(&self) {
        self.state().is_server_stopping = true;
    }

    /// Ends all works; the unfinished ones go on after the next start. Those that are done are over if the
    /// server stops, which saves its worlds right after the plugins: so nothing of them is done again in a
    /// world that is put in their place while it is off. If only the plugin stops, the chunks say after
    /// its start what is missing or not on the disk yet.
    pub fn stop(&self) {
        let view = self.0.areas.get();
        let (mut over, goes_on): (Vec<_>, _) = {
            let mut state = self.state();
            state.is_stopped = true;
            let goes_on = IS_WASM && !state.is_server_stopping;
            (state.settled().collect(), goes_on)
        };
        if goes_on {
            // Roads are made once more. Other works without marks are of earlier versions and could hit
            // a new owner.
            over.retain(|number| {
                let work = view.works().get(*number);
                work.is_none_or(|work| work.mark.is_none() && work.order.leaves_marks())
            });
        }
        if let Some(edits) = self.0.edits.get() {
            edits.stop();
        }
        self.forget(&over);
        self.leave_arrivals();
    }

    pub(super) fn forget(&self, over: &[WorkNo]) {
        if over.is_empty() {
            return;
        }
        let _: std::result::Result<(), Closed> = self.0.areas.change(|view| {
            for &number in over {
                view.end_work(number);
            }
            Ok(())
        });
    }
}

/// What the works that go first touch in an area.
#[derive(Default)]
struct Busy {
    plots: HashSet<PlotId>,
    /// One makes the ground of the whole area.
    is_all: bool,
}

impl Busy {
    /// Whether nothing before touches these ids, or anything at all if the work `takes_all`.
    fn is_free(&self, takes_all: bool, lots: &[(PlotId, Joins)]) -> bool {
        !self.is_all
            && if takes_all {
                self.plots.is_empty()
            } else {
                !lots.iter().any(|(id, _)| self.plots.contains(id))
            }
    }
}

impl State {
    fn known(&mut self, number: WorkNo) -> &mut Known {
        self.known.entry(number).or_insert_with(|| Known {
            phase: Phase::Waiting,
            is_large: None,
            tries: 0,
            is_told: false,
            failure: None,
            changed: <[Changed; 2]>::default(),
            landing: None,
            is_read: false,
            run: None,
        })
    }

    /// The work of an attempt, if that still counts.
    fn current(&mut self, run: &Arc<Run>) -> Option<&mut Known> {
        let known = self.known.get_mut(&run.number)?;
        let is_it = known
            .run
            .as_ref()
            .is_some_and(|other| Arc::ptr_eq(other, run));
        is_it.then_some(known)
    }

    /// The works whose ground is done.
    fn settled(&self) -> impl Iterator<Item = WorkNo> {
        let all = self.known.iter();
        let settled = all.filter(|(_, known)| known.phase == Phase::Settled);
        settled.map(|(number, _)| *number)
    }
}

/// How long to wait after so many failed attempts.
fn pause(tries: u32) -> Duration {
    let [first, longest] = PAUSES;
    let doubled = 1_u64.checked_shl(tries.saturating_sub(1));
    let seconds = doubled.map_or(longest, |by| first.saturating_mul(by).min(longest));
    Duration::from_secs(seconds)
}

/// A work as the log names it.
pub(super) fn named(number: WorkNo, work: &Work) -> String {
    let (number, name, at) = (number.0, work.order.name(), &work.at);
    match work.order {
        work::Order::Roads { .. } | work::Order::Unowned { .. } | work::Order::Ground => {
            format!("work {number} ({name}) in area {}", at.area)
        }
        _ => format!(
            "work {number} ({name}) on plot {} in area {}",
            at.id(),
            at.area
        ),
    }
}

/// Its edits go one after another.
fn session(number: WorkNo) -> SessionId {
    SessionId(number.0.into())
}

/// The area and the world of a place; `None` while one of them is not there.
pub(super) fn place<'a>(view: &'a View, place: &work::Place) -> Option<(&'a Area, WorldHandle)> {
    let (number, area) = view.find(&place.area)?;
    let world = world_of(view, number).filter(|_| area.is_open)?;
    Some((area, world))
}

/// The world of an area, if it is loaded.
pub fn world_of(view: &View, area: AreaNo) -> Option<WorldHandle> {
    let world = view.world_of(area)?;
    Some(WorldHandle {
        index: world.index,
        generation: world.generation,
    })
}

/// Whether all places of a work are there.
pub fn is_there(view: &View, work: &Work) -> bool {
    let mut places = work.places();
    places.all(|place| self::place(view, place).is_some())
}

/// The name of a world with plots.
fn name_of(view: &View, world: WorldKey) -> Option<&str> {
    let area = view.world(world)?.first()?;
    Some(&view.area(*area)?.world)
}

/// Which places of a work lie in a world, as indices.
fn places_in(view: &View, work: &Work, world: &str) -> Vec<usize> {
    let places = work.places().enumerate();
    let is_here = |place: &work::Place| {
        let area = view.find(&place.area);
        area.is_some_and(|(_, area)| area.world.eq_ignore_ascii_case(world))
    };
    let here = places.filter(|(_, place)| is_here(place));
    here.map(|(at, _)| at).collect()
}

/// A plot and its neighbours.
fn around(id: PlotId) -> impl Iterator<Item = PlotId> {
    let near = |at: i32, by: i32| at.saturating_add(by);
    let steps = (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z)));
    steps.map(move |(x, z)| PlotId::new(near(id.x, x), near(id.z, z)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_work_that_fails_is_tried_less_and_less_often_but_never_given_up() {
        let seconds = |tries| pause(tries).as_secs();
        assert_eq!([1, 2, 3, 7].map(seconds), [5, 10, 20, 320]);
        assert_eq!([8, 64, 65, u32::MAX].map(seconds), [600; 4]);
    }
}
