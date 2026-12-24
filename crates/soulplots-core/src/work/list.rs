//! The works that are not done yet.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::Component;
use crate::grid::{Grid, Joins, Plan, PlotId};
use crate::view::{View, WorkNo};

/// What a work does. Roads, walls and signs around its plots follow by themselves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// Puts the untouched ground back.
    Clear,
    /// The same for plots that are free now.
    Delete,
    /// Makes the roads between joined plots part of them.
    Merge,
    /// Brings the roads back between plots that were joined.
    Unlink,
    /// The same if the plots are free now, so that their walls change as well.
    Release,
    /// Gives walls the tops that fit whether the plots have an owner.
    Frame,
    /// Only writes the signs anew.
    Signs,
    /// Gives a component other blocks.
    Set {
        /// Which one.
        component: Component,
        /// The blocks as text.
        blocks: Box<str>,
        /// Decides which of several blocks comes where.
        seed: u64,
    },
    /// Changes the biome to the one with this name.
    Biome(Box<str>),
    /// Makes the ground of the whole area, roads and unowned plots included.
    Ground,
}

/// Something to do on the ground of some plots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    /// The full name of the area.
    pub area: Arc<str>,
    /// What to do.
    pub order: Order,
    /// The ids it is about, with the parts of the road that belonged to them before it.
    pub lots: Vec<(PlotId, Joins)>,
    /// The ids whose signs may have to come, go or change.
    pub signs: Vec<PlotId>,
    /// The player who wanted it; `None` for the console.
    pub by: Option<u128>,
    /// `None` until the ground is done. From then on its chunks that the server has not saved yet:
    /// if it crashes, these are as before and have to be done again, and only these, because
    /// players may have built in the others meanwhile.
    pub unsaved: Option<BTreeSet<[i32; 2]>>,
}

/// The works that are not done yet, the oldest first.
#[derive(Clone, Debug, Default)]
pub struct Works {
    all: Arc<Vec<(WorkNo, Arc<Work>)>>,
    last: u32,
}

impl Order {
    /// Whether nobody may change anything on the plots until it is done. Only works that touch
    /// nothing inside of them do without.
    pub const fn locks(&self) -> bool {
        !matches!(self, Self::Frame | Self::Signs)
    }
}

impl Work {
    /// Where it changes something in this grid: its cells.
    pub fn plans(&self, grid: &Grid) -> Vec<Plan> {
        if self.order == Order::Ground {
            grid.extent().into_iter().collect()
        } else {
            let ids = self.lots.iter().map(|(id, _)| *id);
            ids.map(|id| grid.whole_cell(id)).collect()
        }
    }
}

impl Works {
    /// All of them, the oldest first.
    pub fn iter(&self) -> impl Iterator<Item = (WorkNo, &Arc<Work>)> {
        self.all.iter().map(|(number, work)| (*number, work))
    }

    /// The one with this number.
    pub fn get(&self, number: WorkNo) -> Option<&Arc<Work>> {
        let at = self.all.binary_search_by_key(&number, |entry| entry.0);
        Some(&self.all[at.ok()?].1)
    }

    /// Whether both are the same list, not only equal.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.all, &other.all)
    }

    /// Never gives this number or a lower one to a new work.
    pub fn skip(&mut self, number: WorkNo) {
        self.last = self.last.max(number.0);
    }

    fn put(&mut self, number: WorkNo, work: Work) {
        self.skip(number);
        let all = Arc::make_mut(&mut self.all);
        let at = all.partition_point(|entry| entry.0 < number);
        all.insert(at, (number, Arc::new(work)));
    }
}

impl View {
    /// Puts in a work and locks its plots. The caller has looked whether they are free.
    pub(super) fn add_work(&mut self, work: Work) -> WorkNo {
        let number = WorkNo(self.works.last.saturating_add(1));
        self.put_work(number, work);
        number
    }

    /// Puts back a work from a file. An error if there is no such area now.
    pub fn restore_work(&mut self, number: WorkNo, work: Work) -> Result<(), Box<Work>> {
        self.works.skip(number);
        if self.find(&work.area).is_none() {
            return Err(Box::new(work));
        }
        self.put_work(number, work);
        Ok(())
    }

    fn put_work(&mut self, number: WorkNo, work: Work) {
        let area = self.find(&work.area).map(|(area, _)| area);
        if let Some(area) = area.and_then(|area| self.area_mut(area))
            && work.order.locks()
        {
            if work.order == Order::Ground {
                // As below.
                let _ = area.locks.lock_all(number);
            }
            for &(id, _) in &work.lots {
                // Two works on a plot can only come from a file somebody has edited. The one
                // that has it keeps it.
                let _ = area.locks.lock([id], number);
            }
        }
        self.works.put(number, work);
    }

    /// The ground of a work is done: its plots are free for the next one. It is noted until the
    /// server has saved these chunks.
    pub fn settle_work(&mut self, number: WorkNo, unsaved: BTreeSet<[i32; 2]>) {
        if unsaved.is_empty() {
            self.end_work(number);
            return;
        }
        let all = Arc::make_mut(&mut self.works.all);
        let Some((_, work)) = all.iter_mut().find(|entry| entry.0 == number) else {
            return;
        };
        let work = Arc::make_mut(work);
        work.unsaved = Some(unsaved);
        let area = Arc::clone(&work.area);
        self.unlock(&area, number);
    }

    /// The server has saved chunks of a world. `is_settled` says which works were done before.
    pub fn chunks_saved(
        &mut self,
        world: &str,
        chunks: &BTreeSet<[i32; 2]>,
        is_settled: impl Fn(WorkNo) -> bool,
    ) {
        let concerns = |(number, work): &(WorkNo, &Arc<Work>)| {
            let is_here = self
                .find(&work.area)
                .is_some_and(|area| area.1.world.eq_ignore_ascii_case(world));
            is_here && is_settled(*number)
        };
        let settled: Vec<_> = self
            .works
            .iter()
            .filter(concerns)
            .map(|entry| entry.0)
            .collect();
        for number in settled {
            let unsaved = self
                .works
                .get(number)
                .and_then(|work| work.unsaved.as_ref());
            let Some(unsaved) = unsaved.filter(|all| !all.is_disjoint(chunks)) else {
                continue;
            };
            let left = unsaved - chunks;
            self.settle_work(number, left);
        }
    }

    fn unlock(&mut self, area: &str, number: WorkNo) {
        let area = self.find(area).map(|(area, _)| area);
        if let Some(area) = area.and_then(|area| self.area_mut(area)) {
            area.locks.unlock(number);
        }
    }

    /// A work is over and forgotten: its plots are free for the next one.
    pub fn end_work(&mut self, number: WorkNo) -> Option<Arc<Work>> {
        let work = Arc::clone(self.works.get(number)?);
        Arc::make_mut(&mut self.works.all).retain(|entry| entry.0 != number);
        self.unlock(&work.area, number);
        Some(work)
    }
}
