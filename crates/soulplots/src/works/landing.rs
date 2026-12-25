//! Plots that went elsewhere stay locked, and their ground stays in its files, until the server has
//! it on the disk in its new place.
//!
//! While something lands, the server is asked every few seconds, all chunks of a world in calls of
//! [`MOST`]. A chunk need not be asked about again after its first yes: Soulshale writes what has
//! changed since the last time for all chunks at once, and a crash leaves all of that or nothing. So a
//! being that walks on from a chunk that is not on the disk to one that was is in exactly one of them.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::abi::chunks::chunk_limits;
use soulkit_server::sdk::{Ctx, Error, Owner, WorldHandle, error, scheduler};
use soulplots_core::store::Closed;
use soulplots_core::work::Left;

use super::Works;
use super::listener::Run;
use super::runner::{Phase, State, named, world_of};
use crate::rights::key;

/// Ticks between two rounds of questions. The server writes about every 30 seconds.
const PAUSE: u64 = 40;
/// The same after a question the server could not answer.
const LONG_PAUSE: u64 = 60 * 20;
/// So many chunks in one call, and one call in a tick.
const MOST: usize = chunk_limits::MAX_ON_DISK_BATCH as usize;
/// So many works are named on the console.
const MOST_NAMED: usize = 10;

/// A work whose ground is done and not on the disk.
#[derive(Debug)]
pub struct Landing {
    /// The chunks at its places that are not on the disk.
    left: [BTreeSet<[i32; 2]>; 2],
    /// Whether the present round began after it was done. The answers of an earlier one may come from
    /// before.
    is_asked: bool,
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

/// The chunks of a call, and their world.
type Batch = (WorldHandle, Vec<(i32, i32)>);

impl Landing {
    pub fn new(left: [BTreeSet<[i32; 2]>; 2], word_after: Duration) -> Self {
        Self {
            left,
            is_asked: false,
            since: Instant::now(),
            word_after,
        }
    }

    /// These are on the disk, at the places `is_here` says. Answers whether that was the last of it.
    fn landed(&mut self, chunks: &BTreeSet<[i32; 2]>, is_here: [bool; 2]) -> bool {
        if self.is_asked {
            for (left, _) in self.left.iter_mut().zip(is_here).filter(|(_, here)| *here) {
                left.retain(|chunk| !chunks.contains(chunk));
            }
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
    pub(super) fn land(&self, run: &Run, chunks: [BTreeSet<[i32; 2]>; 2]) {
        let word_after = Duration::from_secs(self.settings().queue.disk_warning.into());
        let landing = Landing::new(chunks.clone(), word_after);
        // The plots are closed: then they stay locked.
        let _: Result<(), Closed> = self.areas().change(|view| {
            view.land_work(run.number, chunks);
            Ok(())
        });
        self.lift(&run.work);
        self.tell(&run.work, Message::new("work.landing").tone(Tone::Quiet));
        if let Some(known) = self.state().known.get_mut(&run.number)
            && known.phase == Phase::Landing
        {
            known.landing = Some(landing);
        }
        self.ask_soon(PAUSE);
    }

    /// The world of works that have landed is about to go, and nobody can ask about it any more. They
    /// begin once more when it is back.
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
            let batches = this.batches(round);
            this.warn();
            this.ask(round, batches);
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::Background, pause, ask) {
            self.state().asking.is_on = false;
            error!("plots that went elsewhere stay closed until the next one does: {error}");
        }
    }

    /// What is to be asked in this round.
    fn batches(&self, round: u64) -> VecDeque<Batch> {
        let view = self.areas().get();
        let mut chunks: BTreeMap<(u32, u32), BTreeSet<[i32; 2]>> = BTreeMap::new();
        let mut state = self.state();
        if !state.is_round(round) {
            return VecDeque::new();
        }
        for (number, known) in &mut state.known {
            let (Some(landing), Some(work)) = (&mut known.landing, view.works().get(*number))
            else {
                continue;
            };
            landing.is_asked = true;
            for (place, left) in work.places().zip(&landing.left) {
                let area = view.find(&place.area).map(|(area, _)| area);
                if let Some(world) = area.and_then(|area| world_of(&view, area)) {
                    let here = chunks.entry((world.index, world.generation)).or_default();
                    here.extend(left);
                }
            }
        }
        let mut batches = VecDeque::new();
        for ((index, generation), chunks) in chunks {
            let chunks: Vec<_> = chunks.into_iter().map(|[x, z]| (x, z)).collect();
            let world = WorldHandle { index, generation };
            batches.extend(chunks.chunks(MOST).map(|part| (world, part.to_vec())));
        }
        batches
    }

    /// Asks one call after another, and then waits for the next round.
    fn ask(&self, round: u64, mut batches: VecDeque<Batch>) {
        let Some((world, chunks)) = batches.pop_front() else {
            return self.end_round(round, PAUSE);
        };
        let this = self.clone();
        let ask = move |ctx: &Ctx<'_>| {
            match ctx.world(world).chunks_on_disk(&chunks) {
                Ok(answers) => {
                    let yes = chunks.iter().zip(answers).filter(|(_, yes)| *yes);
                    let yes = yes.map(|(&(x, z), _)| [x, z]).collect();
                    this.on_disk(round, world, &yes);
                    this.ask(round, batches);
                }
                Err(error) => this.not_answered(round, &error),
            }
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::World(world), 1, ask) {
            self.not_answered(round, &error);
        }
    }

    fn not_answered(&self, round: u64, error: &Error) {
        error!("the server does not say whether plots that went elsewhere are saved: {error}");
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

    /// The server has these chunks of a world on the disk, as they were when this round asked.
    fn on_disk(&self, round: u64, world: WorldHandle, chunks: &BTreeSet<[i32; 2]>) {
        if chunks.is_empty() {
            return;
        }
        let view = self.areas().get();
        let mut over = Vec::new();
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
                let mut is_here = [false; 2];
                for (place, is_here) in work.places().zip(&mut is_here) {
                    let area = view.find(&place.area).map(|(area, _)| area);
                    let its = area.and_then(|area| world_of(&view, area));
                    *is_here = its.is_some_and(|its| key(its) == key(world));
                }
                if landing.landed(chunks, is_here) {
                    // Not forgotten yet: the state on the disk still has it.
                    (known.phase, known.landing) = (Phase::Settled, None);
                    over.push((*number, Arc::clone(work)));
                }
            }
        }
        for (number, work) in over {
            self.settle(number, &work, <[Left; 2]>::default());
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_work_has_landed_once_each_chunk_was_on_the_disk_since() {
        let one = BTreeSet::from([[0, 0], [0, 1]]);
        let mut landing = Landing::new([one.clone(), one.clone()], Duration::MAX);
        // An answer from before the work was done.
        assert!(!landing.landed(&one, [true, true]));
        landing.is_asked = true;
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
