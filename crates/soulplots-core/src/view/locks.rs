//! Where work runs: nobody and nothing changes anything there meanwhile.

use std::sync::Arc;

use crate::grid::PlotId;

/// The number of a work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkNo(pub u32);

/// The cells of an area that are locked, each by one work. They may have an owner or not; for a
/// merged plot all of its ids are locked.
#[derive(Clone, Debug, Default)]
pub struct Locks {
    cells: Option<Arc<Vec<(PlotId, WorkNo)>>>,
    /// Has the whole area, and then nothing else runs in it.
    all: Option<WorkNo>,
    /// Works whose ground is done, and that wait only for the disk.
    landed: Option<Arc<Vec<WorkNo>>>,
}

/// This work runs there already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Locked(pub WorkNo);

impl Locks {
    /// The work that has locked a cell.
    #[inline]
    pub fn by(&self, id: PlotId) -> Option<WorkNo> {
        if self.all.is_some() {
            return self.all;
        }
        let all = self.cells.as_deref()?;
        let at = all.binary_search_by_key(&id, |entry| entry.0).ok()?;
        Some(all[at].1)
    }

    /// The ground of a work that has locked something here is done: it reads and writes no more.
    pub fn land(&mut self, work: WorkNo) {
        if !self.has_landed(work) {
            Arc::make_mut(self.landed.get_or_insert_default()).push(work);
        }
    }

    /// Whether the ground of a work is done.
    pub fn has_landed(&self, work: WorkNo) -> bool {
        self.landed.as_ref().is_some_and(|all| all.contains(&work))
    }

    /// Whether nothing is locked.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.cells.is_none() && self.all.is_none()
    }

    /// One of the works that have locked something.
    pub fn any(&self) -> Option<WorkNo> {
        self.all.or_else(|| Some(self.cells.as_deref()?.first()?.1))
    }

    /// Locks the whole area for a work.
    pub fn lock_all(&mut self, work: WorkNo) -> Result<(), Locked> {
        match self.any() {
            Some(other) if other != work => Err(Locked(other)),
            _ => {
                self.all = Some(work);
                Ok(())
            }
        }
    }

    /// Locks cells for a work, all or none. Quick for thousands of works in one change if they come
    /// in the order of their ids.
    pub fn lock(
        &mut self,
        ids: impl IntoIterator<Item = PlotId>,
        work: WorkNo,
    ) -> Result<(), Locked> {
        let mut new = Vec::new();
        for id in ids {
            match self.by(id) {
                Some(other) if other != work => return Err(Locked(other)),
                Some(_) => {}
                None => new.push(id),
            }
        }
        if new.is_empty() {
            return Ok(());
        }
        let all = Arc::make_mut(self.cells.get_or_insert_default());
        for id in new {
            if let Err(at) = all.binary_search_by_key(&id, |entry| entry.0) {
                all.insert(at, (id, work));
            }
        }
        Ok(())
    }

    /// The work is done: gives its cells back.
    pub fn unlock(&mut self, work: WorkNo) {
        self.all = self.all.filter(|other| *other != work);
        if self.has_landed(work) {
            let landed = self.landed.take().map(Arc::unwrap_or_clone);
            let others = landed.into_iter().flatten().filter(|other| *other != work);
            let others: Vec<_> = others.collect();
            self.landed = (!others.is_empty()).then(|| Arc::new(others));
        }
        let Some(all) = &mut self.cells else {
            return;
        };
        if all.iter().all(|entry| entry.1 == work) {
            self.cells = None;
        } else if all.iter().any(|entry| entry.1 == work) {
            Arc::make_mut(all).retain(|entry| entry.1 != work);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_work_at_a_time_has_a_cell() {
        let id = |x| PlotId::new(x, 0);
        let mut locks = Locks::default();
        assert_eq!(locks.lock([id(2), id(1)], WorkNo(1)), Ok(()));
        assert_eq!(
            locks.lock([id(3), id(2)], WorkNo(2)),
            Err(Locked(WorkNo(1)))
        );
        assert_eq!(locks.by(id(3)), None);
        assert_eq!(locks.lock([id(3)], WorkNo(2)), Ok(()));
        locks.land(WorkNo(1));
        locks.land(WorkNo(2));
        locks.unlock(WorkNo(1));
        assert_eq!(
            [1, 2].map(|work| locks.has_landed(WorkNo(work))),
            [false, true]
        );
        assert_eq!(
            [1, 2, 3].map(|x| locks.by(id(x))),
            [None, None, Some(WorkNo(2))]
        );
        assert_eq!(locks.lock_all(WorkNo(3)), Err(Locked(WorkNo(2))));
        locks.unlock(WorkNo(2));
        assert!(locks.is_empty());
        assert_eq!(locks.lock_all(WorkNo(3)), Ok(()));
        assert_eq!(locks.lock([id(9)], WorkNo(4)), Err(Locked(WorkNo(3))));
        locks.unlock(WorkNo(3));
        assert!(locks.is_empty());
    }
}
