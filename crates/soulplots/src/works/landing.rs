//! Works that are done stay noted until the server has their chunks on the disk. Plots that went elsewhere
//! stay locked as long, and their ground stays in its files.
//!
//! Once the ground is done, each of its worlds gets a mark. While something waits, the server is asked
//! every few seconds whether the chunks are on the disk as they were at that mark or later, all of one
//! mark in calls of [`MOST`]. So ground that changes all the time, as with a redstone clock, lands as
//! well. A chunk need not be asked about again after its first yes: Soulshale writes what has changed
//! since the last time for all chunks at once, and a crash leaves all of that or nothing. So a being
//! that walks on from a chunk that is not on the disk to one that was is in exactly one of them.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::abi::chunks::chunk_limits;
use soulkit_server::sdk::{Ctx, Error, ErrorCode, Owner, SaveMark, WorldHandle, error, scheduler};
use soulplots_core::store::Closed;
use soulplots_core::view::{View, WorkNo};
use soulplots_core::work::Chunks;

use super::Works;
use super::listener::Run;
use super::runner::{Phase, State, named, world_of};
use crate::rights::key;

/// Ticks between two rounds of questions. The server writes about every 30 seconds.
const PAUSE: u64 = 40;
/// The same after a question the server could not answer.
const LONG_PAUSE: u64 = 60 * 20;
/// So many chunks in one call, and one call in a tick.
pub(super) const MOST: usize = chunk_limits::MAX_ON_DISK_BATCH as usize;
/// So many works are named on the console.
const MOST_NAMED: usize = 10;

/// A work whose ground is done and not on the disk.
#[derive(Debug)]
pub struct Landing {
    /// The chunks at its places that are not on the disk.
    left: [Chunks; 2],
    /// The moment from which on the chunks at each place have to be on the disk, in the save of its
    /// world. `None` until the first round after the work was done takes it.
    marks: [Option<SaveMark>; 2],
    since: Instant,
    /// The operator hears of it when it has taken so long.
    word_after: Duration,
}

/// The rounds of questions. Only one goes on at a time.
#[derive(Debug, Default)]
pub struct Asking {
    round: u64,
    is_on: bool,
}

/// What a step of a round does in a world.
#[derive(Debug)]
enum Step {
    /// Takes the mark for works that have none there.
    Mark(WorldHandle),
    /// Asks about chunks since a mark.
    Ask(WorldHandle, SaveMark, Vec<(i32, i32)>),
}

impl Landing {
    pub fn new(left: [Chunks; 2], word_after: Duration) -> Self {
        Self {
            left,
            marks: [None; 2],
            since: Instant::now(),
            word_after,
        }
    }

    /// These are on the disk as they were once it was done, at the places `is_here` says. Answers
    /// whether that was the last of it.
    fn landed(&mut self, chunks: &Chunks, is_here: [bool; 2]) -> bool {
        for (left, _) in self.left.iter_mut().zip(is_here).filter(|(_, here)| *here) {
            left.retain(|chunk| !chunks.contains(chunk));
        }
        self.left.iter().all(BTreeSet::is_empty)
    }

    /// How long it has waited, if the operator has to hear of that now.
    fn word(&mut self, now: Instant) -> Option<Duration> {
        let waited = now.saturating_duration_since(self.since);
        let is_due = waited >= self.word_after;
        if is_due {
            self.word_after = waited.saturating_mul(2);
        }
        is_due.then_some(waited)
    }
}

impl Works {
    /// The ground of a work is done, with these chunks changed at its places.
    pub(super) fn land(&self, run: &Run, chunks: [Chunks; 2]) {
        let word_after = Duration::from_secs(self.settings().queue.disk_warning.into());
        let landing = Landing::new(chunks.clone(), word_after);
        // The plots are closed: then they stay locked.
        let _: Result<(), Closed> = self.areas().change(|view| {
            view.land_work(run.number, chunks);
            Ok(())
        });
        self.lift(&run.work);
        self.tell(&run.work, Message::new("work.landing"));
        if let Some(known) = self.state().known.get_mut(&run.number)
            && known.phase == Phase::Landing
        {
            known.landing = Some(landing);
        }
        self.ask_soon(PAUSE);
    }

    /// The plots of a work are free, and these chunks are not on the disk.
    pub(super) fn wait_for_disk(&self, number: WorkNo, chunks: [Chunks; 2]) {
        if let Some(known) = self.state().known.get_mut(&number)
            && known.phase == Phase::Settled
            && chunks.iter().any(|chunks| !chunks.is_empty())
        {
            known.landing = Some(Landing::new(chunks, Duration::MAX));
        }
        self.ask_soon(PAUSE);
        self.drop_known();
    }

    /// The world of works that wait for the disk about to go, and nobody can ask about it any more. They
    /// go on when it is back.
    pub(super) fn ask_others(&self) {
        // The question that was on its way there gets no answer.
        self.state().asking.is_on = false;
        self.ask_soon(PAUSE);
    }

    /// Begins the next round after a pause, unless one goes on or nothing waits for it.
    fn ask_soon(&self, pause: u64) {
        let round = {
            let mut state = self.state();
            let is_waited_for = state.known.values().any(|known| known.landing.is_some());
            if state.is_stopped || state.asking.is_on || !is_waited_for {
                return;
            }
            state.asking.is_on = true;
            state.asking.round += 1;
            state.asking.round
        };
        let this = self.clone();
        let ask = move |_: &Ctx<'_>| {
            let steps = this.steps(round);
            this.warn();
            this.step_on(round, steps);
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::Background, pause, ask) {
            self.state().asking.is_on = false;
            error!(
                "works stay noted until the next one is done, and plots that went elsewhere closed: {error}"
            );
        }
    }

    /// What is to be done in this round.
    fn steps(&self, round: u64) -> VecDeque<Step> {
        let view = self.areas().get();
        let mut state = self.state();
        if !state.is_round(round) {
            return VecDeque::new();
        }
        let mut unmarked: Vec<WorldHandle> = Vec::new();
        // Mostly one or two marks.
        let mut chunks: Vec<(WorldHandle, SaveMark, Chunks)> = Vec::new();
        state.each_place(&view, |world, landing, at| {
            let left = &landing.left[at];
            if left.is_empty() {
                return;
            }
            let Some(mark) = landing.marks[at] else {
                if !unmarked.iter().any(|one| key(*one) == key(world)) {
                    unmarked.push(world);
                }
                return;
            };
            match chunks.iter_mut().find(|(_, one, _)| *one == mark) {
                Some((.., chunks)) => chunks.extend(left),
                None => chunks.push((world, mark, left.clone())),
            }
        });
        drop(state);
        let mut steps: VecDeque<_> = unmarked.into_iter().map(Step::Mark).collect();
        for (world, mark, chunks) in chunks {
            let chunks: Vec<_> = chunks.into_iter().map(|[x, z]| (x, z)).collect();
            let parts = chunks.chunks(MOST);
            steps.extend(parts.map(|part| Step::Ask(world, mark, part.to_vec())));
        }
        steps
    }

    /// Does one step after another, and then waits for the next round.
    fn step_on(&self, round: u64, mut steps: VecDeque<Step>) {
        let Some(step) = steps.pop_front() else {
            return self.end_round(round, PAUSE);
        };
        let this = self.clone();
        let world = match &step {
            Step::Mark(world) | Step::Ask(world, ..) => *world,
        };
        let task = move |ctx: &Ctx<'_>| {
            let place = ctx.world(world);
            let done = match step {
                Step::Mark(_) => place.save_mark().map(|mark| this.mark(round, world, mark)),
                Step::Ask(_, mark, chunks) => match place.chunks_on_disk_since(mark, &chunks) {
                    Ok(answers) => {
                        let yes = chunks.iter().zip(answers).filter(|(_, yes)| *yes);
                        let yes = yes.map(|(&(x, z), _)| [x, z]).collect();
                        this.on_disk(round, mark, &yes);
                        Ok(())
                    }
                    // The world was loaded anew, so the next round takes another one.
                    Err(e) if e.code() == ErrorCode::InvalidArgument => {
                        this.unmark(mark);
                        Ok(())
                    }
                    Err(e) => Err(e),
                },
            };
            match done {
                Ok(()) => this.step_on(round, steps),
                Err(error) => this.not_answered(round, &error),
            }
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::World(world), 1, task) {
            self.not_answered(round, &error);
        }
    }

    /// The works that have no mark in this world get this one. All of them were done before.
    fn mark(&self, round: u64, world: WorldHandle, mark: SaveMark) {
        let view = self.areas().get();
        let mut state = self.state();
        if state.is_round(round) {
            state.each_place(&view, |its, landing, at| {
                if key(its) == key(world) {
                    landing.marks[at].get_or_insert(mark);
                }
            });
        }
    }

    fn unmark(&self, mark: SaveMark) {
        let mut state = self.state();
        let landings = state.known.values_mut();
        for landing in landings.filter_map(|known| known.landing.as_mut()) {
            for own in landing.marks.iter_mut().filter(|own| **own == Some(mark)) {
                *own = None;
            }
        }
    }

    fn not_answered(&self, round: u64, error: &Error) {
        error!("the server does not say whether the ground of works is saved: {error}");
        self.end_round(round, LONG_PAUSE);
    }

    fn end_round(&self, round: u64, pause: u64) {
        {
            let mut state = self.state();
            if !state.is_round(round) {
                return;
            }
            state.asking.is_on = false;
        }
        self.ask_soon(pause);
    }

    /// The server has these chunks on the disk as they were at this mark or later.
    fn on_disk(&self, round: u64, mark: SaveMark, chunks: &Chunks) {
        if chunks.is_empty() {
            return;
        }
        let view = self.areas().get();
        let (mut over, mut forgotten) = (Vec::new(), Vec::new());
        {
            let mut state = self.state();
            if !state.is_round(round) {
                return;
            }
            for (number, known) in &mut state.known {
                let (Some(landing), Some(work)) = (&mut known.landing, view.works().get(*number))
                else {
                    continue;
                };
                let is_here = landing.marks.map(|own| own == Some(mark));
                if !landing.landed(chunks, is_here) {
                    continue;
                }
                if known.phase == Phase::Settled {
                    known.landing = None;
                    forgotten.push(*number);
                } else {
                    // Not forgotten yet: the state on the disk still has it.
                    (known.phase, known.landing) = (Phase::Settled, None);
                    over.push((*number, Arc::clone(work)));
                }
            }
        }
        self.forget(&forgotten);
        self.drop_known();
        for (number, work) in over {
            self.settle(number, &work, <[Chunks; 2]>::default());
        }
    }

    /// Tells the operator which plots have been closed for long.
    fn warn(&self) {
        let view = self.areas().get();
        let (mut names, mut longest) = (Vec::new(), Duration::ZERO);
        {
            let (mut state, now) = (self.state(), Instant::now());
            for (number, known) in &mut state.known {
                let waited = known.landing.as_mut().and_then(|it| it.word(now));
                if let Some((waited, work)) = waited.zip(view.works().get(*number)) {
                    longest = longest.max(waited);
                    names.push(named(*number, work));
                }
            }
        }
        if names.is_empty() {
            return;
        }
        if let Some(more) = names.len().checked_sub(MOST_NAMED).filter(|more| *more > 0) {
            names.truncate(MOST_NAMED);
            names.push(format!("+{more}"));
        }
        let line = Message::new("work.not-on-disk")
            .arg(names.join(", "))
            .arg(longest.as_secs().to_string());
        self.texts()
            .send(Sender::Console, vec![line.tone(Tone::Error)]);
    }
}

impl State {
    /// Whether this round of questions still goes on.
    const fn is_round(&self, round: u64) -> bool {
        self.asking.is_on && self.asking.round == round && !self.is_stopped
    }

    /// Each place of what is landing whose world is loaded, with its number there.
    fn each_place(&mut self, view: &View, mut each: impl FnMut(WorldHandle, &mut Landing, usize)) {
        for (number, known) in &mut self.known {
            let (Some(landing), Some(work)) = (&mut known.landing, view.works().get(*number))
            else {
                continue;
            };
            for (at, place) in work.places().enumerate() {
                let area = view.find(&place.area).map(|(area, _)| area);
                if let Some(world) = area.and_then(|area| world_of(view, area)) {
                    each(world, landing, at);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_work_has_landed_once_each_chunk_was_on_the_disk_since() {
        let one = BTreeSet::from([[0, 0], [0, 1]]);
        let mut landing = Landing::new([one.clone(), one.clone()], Duration::MAX);
        // An answer about another mark.
        assert!(!landing.landed(&one, [false, false]));
        assert!(!landing.landed(&BTreeSet::from([[0, 0]]), [true, true]));
        assert!(!landing.landed(&BTreeSet::from([[0, 1]]), [false, true]));
        assert!(landing.landed(&BTreeSet::from([[0, 1]]), [true, false]));
    }

    #[test]
    fn the_operator_hears_of_a_long_wait_less_and_less_often() {
        let mut landing = Landing::new(<_>::default(), Duration::from_secs(120));
        let start = landing.since;
        let heard = (0..=1000).filter(|&second| {
            let now = start + Duration::from_secs(second);
            landing.word(now).is_some()
        });
        assert_eq!(heard.collect::<Vec<_>>(), [120, 240, 480, 960]);
    }
}
