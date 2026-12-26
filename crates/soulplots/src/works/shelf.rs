//! The files of works that are not done, and the backups they become.
//!
//! A work has a folder with its number until its end is on the disk. In it lies the ground of its
//! places, and for a while the backups of plots that go elsewhere. All functions touch files.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use souledit_core::history::HistoryError;
use souledit_world::Tables;
use soulkit::files::NewFile;
use soulplots_core::backup::{self, Backup, Backups, Limits, Why};
use soulplots_core::original::Originals;
use soulplots_core::settings;
use soulplots_core::view::WorkNo;
use soulplots_core::work::{Keeper, Kept, Order, Which, Work};

/// See the module.
#[derive(Debug)]
pub struct Shelf {
    works: PathBuf,
    backups: Backups,
    originals: Originals,
    since: PathBuf,
    /// How many bytes the ground takes that has arrived, at most; exact after each tidying.
    arrived: AtomicU64,
}

impl Shelf {
    /// In the folder of the plugin.
    pub fn new(folder: &Path) -> Self {
        Self {
            works: folder.join("works"),
            backups: Backups::new(folder.join(backup::FOLDER)),
            originals: Originals::of(folder),
            since: folder.join("arrived-since"),
            arrived: AtomicU64::new(0),
        }
    }

    /// All backups.
    pub const fn backups(&self) -> &Backups {
        &self.backups
    }

    /// The ground single plots had before.
    pub const fn originals(&self) -> &Originals {
        &self.originals
    }

    fn folder(&self, number: WorkNo) -> PathBuf {
        self.works.join(number.0.to_string())
    }

    /// Where the ground of a place is written to.
    pub fn ground(&self, number: WorkNo, which: Which) -> PathBuf {
        self.folder(number).join(match which {
            Which::Here => "here",
            Which::Goal => "goal",
        })
    }

    /// Where the backups of a place wait until they get to the other one.
    fn waiting(&self, number: WorkNo, which: Which) -> PathBuf {
        self.folder(number).join(match which {
            Which::Here => "backups-here",
            Which::Goal => "backups-goal",
        })
    }

    /// Throws away ground that was written down in an attempt that was cut off.
    pub fn begin(&self, number: WorkNo) -> io::Result<()> {
        for which in [Which::Here, Which::Goal] {
            remove(&self.ground(number, which))?;
        }
        Ok(())
    }

    /// The schematic a work puts on its plots.
    pub fn schematic(&self, number: WorkNo) -> PathBuf {
        self.folder(number).join("schematic")
    }

    /// Copies a schematic for a work, which then does not mind what happens to the file.
    pub fn take(&self, number: WorkNo, from: &Path) -> io::Result<()> {
        let to = self.schematic(number);
        fs::create_dir_all(self.folder(number))?;
        fs::copy(from, &to)?;
        // Not the rights of the other file: one that is read-only could not be synced.
        File::open(to)?.sync_all()
    }

    /// The ground of a place.
    pub fn open(
        &self,
        number: WorkNo,
        which: Which,
        tables: &Tables,
    ) -> Result<Arc<Kept>, HistoryError> {
        let path = Keeper::path(&self.ground(number, which));
        Kept::open(&path, tables).map(Arc::new)
    }

    /// The ground is written down: checks the files and puts them and the backups where they belong,
    /// before anything changes. Can be cut off and done again.
    pub fn prepare(
        &self,
        number: WorkNo,
        work: &Work,
        (settings, now_ms): (&settings::Backup, i64),
        tables: &Tables,
    ) -> Result<(), HistoryError> {
        let at = (&*work.at.area, work.at.id());
        let here = Keeper::path(&self.ground(number, Which::Here));
        if let Order::Load { file, .. } = &work.order
            && !work.order.lays_schematic()
        {
            fs::create_dir_all(self.ground(number, Which::Here))?;
            let backup = self.backups.path(at.0, at.1, file);
            // The backup may have to make room for a newer one, but its content stays.
            if fs::hard_link(&backup, &here).is_err() {
                // Never on a link to the backup itself: that would empty it.
                remove(&here)?;
                fs::copy(&backup, &here)?;
            }
        }
        for which in [Which::Here, Which::Goal] {
            let path = Keeper::path(&self.ground(number, which));
            if path.try_exists()? {
                Kept::open(&path, tables)?;
                File::open(path)?.sync_all()?;
            }
        }
        if work.has_backup {
            let backup = Backup::new(&work.at, Why::of(&work.order), work.by, now_ms);
            self.backups.put(at, &here, &backup, &settings.limits())?;
        }
        match work.order {
            Order::Note => self.originals.put(at.0, &here)?,
            Order::Delete | Order::Release if settings.delete_on_unclaim => {
                self.backups.put_away(at, &settings.limits(), now_ms)?;
            }
            Order::Move { .. } | Order::Swap { .. } => {
                let has_goal = matches!(work.order, Order::Swap { .. });
                for which in [Which::Here, Which::Goal] {
                    if let Some(place) = work.place(which)
                        && (has_goal || which == Which::Here)
                    {
                        let into = self.waiting(number, which);
                        self.backups.take(&place.area, place.id(), &into)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Gives the backups of plots that went elsewhere to them. Can be cut off and done again.
    pub fn give(&self, number: WorkNo, work: &Work) -> io::Result<()> {
        for (from, to) in [(Which::Here, Which::Goal), (Which::Goal, Which::Here)] {
            if let Some(place) = work.place(to) {
                let from = self.waiting(number, from);
                self.backups.give(&place.area, place.id(), &from)?;
            }
        }
        Ok(())
    }

    /// Notes which ground a work has brought to its plots, for the case that the server crashes, and
    /// that older ground is gone. After [`Self::give`]; can be cut off and done again.
    pub fn arrive(
        &self,
        number: WorkNo,
        work: &Work,
        (settings, now_ms): (&settings::Backup, i64),
    ) -> io::Result<()> {
        let arrivals = work.order.arrivals();
        if arrivals.is_empty() {
            if work.order.replaces_ground() {
                let at = &work.at;
                self.backups.forget_arrived(&at.area, at.id())?;
            }
            return Ok(());
        }
        let limits = settings.limits();
        if limits.arrived_ms == 0 {
            return Ok(());
        }
        for &(to, from) in arrivals {
            let (Some(place), Some(seed)) = (work.place(to), work.order.seed()) else {
                continue;
            };
            self.arrivals().began(now_ms)?;
            // The work still needs its own until the server has saved the ground.
            let way = self.folder(number).join("arrived");
            let ground = Keeper::path(&self.ground(number, from));
            let bytes = fs::metadata(&ground)?.len();
            if fs::hard_link(&ground, &way).is_err() {
                fs::copy(&ground, &way)?;
            }
            let backup = Backup::arrived(place, seed, work.by, now_ms);
            let at = (&*place.area, place.id());
            self.backups.put(at, &way, &backup, &limits)?;
            if self.arrived.fetch_add(bytes, Ordering::Relaxed) + bytes > limits.arrived_bytes {
                self.tidy(&limits, now_ms)?;
            }
        }
        Ok(())
    }

    /// Since when ground has arrived that the server may not have saved.
    pub fn arrivals(&self) -> Since<'_> {
        Since(self)
    }

    /// The works that have a folder.
    pub fn numbers(&self) -> io::Result<BTreeSet<WorkNo>> {
        let entries = match fs::read_dir(&self.works) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeSet::new()),
            entries => entries?,
        };
        let mut found = BTreeSet::new();
        for entry in entries {
            let number = entry?
                .file_name()
                .to_str()
                .and_then(|name| name.parse().ok());
            found.extend(number.map(WorkNo));
        }
        Ok(found)
    }

    /// Deletes the folder of a work that is over.
    pub fn remove(&self, number: WorkNo) -> io::Result<()> {
        remove(&self.folder(number))
    }

    /// Deletes backups that are too old.
    pub fn tidy(&self, limits: &Limits, now_ms: i64) -> io::Result<()> {
        let left = self.backups.tidy(limits, now_ms)?;
        self.arrived.store(left, Ordering::Relaxed);
        Ok(())
    }
}

/// A file with the time since which ground has arrived. It is gone after the server has stopped as it
/// should, and only then has it saved everything.
#[derive(Debug)]
pub struct Since<'a>(&'a Shelf);

impl Since<'_> {
    fn path(&self) -> PathBuf {
        self.0.since.clone()
    }

    /// Some arrives now.
    fn began(&self, now_ms: i64) -> io::Result<()> {
        let path = self.path();
        if path.try_exists()? {
            return Ok(());
        }
        let mut new = NewFile::beside(&path)?;
        write!(new, "{now_ms}")?;
        new.finish()?.put(&path)
    }

    /// The time in milliseconds since 1970; `None` if nothing has arrived.
    pub fn read(&self) -> io::Result<Option<i64>> {
        match fs::read_to_string(self.path()) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            // With one that cannot be read everything is looked at that is still kept.
            text => Ok(Some(text?.parse().unwrap_or(0))),
        }
    }

    /// All of it is saved.
    pub fn over(&self) -> io::Result<()> {
        match fs::remove_file(self.path()) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        done => done,
    }
}
