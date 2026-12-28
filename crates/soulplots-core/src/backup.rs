//! Backups of plots: which there are, how many stay, and what becomes of them when a plot goes.
//!
//! Each is a file with [ground](crate::work::Kept) in the folder of its plot. What is known about it
//! stands in its name, so that a list needs no file to be read. All functions touch files.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::grid::PlotId;
use crate::work::{Order, Place};

const ENDING: &str = "ground";
/// Those that were taken over are whole schematics.
const SCHEMATIC: &str = "schem";
const HOUR_MS: i64 = 3_600_000;

/// The folder with all backups, in that of the plugin.
pub const FOLDER: &str = "backups";

/// The folder with all backups.
#[derive(Clone, Debug)]
pub struct Backups(PathBuf);

/// A backup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    /// The name of its file.
    pub file: String,
    /// What it takes on disk.
    pub bytes: u64,
    /// When it was made, in milliseconds since 1970.
    pub made_ms: i64,
    /// What it was made for.
    pub why: Why,
    /// Whoever made it or did what it was made for; `None` for the console.
    pub by: Option<u128>,
    /// The [shape](Place::shape) of the plot.
    pub shape: u64,
    /// When its plot was given up; `None` if it was not. Then it stays only for a while, for admins.
    pub gone_ms: Option<i64>,
    /// What the ids of its beings on the plot are made of if they [came with it](Why::Arrived).
    pub seed: Option<u64>,
}

/// What a backup was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Somebody wanted it.
    Asked,
    /// The plot was cleared.
    Clear,
    /// The plot was given up.
    Delete,
    /// The roads between joined plots came back.
    Unlink,
    /// A part of the plot got other blocks.
    Set,
    /// The original has made it, and it was taken over.
    Imported,
    /// The plot got its ground from elsewhere, and this is how it came: a crash of the server can
    /// take a part of it even after the server has called it saved.
    Arrived,
}

/// How many backups stay, and how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// So many for each plot.
    pub most: usize,
    /// Older ones go; `None` for never.
    pub age_ms: Option<i64>,
    /// So long those of a plot stay that was given up.
    pub gone_ms: i64,
    /// So long ground that has [arrived](Why::Arrived) stays, the newest of each plot. It does not
    /// count for `most`.
    pub arrived_ms: i64,
    /// So many bytes that may take, that of all plots together.
    pub arrived_bytes: u64,
}

impl Why {
    const ALL: [(Self, &'static str); 7] = [
        (Self::Asked, "asked"),
        (Self::Clear, "clear"),
        (Self::Delete, "delete"),
        (Self::Unlink, "unlink"),
        (Self::Set, "set"),
        (Self::Imported, "imported"),
        (Self::Arrived, "arrived"),
    ];

    /// Why a work makes one.
    pub const fn of(order: &Order) -> Self {
        match order {
            Order::Clear => Self::Clear,
            Order::Delete => Self::Delete,
            Order::Unlink | Order::Release => Self::Unlink,
            Order::Set { .. } => Self::Set,
            _ => Self::Asked,
        }
    }

    /// Its name in files and texts.
    pub fn name(self) -> &'static str {
        let mut all = Self::ALL.iter();
        all.find(|(why, _)| *why == self)
            .map_or("asked", |(_, name)| name)
    }
}

impl Backup {
    /// One of a plot, made now.
    pub fn new(place: &Place, why: Why, by: Option<u128>, now_ms: i64) -> Self {
        Self::of(place.shape(), why, by, now_ms)
    }

    /// One of a plot of this shape.
    pub fn of(shape: u64, why: Why, by: Option<u128>, made_ms: i64) -> Self {
        let mut backup = Self {
            file: String::new(),
            bytes: 0,
            made_ms,
            why,
            by,
            shape,
            gone_ms: None,
            seed: None,
        };
        backup.file = backup.name();
        backup
    }

    /// The ground a work with this seed has brought to a plot.
    pub fn arrived(place: &Place, seed: u64, by: Option<u128>, now_ms: i64) -> Self {
        let mut backup = Self {
            seed: Some(seed),
            ..Self::new(place, Why::Arrived, by, now_ms)
        };
        backup.file = backup.name();
        backup
    }

    /// Such as `1766500000000-clear-<player>-<shape>[-<when it was given up>].ground`, and
    /// `arrived_<seed>` instead of `clear`.
    fn name(&self) -> String {
        let by = self
            .by
            .map_or_else(|| "0".to_owned(), |by| format!("{by:032x}"));
        let gone = self.gone_ms.map(|gone| format!("-{gone}"));
        let seed = self.seed.map(|seed| format!("_{seed:016x}"));
        let ending = match self.why {
            Why::Imported => SCHEMATIC,
            _ => ENDING,
        };
        format!(
            "{}-{}{}-{by}-{:016x}{}.{ending}",
            self.made_ms,
            self.why.name(),
            seed.unwrap_or_default(),
            self.shape,
            gone.unwrap_or_default()
        )
    }

    fn read(file: &str, bytes: u64) -> Option<Self> {
        let (name, ending) = file.rsplit_once('.')?;
        let mut parts = name.split('-');
        let made_ms = parts.next()?.parse().ok()?;
        let why = parts.next()?;
        let (why, seed) = why
            .split_once('_')
            .map_or((why, None), |(why, seed)| (why, Some(seed)));
        let (why, _) = *Why::ALL.iter().find(|(_, name)| *name == why)?;
        if ![ENDING, SCHEMATIC].contains(&ending) || (why == Why::Imported) != is_schematic(file) {
            return None;
        }
        let by = u128::from_str_radix(parts.next()?, 16).ok()?;
        Some(Self {
            made_ms,
            why,
            by: (by != 0).then_some(by),
            shape: u64::from_str_radix(parts.next()?, 16).ok()?,
            gone_ms: parts.next().map(str::parse).transpose().ok()?,
            seed: seed
                .map(|seed| u64::from_str_radix(seed, 16))
                .transpose()
                .ok()?,
            file: file.to_owned(),
            bytes,
        })
    }

    /// Whether it stays at this time.
    fn stays(&self, limits: &Limits, now_ms: i64) -> bool {
        let is_within = |since: i64, most: i64| now_ms.saturating_sub(since) < most;
        let is_young = limits.age_ms.is_none_or(|age| is_within(self.made_ms, age));
        let is_new = self.why != Why::Arrived || is_within(self.made_ms, limits.arrived_ms);
        is_young
            && is_new
            && self
                .gone_ms
                .is_none_or(|gone| is_within(gone, limits.gone_ms))
    }
}

impl Limits {
    /// From numbers of settings; 0 days for never. No ground that has arrived stays.
    pub fn new(most: u32, days: u32, gone_hours: u32) -> Self {
        Self {
            most: most as usize,
            age_ms: (days > 0).then(|| i64::from(days) * 24 * HOUR_MS),
            gone_ms: i64::from(gone_hours) * HOUR_MS,
            arrived_ms: 0,
            arrived_bytes: 0,
        }
    }

    /// The same with hours and megabytes for ground that has arrived.
    #[must_use]
    pub fn with_arrived(self, hours: u32, megabytes: u32) -> Self {
        Self {
            arrived_ms: i64::from(hours) * HOUR_MS,
            arrived_bytes: u64::from(megabytes) << 20,
            ..self
        }
    }
}

impl Backups {
    /// Those in a folder, which is made with the first one.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self(folder.into())
    }

    fn folder(&self, area: &str, id: PlotId) -> PathBuf {
        let name = folder_name(area);
        self.0.join(name).join(format!("{}_{}", id.x, id.z))
    }

    /// Where the file of a backup lies.
    pub fn path(&self, area: &str, id: PlotId, file: &str) -> PathBuf {
        self.folder(area, id).join(file)
    }

    /// The backups of a plot, the newest first. Those of whoever gave it up before are among them.
    pub fn list(&self, area: &str, id: PlotId) -> io::Result<Vec<Backup>> {
        list(&self.folder(area, id))
    }

    /// Takes over a file as a backup. The oldest ones make room.
    pub fn put(
        &self,
        (area, id): (&str, PlotId),
        file: &Path,
        backup: &Backup,
        limits: &Limits,
    ) -> io::Result<()> {
        let folder = self.folder(area, id);
        fs::create_dir_all(&folder)?;
        fs::rename(file, folder.join(&backup.file))?;
        tidy(&folder, limits, backup.made_ms)
    }

    /// Deletes the ground that has arrived on a plot: it is no longer what came.
    pub fn forget_arrived(&self, area: &str, id: PlotId) -> io::Result<()> {
        let folder = self.folder(area, id);
        for backup in list(&folder)? {
            if backup.why == Why::Arrived && backup.gone_ms.is_none() {
                fs::remove_file(folder.join(&backup.file))?;
            }
        }
        Ok(())
    }

    /// The ground that has arrived on the plots of an area and is still kept, the oldest first.
    pub fn arrived(&self, area: &str) -> io::Result<Vec<(PlotId, Backup)>> {
        let mut found = Vec::new();
        for plot in folders(&self.0.join(folder_name(area)))? {
            let name = plot.file_name().and_then(|name| name.to_str());
            let id = name.and_then(|name| {
                let (x, z) = name.split_once('_')?;
                Some(PlotId::new(x.parse().ok()?, z.parse().ok()?))
            });
            let Some(id) = id else {
                continue;
            };
            let mut all = list(&plot)?;
            all.retain(|backup| backup.why == Why::Arrived && backup.gone_ms.is_none());
            found.extend(all.into_iter().map(|backup| (id, backup)));
        }
        found.sort_by_key(|(_, backup)| backup.made_ms);
        Ok(found)
    }

    /// The plot is given up: from now on its backups are only for admins, and only for a while.
    pub fn put_away(
        &self,
        (area, id): (&str, PlotId),
        limits: &Limits,
        now_ms: i64,
    ) -> io::Result<()> {
        let folder = self.folder(area, id);
        for backup in list(&folder)? {
            if backup.gone_ms.is_none() {
                let gone = Backup {
                    gone_ms: Some(now_ms),
                    ..backup.clone()
                };
                fs::rename(folder.join(&backup.file), folder.join(gone.name()))?;
            }
        }
        tidy(&folder, limits, now_ms)
    }

    /// Brings the backups of a plot into a folder. Those of earlier owners stay.
    pub fn take(&self, area: &str, id: PlotId, into: &Path) -> io::Result<()> {
        let from = self.folder(area, id);
        for backup in list(&from)? {
            if backup.gone_ms.is_none() {
                fs::create_dir_all(into)?;
                fs::rename(from.join(&backup.file), into.join(&backup.file))?;
            }
        }
        Ok(())
    }

    /// Gives the backups in a folder to a plot.
    pub fn give(&self, area: &str, id: PlotId, from: &Path) -> io::Result<()> {
        let into = self.folder(area, id);
        for backup in list(from)? {
            fs::create_dir_all(&into)?;
            fs::rename(from.join(&backup.file), into.join(&backup.file))?;
        }
        Ok(())
    }

    /// Deletes what is too old, of all plots, and what is too much of the ground that has arrived. Answers
    /// how many bytes of that are left.
    pub fn tidy(&self, limits: &Limits, now_ms: i64) -> io::Result<u64> {
        let mut arrived = Vec::new();
        for area in folders(&self.0)? {
            for plot in folders(&area)? {
                tidy(&plot, limits, now_ms)?;
                let all = list(&plot)?.into_iter();
                let all = all.filter(|backup| backup.why == Why::Arrived);
                arrived.extend(all.map(|one| (one.made_ms, one.bytes, plot.join(one.file))));
            }
        }
        arrived.sort_unstable();
        let mut left: u64 = arrived.iter().map(|one| one.1).sum();
        if left > limits.arrived_bytes {
            for (_, bytes, file) in arrived {
                // With some room, or the next one would begin all of this again.
                if left <= limits.arrived_bytes / 4 * 3 {
                    break;
                }
                fs::remove_file(file)?;
                left -= bytes;
            }
        }
        for area in folders(&self.0)? {
            for plot in folders(&area)? {
                // Fails if there is still something in it, as it should.
                let _ = fs::remove_dir(plot);
            }
            let _ = fs::remove_dir(area);
        }
        Ok(left)
    }
}

/// Whether the file of a backup is a schematic, by its name.
pub(crate) fn is_schematic(file: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(_, ending)| ending == SCHEMATIC)
}

/// The name of an area as one for a file. Not every system takes every name.
pub(crate) fn folder_name(area: &str) -> String {
    let mut name = String::new();
    for letter in area.chars() {
        if letter.is_ascii_alphanumeric() || ("_-. ".contains(letter) && !name.is_empty()) {
            name.push(letter);
        } else {
            // Nothing can go wrong while writing to a text.
            let _ = write!(name, "%{:x}", u32::from(letter));
        }
    }
    name
}

/// The backups in a folder, the newest first.
fn list(folder: &Path) -> io::Result<Vec<Backup>> {
    let mut found = Vec::new();
    for entry in entries(folder)? {
        // Other files are none of ours.
        if let Some(name) = entry.file_name().to_str()
            && let Some(backup) = Backup::read(name, entry.metadata()?.len())
        {
            found.push(backup);
        }
    }
    found.sort_by(|one, two| (two.made_ms, &two.file).cmp(&(one.made_ms, &one.file)));
    Ok(found)
}

fn tidy(folder: &Path, limits: &Limits, now_ms: i64) -> io::Result<()> {
    let mut count = 0;
    let mut has_arrived = false;
    for backup in list(folder)? {
        let is_over = if backup.gone_ms.is_some() {
            false
        } else if backup.why == Why::Arrived {
            std::mem::replace(&mut has_arrived, true)
        } else {
            count += 1;
            count > limits.most
        };
        if is_over || !backup.stays(limits, now_ms) {
            fs::remove_file(folder.join(&backup.file))?;
        }
    }
    Ok(())
}

fn entries(folder: &Path) -> io::Result<Vec<fs::DirEntry>> {
    match fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        entries => entries?.collect(),
    }
}

fn folders(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in entries(folder)? {
        if entry.file_type()?.is_dir() {
            found.push(entry.path());
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Joins;
    use crate::work::Chunks;

    #[test]
    fn backups_stay_as_long_as_the_settings_say() {
        let folder = std::env::temp_dir().join(format!("soulplots-backups-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let backups = Backups::new(folder.join("backups"));
        let id = PlotId::new(1, -2);
        let place = Place {
            area: "a:b/c".into(),
            lots: vec![(id, Joins::default())],
            signs: Vec::new(),
            left: Chunks::new(),
        };
        let limits = Limits::new(2, 1, 24);
        let put = |id, now_ms| {
            let file = folder.join("new");
            fs::write(&file, "ground").unwrap();
            let backup = Backup::new(&place, Why::Clear, Some(7), now_ms);
            backups
                .put((&place.area, id), &file, &backup, &limits)
                .unwrap();
        };
        let made = |id| -> Vec<_> {
            let list = backups.list(&place.area, id).unwrap();
            list.iter().map(|one| (one.made_ms, one.gone_ms)).collect()
        };
        (1..=3).for_each(|now| put(id, now));
        assert_eq!(made(id), [(3, None), (2, None)]);
        let first = &backups.list(&place.area, id).unwrap()[0];
        let expected = Backup {
            bytes: 6,
            ..Backup::new(&place, Why::Clear, Some(7), 3)
        };
        assert_eq!(*first, expected);

        // Of a plot that is given up they stay for a while, and do not count for the next owner.
        backups.put_away((&place.area, id), &limits, 10).unwrap();
        put(id, 11);
        assert_eq!(made(id), [(11, None), (3, Some(10)), (2, Some(10))]);

        // They go elsewhere together with the plot, those of earlier owners do not.
        let (other, way) = (PlotId::new(5, 5), folder.join("way"));
        backups.take(&place.area, id, &way).unwrap();
        backups.give(&place.area, other, &way).unwrap();
        assert_eq!(made(other), [(11, None)]);
        assert_eq!(made(id).len(), 2);

        let day = 24 * HOUR_MS;
        backups.tidy(&limits, day + 10).unwrap();
        assert_eq!((made(id).len(), made(other).len()), (0, 1));
        backups.tidy(&limits, day + 12).unwrap();
        assert!(
            fs::read_dir(folder.join("backups"))
                .unwrap()
                .next()
                .is_none()
        );

        // Of the ground that came only the newest of a plot stays, beside the others and not for long.
        let hour = Limits::new(1, 0, 24).with_arrived(1, 1);
        let arrive = |id, now_ms, bytes| {
            let file = folder.join("new");
            fs::write(&file, vec![0; bytes]).unwrap();
            let backup = Backup::arrived(&place, u64::MAX, None, now_ms);
            backups
                .put((&place.area, id), &file, &backup, &hour)
                .unwrap();
        };
        put(id, 20);
        arrive(id, 21, 400 << 10);
        arrive(id, 22, 400 << 10);
        assert_eq!(made(id), [(22, None), (20, None)]);
        arrive(other, 23, 400 << 10);
        assert_eq!(backups.tidy(&hour, 24).unwrap(), 800 << 10);
        let arrived = backups.arrived(&place.area).unwrap();
        let arrived: Vec<_> = arrived
            .iter()
            .map(|(id, one)| (*id, one.made_ms, one.seed))
            .collect();
        assert_eq!(
            arrived,
            [(id, 22, Some(u64::MAX)), (other, 23, Some(u64::MAX))]
        );
        // The oldest makes room.
        arrive(PlotId::new(7, 7), 24, 400 << 10);
        assert_eq!(backups.tidy(&hour, 25).unwrap(), 400 << 10);
        assert_eq!((made(id), made(other)), (vec![(20, None)], vec![]));
        assert_eq!(backups.tidy(&hour, HOUR_MS + 24).unwrap(), 0);
        arrive(id, 26, 1);
        backups.forget_arrived(&place.area, id).unwrap();
        assert_eq!(made(id), [(20, None)]);
        backups.put_away((&place.area, id), &hour, 27).unwrap();
        backups.tidy(&hour, day + 27).unwrap();

        // Unless the settings give them no time.
        put(id, 20);
        let at_once = Limits::new(2, 0, 0);
        backups.put_away((&place.area, id), &at_once, 21).unwrap();
        assert_eq!(made(id), []);
        fs::remove_dir_all(&folder).unwrap();
    }
}
