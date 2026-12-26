//! What chunks say of the works that are done in them.
//!
//! The plots of most works are free as soon as their ground is done, some time before the server has it
//! on the disk. After a crash in between, the work has to be done again where that was lost, and only
//! there: elsewhere the next owner may have built already. So each chunk gets the mark of the work before
//! anybody can build there. The server saves it together with the blocks, so a chunk on the disk without
//! the mark has the old ground and nothing newer, and one with it has the new ground.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulkit::pos::BlockPos;
use soulkit_server::sdk::{Ctx, DataHolder, Owner, Result, World, WorldHandle, scheduler};
use soulplots_core::view::View;
use soulplots_core::work::{Chunks, Work};

use super::Works;
use super::landing::MOST;
use super::listener::Run;
use super::runner::place;

/// The marks of a chunk, the newest last.
const KEY: &str = "works";
/// So many stay in any case. More only as long as their works are noted.
const FEW: usize = 8;
/// So many chunks are looked at at once, which can have to be loaded.
const READ_AT_ONCE: usize = 64;
/// So many are marked at once, that is in a tick, while the plots wait. They were changed just now, so
/// most are loaded still, and each takes a few microseconds.
const PUT_AT_ONCE: usize = 256;

/// A chunk at one of the places of a work.
type Spot = (usize, WorldHandle, [i32; 2]);

/// What is done with the chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Put,
    Read,
}

/// Goes through chunks, some at a time.
struct Round {
    run: Arc<Run>,
    way: Way,
    mark: i64,
    state: Mutex<State>,
}

struct State {
    left: Vec<Spot>,
    open: usize,
    /// Those that have the mark, at each place.
    marked: [Chunks; 2],
    /// Those of them that are not on the disk: the server has run on since the work was done, and only
    /// the plugin has started anew. Only asked when marks are read.
    unsaved: [Chunks; 2],
    failure: Option<String>,
}

/// The marks of a chunk with one more. Those of works nobody can do again go.
fn with(mut marks: Vec<i64>, mark: i64, is_noted: impl Fn(i64) -> bool) -> Vec<i64> {
    marks.retain(|one| *one != mark);
    marks.push(mark);
    let spare = marks.len().saturating_sub(FEW);
    let mut at = 0;
    marks.retain(|one| {
        at += 1;
        at > spare || is_noted(*one)
    });
    marks
}

/// The chunks of the plots of a work.
fn chunks_of(view: &View, work: &Work, at: usize) -> Chunks {
    let place = work.places().nth(at).filter(|_| work.order.locks());
    let area = place.and_then(|place| Some((place, view.find(&place.area)?.1)));
    let Some((place, area)) = area else {
        return Chunks::new();
    };
    let plans = work.plans(place, area.plots.grid());
    let all = plans.iter().flat_map(|plan| {
        let [low, high] = [plan.min, plan.max].map(|[x, z]| BlockPos::new(x, 0, z));
        let along = |low: i32, high: i32| low >> 4..=high >> 4;
        along(low.x, high.x).flat_map(move |x| along(low.z, high.z).map(move |z| [x, z]))
    });
    all.collect()
}

impl Works {
    /// The ground of a work is done, with these chunks changed at its places: marks them, and then its
    /// plots are free. Chunks of its plots that others have changed just before count as well: what the
    /// work has found right there is not on the disk.
    pub(super) fn leave_marks(&self, run: &Arc<Run>, changed: [Chunks; 2]) {
        let view = self.areas().get();
        let asked = run.work.places().enumerate().filter_map(|(at, its)| {
            let (_, world) = place(&view, its)?;
            let rest = &chunks_of(&view, &run.work, at) - &changed[at];
            Some((at, world, rest.into_iter().collect::<Vec<_>>()))
        });
        let asked = asked.collect();
        self.mark_unsaved(run, changed, asked);
    }

    /// Asks in one world after another which chunks are not on the disk, and marks all then.
    fn mark_unsaved(
        &self,
        run: &Arc<Run>,
        mut changed: [Chunks; 2],
        mut asked: Vec<(usize, WorldHandle, Vec<[i32; 2]>)>,
    ) {
        let Some((at, world, mut rest)) = asked.pop() else {
            return self.go_through(run, Way::Put, &changed);
        };
        if rest.is_empty() {
            return self.mark_unsaved(run, changed, asked);
        }
        let again = Arc::clone(run);
        let task = move |ctx: &Ctx<'_>| {
            let works = &again.works;
            let part = rest.split_off(rest.len().saturating_sub(MOST));
            let packed: Vec<_> = part.iter().map(|&[x, z]| (x, z)).collect();
            match ctx.world(world).chunks_on_disk(&packed) {
                Ok(answers) => {
                    let unsaved = part.iter().zip(answers).filter(|(_, is_saved)| !is_saved);
                    changed[at].extend(unsaved.map(|(chunk, _)| *chunk));
                    asked.push((at, world, rest));
                    works.mark_unsaved(&again, changed, asked);
                }
                Err(error) => works.failed(&again, &error.to_string(), false),
            }
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::World(world), 0, task) {
            self.failed(run, &error.to_string(), false);
        }
    }

    /// Looks which chunks of a work that was done before a crash have to be done again.
    pub(super) fn read_marks(&self, run: &Arc<Run>) {
        let mut left = run.work.places().map(|place| place.left.clone());
        let left = [left.next(), left.next()].map(Option::unwrap_or_default);
        self.go_through(run, Way::Read, &left);
    }

    fn go_through(&self, run: &Arc<Run>, way: Way, chunks: &[Chunks; 2]) {
        let view = self.areas().get();
        let mut left = Vec::new();
        for (at, its) in run.work.places().enumerate() {
            match place(&view, its) {
                Some((_, world)) => left.extend(chunks[at].iter().map(|&it| (at, world, it))),
                None if chunks[at].is_empty() => {}
                None => return self.failed(run, "its world is gone", false),
            }
        }
        let round = Arc::new(Round {
            run: Arc::clone(run),
            way,
            mark: run.work.mark.unwrap_or_default(),
            state: Mutex::new(State {
                left,
                open: 1,
                marked: <_>::default(),
                unsaved: <_>::default(),
                failure: None,
            }),
        });
        let at_once = match way {
            Way::Put => PUT_AT_ONCE,
            Way::Read => READ_AT_ONCE,
        };
        for _ in 1..at_once {
            round.next();
        }
        round.over();
    }
}

impl Round {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Asks for one more chunk.
    fn next(self: &Arc<Self>) {
        let spot = {
            let mut state = self.state();
            let spot = state.left.pop();
            state.open += usize::from(spot.is_some());
            spot
        };
        let Some((at, world, [x, z])) = spot else {
            return;
        };
        let this = Arc::clone(self);
        let asked = World(world).request_chunk(x, z, true, move |ctx| {
            match this.visit(ctx, world, [x, z]) {
                Ok(Some(is_saved)) => {
                    let mut state = this.state();
                    state.marked[at].insert([x, z]);
                    if !is_saved {
                        state.unsaved[at].insert([x, z]);
                    }
                }
                Ok(None) => {}
                Err(error) => this.fail(error.to_string()),
            }
            this.next();
            this.over();
            Ok(())
        });
        if let Err(error) = asked {
            self.fail(error.to_string());
            self.over();
        }
    }

    fn fail(&self, why: String) {
        let mut state = self.state();
        state.left.clear();
        state.failure.get_or_insert(why);
    }

    /// Whether a chunk with the mark is on the disk as it is now; `None` for one without it.
    fn visit(&self, ctx: &Ctx<'_>, world: WorldHandle, [x, z]: [i32; 2]) -> Result<Option<bool>> {
        let place = ctx.world(world);
        let data = place.chunk_data(x, z);
        let marks: Vec<i64> = data.get_data(KEY)?.unwrap_or_default();
        if self.way == Way::Put {
            let view = self.run.works.areas().get();
            let is_noted = |mark| view.works().iter().any(|(_, work)| work.mark == Some(mark));
            data.put_data(KEY, with(marks, self.mark, is_noted))?;
            return Ok(Some(false));
        }
        if !marks.contains(&self.mark) {
            return Ok(None);
        }
        Ok(Some(place.chunks_on_disk(&[(x, z)])? == [true]))
    }

    /// One chunk less is open. Goes on with the work after the last one.
    fn over(&self) {
        let (marked, unsaved, failure) = {
            let mut state = self.state();
            state.open -= 1;
            if state.open > 0 {
                return;
            }
            let state = &mut *state;
            let [marked, unsaved] = [&mut state.marked, &mut state.unsaved].map(std::mem::take);
            (marked, unsaved, state.failure.take())
        };
        let works = &self.run.works;
        match (failure, self.way) {
            (Some(why), _) => works.failed(&self.run, &format!("its chunks: {why}"), false),
            (None, Way::Put) => works.free(&self.run, marked),
            (None, Way::Read) => works.resume(&self.run, &marked, unsaved),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_forgets_only_marks_nobody_needs() {
        let mut marks = Vec::new();
        for mark in 0..20 {
            marks = with(marks, mark, |one| one == 3);
        }
        assert_eq!(marks, [3, 12, 13, 14, 15, 16, 17, 18, 19]);
        assert_eq!(with(vec![1, 2], 1, |_| false), [2, 1]);
    }
}
