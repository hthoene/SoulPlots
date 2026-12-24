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
    cells: Option<Arc<[(PlotId, WorkNo)]>>,
    /// Has the whole area, and then nothing else runs in it.
    all: Option<WorkNo>,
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

    /// Whether nothing is locked.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.cells.is_none() && self.all.is_none()
    }

    /// One of the works that have locked something.
    pub fn any(&self) -> Option<WorkNo> {
        let cells = self.cells.as_deref().unwrap_or_default();
        self.all.or_else(|| Some(cells.first()?.1))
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

    /// Locks cells for a work, all or none.
    pub fn lock(
        &mut self,
        ids: impl IntoIterator<Item = PlotId>,
        work: WorkNo,
    ) -> Result<(), Locked> {
        let mut all = self.cells.as_deref().unwrap_or_default().to_vec();
        for id in ids {
            match self.by(id) {
                Some(other) if other != work => return Err(Locked(other)),
                Some(_) => {}
                None => all.push((id, work)),
            }
        }
        all.sort_unstable();
        all.dedup();
        self.cells = (!all.is_empty()).then(|| all.into());
        Ok(())
    }

    /// The work is done: gives its cells back.
    pub fn unlock(&mut self, work: WorkNo) {
        self.all = self.all.filter(|other| *other != work);
        let all = self.cells.as_deref().unwrap_or_default().iter();
        let left: Vec<_> = all.filter(|entry| entry.1 != work).copied().collect();
        self.cells = (!left.is_empty()).then(|| left.into());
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
        assert_eq!(locks.lock_all(WorkNo(3)), Err(Locked(WorkNo(2))));
        locks.unlock(WorkNo(2));
        assert!(locks.is_empty());
        assert_eq!(locks.lock_all(WorkNo(3)), Ok(()));
        assert_eq!(locks.lock([id(9)], WorkNo(4)), Err(Locked(WorkNo(3))));
        locks.unlock(WorkNo(3));
        assert!(locks.is_empty());
    }
}
