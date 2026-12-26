//! Works that join plots or take them apart stay noted until the server has the roads on the disk.
//!
//! The server says when it hands chunks to its storage, and that can be a quarter of a minute before
//! they are on the disk. After a crash in between, the plots would be joined and the road between them
//! as before, for good: nothing makes it again, and `/plot condense` would take the gap along.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use soulkit_server::sdk::{Ctx, Owner, WorldHandle, error, scheduler};
use soulplots_core::view::WorkNo;
use soulplots_core::work::Work;

use super::Works;
use super::runner::{Known, Phase, world_of};

/// Ticks between two rounds of questions, and as soon as chunks were handed over: what somebody
/// builds on such a road until its work is crossed off, a crash can cost.
const PAUSE: u64 = 40;
const SHORT_PAUSE: u64 = 5;
/// The same after a question the server could not answer.
const LONG_PAUSE: u64 = 60 * 20;
/// So many chunks in one call.
const MOST: usize = soulkit_server::sdk::abi::chunks::chunk_limits::MAX_ON_DISK_BATCH as usize;
/// A chunk that always changes, as with a redstone clock, is never on the disk as it is. So long after
/// it was handed over, twice the time between two commits, its road is.
const LONGEST: Duration = Duration::from_secs(60);

/// The chunks of a call and the works that wait for them. All of these were done before it.
struct Question {
    world: WorldHandle,
    name: String,
    chunks: Vec<(i32, i32)>,
    works: BTreeSet<WorkNo>,
}

impl Known {
    /// These chunks were handed to the storage. The first time counts.
    pub(super) fn hand_over(&mut self, work: &Work, chunks: &BTreeSet<[i32; 2]>) {
        let now = Instant::now();
        for chunk in work.at.left.unsaved.intersection(chunks) {
            self.handed.entry(*chunk).or_insert(now);
        }
    }
}

/// Those that were handed over so long ago that they are on the disk.
fn overdue(handed: &BTreeMap<[i32; 2], Instant>, now: Instant) -> impl Iterator<Item = [i32; 2]> {
    let is_overdue = move |since: Instant| now.saturating_duration_since(since) >= LONGEST;
    let all = handed.iter().filter(move |(_, since)| is_overdue(**since));
    all.map(|(chunk, _)| *chunk)
}

impl Works {
    /// Asks from now on whether the roads of works that are done are on the disk, until all are.
    pub(super) fn ask_roads(&self) {
        let is_handed = |known: &Known| !known.handed.is_empty();
        let is_soon = self.state().known.values().any(is_handed);
        self.ask_roads_after(if is_soon { SHORT_PAUSE } else { PAUSE });
    }

    fn ask_roads_after(&self, pause: u64) {
        {
            let mut state = self.state();
            if state.is_stopped || state.asks_roads {
                return;
            }
            state.asks_roads = true;
        }
        let this = self.clone();
        let ask = move |_: &Ctx<'_>| {
            let questions = this.questions();
            this.ask_on(questions);
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::Background, pause, ask) {
            self.not_asked(&error);
        }
    }

    fn not_asked(&self, error: &dyn std::fmt::Display) {
        self.state().asks_roads = false;
        error!("the server does not say whether the roads of joined plots are saved: {error}");
    }

    /// What there is to ask, by world.
    fn questions(&self) -> VecDeque<Question> {
        let view = self.areas().get();
        let state = self.state();
        let mut questions: BTreeMap<(u32, u32), Question> = BTreeMap::new();
        for (number, known) in &state.known {
            let work = view.works().get(*number);
            let is_asked = |work: &Work| work.order.changes_joins();
            let Some(work) = work.filter(|it| known.phase == Phase::Settled && is_asked(it)) else {
                continue;
            };
            let Some((at, area)) = view.find(&work.at.area) else {
                continue;
            };
            let Some(world) = world_of(&view, at) else {
                continue;
            };
            let key = (world.index, world.generation);
            let question = questions.entry(key).or_insert_with(|| Question {
                world,
                name: area.world.to_string(),
                chunks: Vec::new(),
                works: BTreeSet::new(),
            });
            let left = work.at.left.unsaved.iter();
            question.chunks.extend(left.map(|&[x, z]| (x, z)));
            question.works.insert(*number);
        }
        questions.into_values().collect()
    }

    /// Asks in one world after another, and then waits for the next round.
    fn ask_on(&self, mut questions: VecDeque<Question>) {
        let is_first = questions.front().map(|question| question.world);
        let Some(world) = is_first else {
            return self.ask_roads_left();
        };
        let this = self.clone();
        let ask = move |ctx: &Ctx<'_>| {
            let Some(question) = questions.pop_front() else {
                return Ok(());
            };
            let mut saved = BTreeSet::new();
            for part in question.chunks.chunks(MOST) {
                match ctx.world(world).chunks_on_disk(part) {
                    Ok(answers) => {
                        let yes = part.iter().zip(answers).filter(|(_, yes)| *yes);
                        saved.extend(yes.map(|(&(x, z), _)| [x, z]));
                    }
                    Err(error) => {
                        this.not_asked(&error);
                        this.ask_roads_after(LONG_PAUSE);
                        return Ok(());
                    }
                }
            }
            this.roads_saved(&question, &saved);
            if questions.is_empty() {
                this.ask_roads_left();
            } else {
                this.ask_on(questions);
            }
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::World(world), 0, ask) {
            self.not_asked(&error);
        }
    }

    /// Crosses these chunks off, and those that must be on the disk by now.
    fn roads_saved(&self, question: &Question, saved: &BTreeSet<[i32; 2]>) {
        let late: Vec<(WorkNo, BTreeSet<_>)> = {
            let (state, now) = (self.state(), Instant::now());
            let known = question.works.iter();
            let known = known.filter_map(|it| Some((*it, state.known.get(it)?)));
            known
                .map(|(number, known)| (number, overdue(&known.handed, now).collect()))
                .collect()
        };
        if !saved.is_empty() {
            self.chunks_saved(&question.name, saved, &question.works);
        }
        // Only for that work: another one may have changed the chunk since.
        for (number, chunks) in late.iter().filter(|(_, chunks)| !chunks.is_empty()) {
            self.chunks_saved(&question.name, chunks, &BTreeSet::from([*number]));
        }
        self.drop_known();
    }

    /// This round is over; begins the next one if some works still wait.
    fn ask_roads_left(&self) {
        self.state().asks_roads = false;
        let view = self.areas().get();
        let is_left = {
            let state = self.state();
            let mut works = view.works().iter();
            works.any(|(number, work)| {
                let known = state.known.get(&number);
                work.order.changes_joins() && known.is_some_and(|it| it.phase == Phase::Settled)
            })
        };
        if is_left {
            self.ask_roads();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_that_always_changes_is_waited_for_until_it_must_be_on_the_disk() {
        let start = Instant::now();
        let handed = BTreeMap::from([([0, 0], start), ([0, 1], start + LONGEST)]);
        let after = |time| overdue(&handed, start + time).collect::<Vec<_>>();
        assert_eq!(after(Duration::ZERO), [[0; 2]; 0]);
        assert_eq!(after(LONGEST), [[0, 0]]);
        assert_eq!(after(LONGEST * 2), [[0, 0], [0, 1]]);
    }
}
