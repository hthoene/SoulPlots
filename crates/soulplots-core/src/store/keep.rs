//! The areas with their plots, and the file they are in.

use std::fmt;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit_protect::{Follow, State};

use super::disk::Disk;
use super::load::{self, any_grid};
use super::{FILE, Plan, Planned, kind};
use crate::flag::Reading;
use crate::set::Plots;
use crate::view::{Area, View};

/// All areas with their plots. Reading takes no lock; a change counts at once and is on the disk
/// a moment later, when whoever has changed something lets [`Store::save`] run in the background.
/// Only that and [`Store::load`] touch files.
///
/// ```
/// use std::sync::Arc;
/// use soulplots_core::flag::Reading;
/// use soulplots_core::grid::{Grid, PlotId};
/// use soulplots_core::plot::Plot;
/// use soulplots_core::store::{Closed, Plan, Planned, Store};
/// use soulplots_core::view::{Rules, View};
/// use soulkit_protect::State;
///
/// # let folder = soulkit::testing::folder("plots-store-example");
/// let area = Planned {
///     name: "plotworld".into(),
///     world: "plotworld".into(),
///     grid: Grid::new(42, 7, None).ok(),
///     rules: Arc::new(Rules::default()),
///     is_sound: true,
/// };
/// let plan = Plan { areas: &[area], is_whole: true };
/// let open = || {
///     let state = Arc::new(State::new(View::default()));
///     let store = Store::new(state, folder.clone(), |problem| panic!("{problem:?}"));
///     assert!(store.load(&(), plan, &Reading::default()).is_empty());
///     store
/// };
/// let store = open();
/// let claimed = store.change(&(), |view| {
///     let (area, _) = view.find("plotworld").ok_or(Closed)?;
///     let area = view.area_mut(area).ok_or(Closed)?;
///     area.plots.insert(Plot::new(PlotId::new(1, 1), 7, 0)).map_err(|_| Closed)
/// });
/// assert!(claimed.is_ok());
/// while store.save(0)? {}
/// assert_eq!(open().get().plots_of(7).count(), 1);
/// # Ok::<(), std::io::Error>(())
/// ```
pub struct Store {
    pub(super) state: Arc<State<View>>,
    /// Whether the file was read. As long as it was not, no plot can be changed.
    is_read: AtomicBool,
    disk: Mutex<Disk>,
    /// Never locked for long, so also for whoever owns a world.
    written: Mutex<Written>,
    report: Box<dyn Fn(Problem) + Send + Sync>,
}

/// What the file has.
#[derive(Clone, Debug, Default)]
pub struct Written {
    /// The plots in it.
    pub view: Arc<View>,
    /// Why the last attempt to write it has failed.
    pub problem: Option<Arc<str>>,
}

/// The plots of an area cannot be changed, because its settings or the file are damaged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Closed;

impl From<Closed> for Message {
    fn from(_: Closed) -> Self {
        Self::new("access.closed")
    }
}

impl Store {
    /// Keeps this state, which nobody else changes. Without areas until [`Self::load`]. `report`
    /// hears what goes wrong while saving, in the background.
    pub fn new(
        state: Arc<State<View>>,
        folder: PathBuf,
        report: impl Fn(Problem) + Send + Sync + 'static,
    ) -> Self {
        Self {
            state,
            is_read: AtomicBool::new(false),
            disk: Mutex::new(Disk::new(folder)),
            written: Mutex::default(),
            report: Box::new(report),
        }
    }

    /// The areas to keep.
    pub fn get(&self) -> Arc<View> {
        self.state.get()
    }

    /// How many daily copies to keep; 0: none are made any more.
    pub fn keep_copies(&self, count: usize) {
        self.disk().copies = count;
    }

    /// Lets the days of copies begin at midnight of the server: `offset` answers how many seconds its
    /// clock is ahead of UTC at a time in milliseconds since 1970.
    pub fn count_days_by(&self, offset: fn(i64) -> i32) {
        self.disk().offset = Some(offset);
    }

    /// Whether the plots are known. If not, the file is damaged and all areas are closed.
    pub fn is_read(&self) -> bool {
        self.is_read.load(Ordering::Acquire)
    }

    /// Changes areas and plots, all or nothing: an error of `edit` changes nothing. Whoever calls
    /// it has the store saved afterwards. `edit` must not call the server.
    pub fn change<R, E: From<Closed>>(
        &self,
        follow: &impl Follow<View>,
        edit: impl FnOnce(&mut View) -> Result<R, E>,
    ) -> Result<R, E> {
        self.state.change(follow, |now| {
            let mut next = now.clone();
            let result = edit(&mut next)?;
            if self.is_allowed(now, &next) {
                Ok((next, result))
            } else {
                Err(Closed.into())
            }
        })
    }

    /// What is unknown must not change: it could not be saved.
    fn is_allowed(&self, now: &View, next: &View) -> bool {
        if !self.is_read() && next.areas().any(|(number, _)| now.area(number).is_none()) {
            return false;
        }
        let mut closed = now.areas().filter(|(_, area)| !area.is_open);
        closed.all(|(number, area)| {
            let next = next.area(number);
            next.is_some_and(|next| next.plots.is_same(&area.plots))
        })
    }

    /// Reads the file, at the start and again after somebody has mended a damaged one. Answers
    /// what is wrong. Once it was read, this does nothing.
    pub fn load(
        &self,
        follow: &impl Follow<View>,
        plan: Plan<'_>,
        reading: &Reading<'_>,
    ) -> Vec<Problem> {
        let mut disk = self.disk();
        if self.is_read() {
            return Vec::new();
        }
        let done = self.state.change(follow, |now| {
            let (view, problems) = load::read(&mut disk, now, plan, reading);
            self.is_read.store(disk.saved.is_some(), Ordering::Release);
            Ok::<_, Closed>((view, problems))
        });
        self.note(&disk, None);
        done.unwrap_or_default()
    }

    /// Puts in an area that was set up while the server runs, or lets another plan of one count.
    /// The grid of one that is there stays. It counts in its world from [`View::load`] on.
    pub fn put(&self, follow: &impl Follow<View>, area: &Planned) {
        let done = self.state.change(follow, |now| {
            let mut next = now.clone();
            // Before the file was read nobody knows its plots.
            let is_open = self.is_read() && area.is_sound && area.grid.is_some();
            if let Some((number, _)) = next.find(&area.name) {
                if let Some(known) = next.area_mut(number) {
                    known.follow(&area.rules);
                    if !is_open {
                        known.replaced_by = None;
                    }
                    known.is_open = is_open && known.replaced_by.is_none();
                }
            } else if let Some(grid) = area.grid.or_else(any_grid) {
                let (name, world) = (Arc::clone(&area.name), Arc::clone(&area.world));
                let mut new = Area::new(name, world, Plots::new(grid));
                new.follow(&area.rules);
                new.is_open = is_open;
                // The name is free.
                let _ = next.insert(new);
            }
            Ok::<_, Closed>((next, ()))
        });
        // Only plots can be refused.
        let _ = done;
    }

    /// Whether the file has plots of an area with this name that is not there now. They would be
    /// back with the next start.
    pub fn has_old_plots(&self, area: &str) -> bool {
        let disk = self.disk();
        let mut plots = disk.others.keys().filter(|(kind, _)| kind == kind::PLOTS);
        plots.any(|(_, key)| load::area_of(key).eq_ignore_ascii_case(area))
    }

    /// Whether something still has to be written.
    pub fn is_saved(&self) -> bool {
        self.disk().is_saved(&self.get())
    }

    /// Whether what was handed to [`save`](Self::save) is on the disk only with a new file that is not
    /// whole yet, because somebody else has changed the present one.
    pub fn waits_for_file(&self) -> bool {
        self.disk().waits_for_file()
    }

    /// Writes what has changed, in the background, and tidies the file up piece by piece. Answers
    /// whether there is more to do. After an error nothing is lost; it has to be called again.
    pub fn save(&self, now_ms: i64) -> io::Result<bool> {
        let mut disk = self.disk();
        let result = disk.save(&self.get(), now_ms);
        self.note(&disk, result.as_ref().err());
        self.tell(disk);
        result
    }

    /// Writes everything, at the end of the plugin.
    pub fn finish(&self, now_ms: i64) -> io::Result<()> {
        let mut disk = self.disk();
        let result = disk.save_at_once(&self.get(), now_ms);
        self.note(&disk, result.as_ref().err());
        self.tell(disk);
        result
    }

    /// What the file has. Does not touch it and does not wait for whoever does.
    pub fn written(&self) -> Written {
        self.written_now().clone()
    }

    /// Keeps how the last attempt to write the file has gone.
    pub(super) fn note(&self, disk: &Disk, error: Option<&io::Error>) {
        let mut written = self.written_now();
        if let Some(view) = disk.in_file() {
            written.view = Arc::clone(view);
        }
        match error {
            // That is the pause before the next attempt. The reason stays the one before.
            Some(error) if error.kind() == ErrorKind::ResourceBusy && written.problem.is_some() => {
            }
            Some(error) => written.problem = Some(format!("{FILE}: {error}").into()),
            None if disk.in_file().is_some() => written.problem = None,
            // The new file is not whole yet.
            None => {}
        }
    }

    fn written_now(&self) -> MutexGuard<'_, Written> {
        self.written.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn tell(&self, mut disk: MutexGuard<'_, Disk>) {
        let notes = std::mem::take(&mut disk.notes);
        drop(disk);
        notes.into_iter().for_each(&self.report);
    }

    pub(super) fn disk(&self) -> MutexGuard<'_, Disk> {
        self.disk.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Store")
            .field("is_read", &self.is_read())
            .finish_non_exhaustive()
    }
}
