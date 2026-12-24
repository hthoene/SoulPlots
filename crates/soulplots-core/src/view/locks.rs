//! Where work runs: nobody and nothing changes anything there meanwhile.

use std::sync::Arc;

use crate::grid::PlotId;

/// The number of a work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkNo(pub u32);

/// The cells of an area that are locked, each by one work. They may have an owner or not; for a
/// merged plot all of its ids are locked.
#[derive(Clone, Debug, Default)]
pub struct Locks(Option<Arc<Vec<(PlotId, WorkNo)>>>);

/// This work runs there already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Locked(pub WorkNo);

impl Locks {
    /// The work that has locked a cell.
    #[inline]
    pub fn by(&self, id: PlotId) -> Option<WorkNo> {
        let all = self.0.as_deref()?;
        let at = all.binary_search_by_key(&id, |entry| entry.0).ok()?;
        Some(all[at].1)
    }

    /// Whether nothing is locked.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.0.is_none()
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
        let all = Arc::make_mut(self.0.get_or_insert_default());
        for id in new {
            if let Err(at) = all.binary_search_by_key(&id, |entry| entry.0) {
                all.insert(at, (id, work));
            }
        }
        Ok(())
    }

    /// Locks a cell for a work, also one that an older work has. After a crash there can be both: one
    /// that was done but not saved, and one that had begun since. They go one after the other, so
    /// the cell is free once the newer one is done.
    pub fn take(&mut self, id: PlotId, work: WorkNo) {
        let all = Arc::make_mut(self.0.get_or_insert_default());
        match all.binary_search_by_key(&id, |entry| entry.0) {
            Ok(at) => all[at].1 = all[at].1.max(work),
            Err(at) => all.insert(at, (id, work)),
        }
    }

    /// The work is done: gives its cells back.
    pub fn unlock(&mut self, work: WorkNo) {
        let Some(all) = &mut self.0 else {
            return;
        };
        if all.iter().all(|entry| entry.1 == work) {
            self.0 = None;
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
        locks.unlock(WorkNo(1));
        assert_eq!(
            [1, 2, 3].map(|x| locks.by(id(x))),
            [None, None, Some(WorkNo(2))]
        );
        locks.unlock(WorkNo(2));
        assert!(locks.is_empty());
    }
}
