//! Which work begins when, and what follows when it is over.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use souledit_core::common::state::Fact;
use souledit_core::engine::{End, SessionId, Settings, Summary, Urgency};
use souledit_core::op::Operation;
use souledit_world::{Config, Edits, Order, Start, Work as Task};
use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit::pos::ChunkPos;
use soulkit_protect_server::Wake;
use soulkit_server::sdk::{Ctx, Error, Owner, Result, WorldHandle, error, scheduler};
use soulkit_server::{Texts, target, who};
use soulplots_core::blank::Blank;
use soulplots_core::grid::{Grid, PlotId};
use soulplots_core::plot::Plot;
use soulplots_core::settings;
use soulplots_core::store::Closed;
use soulplots_core::view::{Area, View, WorkNo};
use soulplots_core::work::{self, Job, Materials, SignText, Work};

use super::listener::{Changed, Follow};
use super::{Topic, guests};
use crate::areas::Areas;
use crate::generator::Grounds;
use crate::rights::key;

/// Works up to so many blocks go before larger ones.
const SMALL: u64 = 32 * 1024;
/// So many run side by side, small and large ones.
const MOST: [usize; 2] = [16, 4];
/// The memory for all works together.
const MEMORY: usize = 64 << 20;
/// How often a work is tried until the next start of the server.
const TRIES: u32 = 3;
/// Ticks until it is tried again.
const PAUSE_TICKS: u64 = 100;

/// Does the works in the state. Copies share it.
#[derive(Clone)]
pub struct Works(Arc<Inner>);

struct Inner {
    areas: Areas,
    grounds: Arc<Grounds>,
    texts: Arc<Texts>,
    /// For blocks that do not fit into memory.
    folder: PathBuf,
    /// Made for the first work.
    edits: OnceLock<Edits>,
    state: Mutex<State>,
    wake: Wake<Topic>,
}

#[derive(Default)]
struct State {
    /// The works this server has begun, until they are forgotten.
    known: BTreeMap<WorkNo, Known>,
    is_stopped: bool,
}

struct Known {
    phase: Phase,
    /// `None` as long as nobody has worked out how much it is.
    is_large: Option<bool>,
    tries: u32,
    changed: Changed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Its turn comes when nothing is in the way.
    Waiting,
    /// The engine has it.
    Running,
    /// It failed. Its plots stay locked until the server starts again.
    Failed,
    /// Its ground is done, and not all of it is saved.
    Settled,
}

impl fmt::Debug for Works {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Works")
            .field("known", &self.state().known.len())
            .finish_non_exhaustive()
    }
}

impl Works {
    /// Nothing runs until the first [`Self::look`]. `wake` holds the handlers of
    /// [`register`](super::register).
    pub fn new(
        areas: Areas,
        grounds: Arc<Grounds>,
        texts: Arc<Texts>,
        folder: PathBuf,
        wake: Wake<Topic>,
    ) -> Self {
        wake.rest(|_| false);
        Self(Arc::new(Inner {
            areas,
            grounds,
            texts,
            folder,
            edits: OnceLock::new(),
            state: Mutex::default(),
            wake,
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn settings(&self) -> Arc<settings::Settings> {
        self.0.areas.files().settings()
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
        let mut chosen = Vec::new();
        let mut state = self.state();
        if state.is_stopped {
            return;
        }
        state.known.retain(|number, known| {
            // One that is not in this state yet has just begun in a later one.
            known.phase == Phase::Running || view.works().get(*number).is_some()
        });
        let is_running = |known: &&Known| known.phase == Phase::Running;
        let mut free = MOST;
        for known in state.known.values().filter(is_running) {
            let kind = usize::from(known.is_large == Some(true));
            free[kind] = free[kind].saturating_sub(1);
        }
        let mut busy: BTreeMap<&str, HashSet<PlotId>> = BTreeMap::new();
        for (number, work) in view.works().iter() {
            let known = state.known.get(&number);
            let (phase, is_large) = (
                known.map(|known| known.phase),
                known.and_then(|k| k.is_large),
            );
            if phase == Some(Phase::Settled) {
                continue;
            }
            // Works that touch each other go one after another, also those that lock nothing.
            let busy = busy.entry(&*work.area).or_default();
            let is_free = !work.lots.iter().any(|(id, _)| busy.contains(id));
            busy.extend(work.lots.iter().flat_map(|&(id, _)| around(id)));
            let is_waiting = phase.is_none_or(|phase| phase == Phase::Waiting);
            let Some((number_of_area, area)) = view.find(&work.area) else {
                continue;
            };
            let Some(world) = view.world_of(number_of_area) else {
                continue;
            };
            // Thousands can wait for the few places there are for large ones.
            let has_place = is_large.map_or(free != [0, 0], |large| free[usize::from(large)] > 0);
            if !is_free || !is_waiting || !area.is_open || !has_place {
                continue;
            }
            let job = match self.job(area, work) {
                Ok(job) => job,
                Err(error) => {
                    error!("work {} in area {}: {error}", number.0, work.area);
                    state.known(number).phase = Phase::Failed;
                    continue;
                }
            };
            let is_large = job.size > SMALL;
            let known = state.known(number);
            known.is_large = Some(is_large);
            let left = &mut free[usize::from(is_large)];
            if *left == 0 {
                continue;
            }
            *left -= 1;
            known.phase = Phase::Running;
            let world = WorldHandle {
                index: world.index,
                generation: world.generation,
            };
            let follow = Follow {
                works: self.clone(),
                number,
                work: Arc::clone(work),
                changed: known.changed.clone(),
                next: self.first_report(),
            };
            chosen.push((world, *area.plots.grid(), job, follow));
        }
        drop(state);
        for (world, grid, job, follow) in chosen {
            let number = follow.number;
            if let Err(error) = self.begin(world, grid, job, follow) {
                error!("work {} cannot begin: {error}", number.0);
                self.state().known(number).phase = Phase::Failed;
            }
        }
    }

    /// How many works wait, run, have failed, and are done but not saved with their chunks yet.
    pub fn phases(&self) -> [usize; 4] {
        let view = self.0.areas.get();
        let state = self.state();
        let mut count = [0; 4];
        for (number, _) in view.works().iter() {
            let phase = state.known.get(&number).map(|known| known.phase);
            count[phase.unwrap_or(Phase::Waiting) as usize] += 1;
        }
        count
    }

    /// Whether a work runs, or could as soon as it is its turn.
    pub fn is_busy(&self) -> bool {
        let view = self.0.areas.get();
        let state = self.state();
        view.works().iter().any(|(number, work)| {
            let phase = state.known.get(&number).map(|known| known.phase);
            let can_run = || {
                let area = view.find(&work.area);
                area.is_some_and(|(number, area)| area.is_open && view.world_of(number).is_some())
            };
            match phase.unwrap_or(Phase::Waiting) {
                Phase::Running => true,
                Phase::Waiting => can_run(),
                Phase::Failed | Phase::Settled => false,
            }
        })
    }

    fn first_report(&self) -> Option<Duration> {
        let queue = &self.settings().queue;
        let wait = Duration::from_millis(queue.notify_wait.into());
        queue.notify_progress.then_some(wait)
    }

    fn job(&self, area: &Area, work: &Work) -> Result<Job> {
        let blank = self.blank(area)?;
        let sign = |plot: &Plot| self.sign(plot);
        let job = work.job(area, &self.materials(&blank, &sign)?);
        job.map_err(|work::UnusableBlocks(text)| Error::msg(format!("unusable blocks: {text}")))
    }

    /// The untouched ground of an area.
    pub(super) fn blank(&self, area: &Area) -> Result<Arc<Blank>> {
        self.0.grounds.blank(&area.name)
    }

    pub(super) fn materials<'a>(
        &'a self,
        blank: &'a Arc<Blank>,
        sign: &'a dyn Fn(&Plot) -> SignText,
    ) -> Result<Materials<'a>> {
        Ok(Materials {
            blank,
            tables: self.0.areas.files().tables()?,
            continues_walls: self.settings().general.merge_replace_wall,
            sign,
        })
    }

    pub(super) fn areas(&self) -> &Areas {
        &self.0.areas
    }

    fn sign(&self, plot: &Plot) -> SignText {
        let owners = plot
            .owners()
            .map(|owner| who::name(owner).unwrap_or_default());
        let owners: Vec<_> = owners.filter(|name| !name.is_empty()).collect();
        let line = |key: &'static str, arg: String| {
            let line = self.0.texts.plain(&Message::new(key).arg(arg));
            line.chars().take(384).collect()
        };
        let (id, owners) = (plot.id().to_string(), owners.join(", "));
        [
            line("work.sign.id", id.clone()),
            line("work.sign.owner", id.clone()),
            line("work.sign.name", owners),
            line("work.sign.claimed", id),
        ]
    }

    /// Closes open menus and hands the work to the engine, both within a tick of the world.
    fn begin(&self, world: WorldHandle, grid: Grid, job: Job, follow: Follow) -> Result<()> {
        let edits = self.edits()?.clone();
        let task = move |ctx: &Ctx<'_>| {
            if follow.work.order.locks() {
                guests::close_menus(ctx, &follow.work, &grid, world)?;
            }
            let start = Start {
                whose: follow.work.by.map_or(Sender::Console, Sender::Player),
                world,
                urgency: if job.size > SMALL {
                    Urgency::Bulk
                } else {
                    Urgency::Interactive
                },
                operation: Operation::Column(job.blocks),
                entities: job.beings,
                limit: None,
                // Without that a chunk nobody has seen would later come without the joined roads.
                generate: true,
                allowed: None,
                breaker: None,
                recorder: Some(Box::new(follow.changed.clone())),
            };
            let order = Order {
                session: SessionId(follow.number.0.into()),
                work: Task::Ready(start),
                listener: Box::new(follow),
            };
            edits.submit_here(order, ctx);
            Ok(())
        };
        scheduler::run_on(Owner::World(world), 0, task).map(drop)
    }

    pub(super) fn edits(&self) -> Result<&Edits> {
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
        self.0.wake.wake(|topic| topic == Topic::Entities);
        // Two at a time would be two pools of memory.
        Ok(self
            .0
            .edits
            .get_or_init(|| Edits::new(config, with_data, self.0.folder.clone())))
    }

    /// The engine is through with a work. From any thread.
    pub(super) fn finished(&self, follow: &Follow, summary: &Summary) {
        let number = follow.number;
        if summary.end == End::Done && summary.not_loaded == 0 {
            return self.done(follow);
        }
        let mut state = self.state();
        if summary.end == End::Stopped || state.is_stopped {
            return;
        }
        let known = state.known(number);
        if known.phase != Phase::Running {
            // Its world was unloaded. It goes on when that is back.
            return;
        }
        known.tries += 1;
        let is_last = known.tries >= TRIES;
        known.phase = if is_last {
            Phase::Failed
        } else {
            Phase::Waiting
        };
        drop(state);
        let why = match &summary.end {
            End::Failed(failure) => failure.to_string(),
            _ => format!("{} chunks could not be loaded", summary.not_loaded),
        };
        error!("work {} in area {}: {why}", number.0, follow.work.area);
        if is_last {
            self.tell(follow, Message::new("work.failed").tone(Tone::Error));
            // Others may have waited for the place it had in the engine.
            return self.look();
        }
        let this = self.clone();
        let again = move |_: &Ctx<'_>| {
            this.look();
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::Background, PAUSE_TICKS, again) {
            error!("work {} is not tried again: {error}", number.0);
        }
    }

    fn done(&self, follow: &Follow) {
        let changed = follow.changed.all();
        {
            let mut state = self.state();
            if changed.is_empty() {
                state.known.remove(&follow.number);
            } else {
                state.known(follow.number).phase = Phase::Settled;
                self.0.wake.wake(|topic| topic == Topic::Saved);
            }
        }
        // Closed areas keep their plots, but works in them can end.
        let _: std::result::Result<(), Closed> = self.0.areas.change(|view| {
            view.settle_work(follow.number, changed);
            Ok(())
        });
        if let Err(error) = self.lift(follow) {
            error!("players could not be lifted out of blocks: {error}");
        }
        let key = match follow.work.order {
            work::Order::Clear => "work.cleared",
            work::Order::Delete => "work.deleted",
            work::Order::Merge => "work.merged",
            work::Order::Unlink => "work.unlinked",
            work::Order::Set { .. } => "work.set",
            work::Order::Biome(_) => "work.biome",
            // What the player was told at once is all of it.
            work::Order::Release | work::Order::Frame | work::Order::Signs => return,
        };
        self.tell(follow, Message::new(key).tone(Tone::Done));
    }

    fn lift(&self, follow: &Follow) -> Result<()> {
        let view = self.0.areas.get();
        let found = view.find(&follow.work.area);
        let world = found.and_then(|(number, area)| Some((view.world_of(number)?, area)));
        let Some((world, area)) = world.filter(|_| follow.work.order.locks()) else {
            return Ok(());
        };
        let world = WorldHandle {
            index: world.index,
            generation: world.generation,
        };
        let (grid, work) = (*area.plots.grid(), Arc::clone(&follow.work));
        let areas = self.0.areas.clone();
        let task =
            move |ctx: &Ctx<'_>| guests::lift(ctx, &work, &grid, world, areas.files().tables()?);
        scheduler::run_on(Owner::World(world), 0, task).map(drop)
    }

    fn tell(&self, follow: &Follow, what: Message) {
        if let Some(player) = follow.work.by {
            self.0.texts.send(Sender::Player(player), vec![what]);
        }
    }

    /// The entities of a chunk have come.
    pub fn entities_came(&self, world: WorldHandle, chunk: ChunkPos) {
        if let Some(edits) = self.0.edits.get() {
            edits.entities_came(world, chunk);
        }
    }

    /// The server has saved chunks of a world.
    pub fn saved(&self, world: WorldHandle, chunks: impl Iterator<Item = [i32; 2]>) {
        let view = self.0.areas.get();
        let areas = view.world(key(world)).unwrap_or_default();
        let Some(name) = areas
            .first()
            .and_then(|area| Some(&*view.area(*area)?.world))
        else {
            return;
        };
        let chunks: BTreeSet<_> = chunks.collect();
        let settled: BTreeSet<_> = {
            let state = self.state();
            let is_settled = |entry: &(&WorkNo, &Known)| entry.1.phase == Phase::Settled;
            state
                .known
                .iter()
                .filter(is_settled)
                .map(|entry| *entry.0)
                .collect()
        };
        let concerns = |(number, work): (WorkNo, &Arc<Work>)| {
            let unsaved = work.unsaved.as_ref();
            settled.contains(&number) && unsaved.is_some_and(|all| !all.is_disjoint(&chunks))
        };
        if view.works().iter().any(concerns) {
            let _: std::result::Result<(), Closed> = self.0.areas.change(|view| {
                view.chunks_saved(name, &chunks, |number| settled.contains(&number));
                Ok(())
            });
        }
        let view = self.0.areas.get();
        let mut state = self.state();
        state.known.retain(|number, known| {
            known.phase != Phase::Settled || view.works().get(*number).is_some()
        });
        if state
            .known
            .values()
            .all(|known| known.phase != Phase::Settled)
        {
            self.0.wake.rest(|topic| topic != Topic::Saved);
        }
    }

    /// A world is about to be unloaded, and saved with that.
    pub fn leave_world(&self, world: WorldHandle) {
        let view = self.0.areas.get();
        let areas = view.world(key(world)).unwrap_or_default();
        let is_here = |work: &Work| {
            let area = view.find(&work.area);
            area.is_some_and(|(number, _)| areas.contains(&number))
        };
        let here = view.works().iter().filter(|(_, work)| is_here(work));
        let here: Vec<_> = here.map(|(number, _)| number).collect();
        let settled = {
            let mut state = self.state();
            let mut settled = Vec::new();
            for number in here {
                let known = state.known.remove(&number);
                if known.is_some_and(|known| known.phase == Phase::Settled) {
                    settled.push(number);
                }
            }
            settled
        };
        self.forget(settled);
        if let Some(edits) = self.0.edits.get() {
            edits.leave_world(world);
        }
    }

    /// Ends all works; the unfinished ones go on after the next start. The server saves its worlds
    /// after this, so nothing has to be done again of those that are finished.
    pub fn stop(&self) {
        let settled: Vec<_> = {
            let mut state = self.state();
            state.is_stopped = true;
            let known = std::mem::take(&mut state.known).into_iter();
            let settled = known.filter(|(_, known)| known.phase == Phase::Settled);
            settled.map(|(number, _)| number).collect()
        };
        if let Some(edits) = self.0.edits.get() {
            edits.stop();
        }
        self.forget(settled);
    }

    fn forget(&self, settled: Vec<WorkNo>) {
        if settled.is_empty() {
            return;
        }
        let _: std::result::Result<(), Closed> = self.0.areas.change(|view| {
            for number in settled {
                view.end_work(number);
            }
            Ok(())
        });
    }
}

impl State {
    fn known(&mut self, number: WorkNo) -> &mut Known {
        self.known.entry(number).or_insert_with(|| Known {
            phase: Phase::Waiting,
            is_large: None,
            tries: 0,
            changed: Changed::default(),
        })
    }
}

/// A plot and its neighbours.
fn around(id: PlotId) -> impl Iterator<Item = PlotId> {
    let near = |at: i32, by: i32| at.saturating_add(by);
    let steps = (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z)));
    steps.map(move |(x, z)| PlotId::new(near(id.x, x), near(id.z, z)))
}
