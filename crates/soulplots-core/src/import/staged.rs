//! What waits for the next start. **A server that is killed at any moment has the old state or the
//! whole new one:** the command only fills a folder of its own and marks it complete at the very end.
//! The next start puts everything into its place and deletes the folder last, so that a start that is
//! interrupted is made up for by the one after it. Each step does nothing where it was done before.
//!
//! The folder holds files of the kinds the plugin has anyway: `config.toml` with the settings that
//! change, `worlds.toml` with the new areas, `components.toml` with new presets, `plots.log` with the new plots, and
//! `schematics` and `backups`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use soulkit::config::{self, Section as _};
use soulkit::files::{self, Problem};
use soulkit::message::Message;
use soulkit::records::Record as _;
use soulkit::uuid;
use soulkit_protect::State;

use super::Plan;
use crate::backup::Backups;
use crate::flag::Reading;
use crate::profile::Profile;
use crate::set::ChangeError;
use crate::settings::{self, AreaSettings, Areas, Presets};
use crate::store::{Closed, Plan as StorePlan, Planned, Store};
use crate::view::View;

/// The folder in that of the plugin.
const FOLDER: &str = "import";
/// Is there as soon as everything else is.
const READY: &str = "ready";
/// As in the folder of the plugin.
const BACKUPS: &str = "backups";
/// A line for each player.
const PLAYERS: &str = "players.log";
/// The areas whose old chunks nobody has compared with the new ground yet, a line for each.
const UNCHECKED: &str = "unchecked-areas.txt";

/// The folder with what waits.
#[derive(Clone, Debug)]
pub struct Staged {
    own: PathBuf,
    folder: PathBuf,
}

impl Staged {
    /// That of the plugin whose folder this is.
    pub fn of(own: &Path) -> Self {
        Self {
            own: own.to_owned(),
            folder: own.join(FOLDER),
        }
    }

    /// Whether something waits for this start. Touches files.
    pub fn is_ready(&self) -> bool {
        self.folder.join(READY).is_file()
    }

    /// Writes a plan down instead of an earlier one. It counts from the next start on. Touches
    /// files, and takes its time.
    pub fn write(&self, plan: &Plan, now_ms: i64) -> Result<(), Box<Problem>> {
        let failed = |file: &str, error: &io::Error| {
            Box::new(Problem::failed(format!("{FOLDER}/{file}"), error))
        };
        self.discard().map_err(|error| failed("", &error))?;
        fs::create_dir_all(&self.folder).map_err(|error| failed("", &error))?;

        let mut text = String::new();
        for (key, value) in &plan.settings {
            let _ = writeln!(text, "{key} = {value}");
        }
        let file = self.folder.join(settings::FILE);
        files::write(&file, text.as_bytes()).map_err(|error| failed(settings::FILE, &error))?;

        // What differs from the defaults SoulPlots comes with, so that nothing depends on others.
        let mut areas = Areas::load(&self.folder, &AreaSettings::default(), &[]);
        for area in &plan.areas {
            if let Some(wanted) = &area.settings {
                let set = |own: &mut AreaSettings| own.clone_from(wanted);
                let problems = areas.set_up(&self.folder, &area.name, set);
                if let Some(problem) = problems.into_iter().next() {
                    return Err(Box::new(problem));
                }
            }
        }

        plan.presets.write(&self.folder)?;

        let state = Arc::new(State::new(View::default()));
        let store = Store::new(state, self.folder.clone(), |_| {});
        let nothing = StorePlan {
            areas: &[],
            is_whole: true,
        };
        store.load(&(), nothing, &Reading::default());
        let put = store.change(&(), |view| {
            *view = plan.view.clone();
            Ok::<_, Closed>(())
        });
        put.map_err(|_| failed("plots.log", &ErrorKind::InvalidData.into()))?;
        store
            .finish(now_ms)
            .map_err(|error| failed("plots.log", &error))?;

        let mut text = String::new();
        for (player, profile) in &plan.players {
            // Numbers and texts can always be written.
            let json = profile.write().unwrap_or_default();
            let _ = writeln!(text, "{} {json}", uuid::write(*player));
        }
        let file = self.folder.join(PLAYERS);
        files::write(&file, text.as_bytes()).map_err(|error| failed(PLAYERS, &error))?;

        for (from, name) in &plan.schematics {
            let to = name.below(&self.schematics());
            copy(from, &to).map_err(|error| failed(name.text(), &error))?;
        }
        let backups = Backups::new(self.folder.join(BACKUPS));
        for new in &plan.backups {
            let to = backups.path(&new.area, new.id, &new.backup.file);
            copy(&new.from, &to).map_err(|error| failed(BACKUPS, &error))?;
        }
        files::write(&self.folder.join(READY), b"").map_err(|error| failed(READY, &error))
    }

    fn schematics(&self) -> PathBuf {
        self.folder.join("schematics")
    }

    /// Forgets what waits. Touches files.
    pub fn discard(&self) -> io::Result<()> {
        // First this, so that never a part of it counts.
        for removed in [
            fs::remove_file(self.folder.join(READY)),
            fs::remove_dir_all(&self.folder),
        ] {
            match removed {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }

    /// Puts settings, areas and schematics into their places, before anybody reads them. Answers what
    /// is worth knowing or went wrong. Touches files.
    pub fn begin(&self) -> Vec<Problem> {
        if !self.is_ready() {
            return Vec::new();
        }
        let mut problems = Vec::new();
        let (before, _) = settings::load(&self.own);
        let text = fs::read_to_string(self.folder.join(settings::FILE)).unwrap_or_default();
        // It was written from settings that could be read.
        let (after, _) = settings::Settings::read_over(&before, settings::FILE, &text);
        match config::change(&self.own.join(settings::FILE), &before, &after) {
            Ok(left) => problems.extend(left.into_iter().map(|key| Problem {
                key,
                ..Problem::of(settings::FILE, Message::new("import.setting.by-hand"))
            })),
            Err(error) => problems.push(Problem::failed(settings::FILE, &error)),
        }

        let new = Areas::read(&self.folder, &AreaSettings::default(), &[]);
        let mut areas = Areas::load(&self.own, &after.area_defaults, &[]);
        let names: Vec<_> = new
            .names()
            .filter(|name| areas.get(name).is_none())
            .map(str::to_owned)
            .collect();
        // Noted first: an area nobody has compared must not count as compared.
        let mut unchecked = unchecked(&self.own);
        // Nobody makes ground where it is the world's own.
        let is_made = |name: &&String| new.get(name).is_some_and(|area| !area.is_wild());
        unchecked.extend(names.iter().filter(is_made).cloned());
        if let Err(error) = set_unchecked(&self.own, &unchecked) {
            problems.push(Problem::failed(UNCHECKED, &error));
        }
        for name in names {
            if let Some(settings) = new.get(&name) {
                let set = |own: &mut AreaSettings| own.clone_from(settings);
                problems.extend(areas.set_up(&self.own, &name, set));
            }
        }

        let presets = Presets::written(&self.folder);
        if presets.iter().next().is_some() {
            problems.extend(Presets::add(&self.own, &presets));
        }

        // With those made here meanwhile. What is too much goes when they are tidied up.
        if let Err(error) = move_all(&self.folder.join(BACKUPS), &self.own.join(BACKUPS)) {
            problems.push(Problem::failed(BACKUPS, &error));
        }

        let folder = self.own.join(&after.paths.schematics);
        let mut found = Vec::new();
        let _ = super::folder::files(&self.schematics(), "", 0, &mut found);
        for (from, name) in found {
            let to = name.below(&folder);
            if to.exists() {
                continue;
            }
            let moved = to.parent().map_or(Ok(()), fs::create_dir_all);
            if let Err(error) = moved.and_then(|()| fs::rename(&from, &to)) {
                problems.push(Problem::failed(name.text(), &error));
            }
        }
        problems
    }

    /// The plots that wait, in these areas. Touches files.
    pub fn plots(
        &self,
        areas: &[Planned],
        reading: &Reading<'_>,
    ) -> Result<Arc<View>, Vec<Problem>> {
        let state = Arc::new(State::new(View::default()));
        let store = Store::new(state, self.folder.clone(), |_| {});
        let plan = StorePlan {
            areas,
            is_whole: true,
        };
        let problems = store.load(&(), plan, reading);
        if store.is_read() {
            Ok(store.get())
        } else {
            Err(problems)
        }
    }

    /// The ground of this area is the right one, or an admin has looked at it. Touches files.
    pub fn check_off(&self, area: &str) -> io::Result<()> {
        // Several areas are compared at the same time, and all are in one file.
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let mut unchecked = unchecked(&self.own);
        unchecked.retain(|own| !own.eq_ignore_ascii_case(area));
        set_unchecked(&self.own, &unchecked)
    }

    /// What waits to be kept of players. Touches files.
    pub fn players(&self) -> io::Result<BTreeMap<u128, Profile>> {
        let text = fs::read_to_string(self.folder.join(PLAYERS))?;
        let read = |line: &str| {
            let (player, json) = line.split_once(' ')?;
            Some((uuid::read(player)?, Profile::read(json).ok()?))
        };
        Ok(text.lines().filter_map(read).collect())
    }
}

/// Puts the plots of one view into the areas of another, where nobody has them. Answers how many.
pub fn merge(view: &mut View, new: &View) -> usize {
    let mut count = 0;
    for (_, area) in new.areas() {
        let Some((number, _)) = view.find(&area.name) else {
            continue;
        };
        let Some(own) = view.area_mut(number).filter(|own| own.is_open) else {
            continue;
        };
        for (_, plot) in area.plots.iter() {
            let mut result = own.plots.insert(plot.clone());
            if let Err(ChangeError::NameTaken(_)) = result {
                let mut plot = plot.clone();
                // Taking a name away always works.
                let _ = plot.set_alias(None);
                result = own.plots.insert(plot);
            }
            count += usize::from(result.is_ok());
        }
        let is_new = |name: &str| own.clusters.iter().all(|own| *own.name != *name);
        let clusters = area.clusters.iter().filter(|new| is_new(&new.name));
        let clusters: Vec<_> = clusters.cloned().collect();
        if !clusters.is_empty() {
            own.clusters = own.clusters.iter().cloned().chain(clusters).collect();
        }
    }
    count
}

/// The areas whose old chunks nobody has compared yet. Touches files.
pub fn unchecked(folder: &Path) -> BTreeSet<String> {
    let text = fs::read_to_string(folder.join(UNCHECKED)).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

/// Writes them down. Touches files.
fn set_unchecked(folder: &Path, areas: &BTreeSet<String>) -> io::Result<()> {
    let file = folder.join(UNCHECKED);
    if areas.is_empty() {
        return match fs::remove_file(file) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let mut text = String::new();
    for area in areas {
        let _ = writeln!(text, "{area}");
    }
    files::write(&file, text.as_bytes())
}

/// Moves all files below a folder to the same places below another one. Can be cut off and done again.
fn move_all(from: &Path, to: &Path) -> io::Result<()> {
    let entries = match fs::read_dir(from) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    fs::create_dir_all(to)?;
    for entry in entries {
        let entry = entry?;
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type()?.is_dir() {
            move_all(&from, &to)?;
        } else {
            fs::rename(from, to)?;
        }
    }
    Ok(())
}

/// Copies a file so that it is on the disk afterwards.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::copy(from, to)?;
    File::open(to)?.sync_all()
}
