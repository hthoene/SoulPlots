//! What an import would change, found out without changing anything.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::foreign::{Value, values};
use soulkit::message::Message;

use super::folder::OldBackup;
use super::{Losses, Old, options, plots, presets};
use crate::backup::{Backup, Why};
use crate::blank::Blank;
use crate::flag::Reading;
use crate::grid::{Grid, PlotId};
use crate::profile::Profile;
use crate::schematic::Name;
use crate::set::Plots;
use crate::settings::{AreaSettings, Areas, Presets, Settings, overlap};
use crate::view::{Area, View};
use crate::work::{Tables, shape_at};

/// What there is already.
#[derive(Clone, Copy, Debug)]
pub struct Now<'a> {
    /// The settings in force.
    pub settings: &'a Settings,
    /// The areas of `worlds.toml`.
    pub areas: &'a Areas,
    /// The entries of `/plot components`.
    pub presets: &'a Presets,
    /// The plots.
    pub view: &'a View,
    /// The blocks and biomes of the server.
    pub tables: &'a Tables,
    /// The time, in milliseconds since 1970.
    pub now_ms: i64,
}

/// An area that comes over, or into which plots come.
#[derive(Clone, Debug)]
pub struct NewArea {
    /// Its name.
    pub name: String,
    /// The name of its world.
    pub world: Arc<str>,
    /// Its settings; `None` if there is one with this name already, which stays as it is.
    pub settings: Option<AreaSettings>,
    /// The plots that come over; joined ones count as one.
    pub plots: usize,
    /// Those that are here before.
    pub before: usize,
}

/// A backup that comes over.
#[derive(Clone, Debug)]
pub struct NewBackup {
    /// The file with it.
    pub from: PathBuf,
    /// The name of its area.
    pub area: String,
    /// Its plot.
    pub id: PlotId,
    /// What is known about it.
    pub backup: Backup,
}

/// See the module.
#[derive(Clone, Debug)]
pub struct Plan {
    /// Settings that change, as they stand in the file.
    pub settings: BTreeMap<String, String>,
    /// The areas.
    pub areas: Vec<NewArea>,
    /// Entries for `/plot components`.
    pub presets: Presets,
    /// How many clusters come over.
    pub clusters: usize,
    /// What is kept of players.
    pub players: BTreeMap<u128, Profile>,
    /// Schematics: where they lie, and what they are called here.
    pub schematics: Vec<(PathBuf, Name)>,
    /// Backups of plots that come over.
    pub backups: Vec<NewBackup>,
    /// What cannot be taken over of the settings.
    pub problems: Vec<Problem>,
    /// The same of the plots.
    pub lost: Losses,
    /// The new plots alone, in the areas they come to.
    pub view: View,
}

impl Plan {
    /// Compares the old folder with what is there. An error is one of a file: nothing can be taken
    /// over then. Touches files, and takes its time.
    pub fn new(old: &Old, now: Now<'_>) -> Result<Self, Vec<Problem>> {
        let mut problems = old.notes.clone();
        let reading = Reading {
            states: Some(&now.tables.states),
            now_ms: now.now_ms,
            ..Reading::default()
        };
        let wanted = options::settings(&old.settings, now.settings, &mut problems);
        let before = values(now.settings);
        let mut changed = values(&wanted);
        changed.retain(|key, value| before.get(key) != Some(value));

        // Not what somebody has chosen here: the old area had the usual values where it said nothing.
        let base = AreaSettings::default();
        let all = options::areas(&old.worlds, &base, &reading, &mut problems);
        let mut view = View::default();
        let mut areas = Vec::new();
        for area in all {
            let is_nowhere = area.settings.is_partial() && area.settings.extent().is_none();
            let Some(grid) = area.settings.grid().ok().filter(|_| !is_nowhere) else {
                let what = Message::new("import.area.grid");
                problems.push(Areas::problem(&area.name, None, what));
                continue;
            };
            let known = now.view.find(&area.name).map(|(_, known)| known);
            let is_there = known.is_some() || now.areas.get(&area.name).is_some();
            if is_there && known.is_none_or(|known| !is_same_ground(known.plots.grid(), &grid)) {
                let what = Message::new("import.area.other");
                problems.push(Areas::problem(&area.name, None, what));
                continue;
            }
            // Two in the same place would both be closed.
            let mut others = areas.iter().filter_map(|other: &NewArea| {
                let settings = other.settings.as_ref()?;
                let one = (&*area.name, &area.settings);
                let is_other = !one.0.eq_ignore_ascii_case(&other.name);
                (is_other && overlap(one, (&other.name, settings))).then_some(&other.name)
            });
            let refusal = match others.next() {
                _ if is_there => None,
                Some(other) => Some(Message::new("setup.overlaps").arg(other.clone())),
                None => now.areas.refusal(&area.name, &area.settings),
            };
            if let Some(what) = refusal {
                problems.push(Areas::problem(&area.name, None, what));
                continue;
            }
            if !is_there && let Err(error) = Blank::new(&area.name, &area.settings, now.tables) {
                // It stays closed until somebody mends it, with its plots.
                problems.push(error.problem(&area.name));
            }
            let (name, world): (Arc<str>, Arc<str>) = if let Some(known) = known {
                (Arc::clone(&known.name), Arc::clone(&known.world))
            } else {
                let world = area.settings.world_of(&area.name);
                (area.name.as_str().into(), world.into())
            };
            let mut new = Area::new(Arc::clone(&name), Arc::clone(&world), Plots::new(grid));
            if let Some(known) = known {
                new.plots = known.plots.clone();
                new.clusters = Arc::clone(&known.clusters);
            }
            // Two worlds whose names differ only in capitals.
            if view.insert(new).is_err() {
                let what = Message::new("import.area.twice");
                problems.push(Areas::problem(&area.name, None, what));
                continue;
            }
            areas.push(NewArea {
                name: name.to_string(),
                world,
                settings: (!is_there).then_some(area.settings),
                plots: 0,
                before: known.map_or(0, |known| known.plots.len()),
            });
        }

        let mut presets = presets::read(&old.components, now.tables, &mut problems);
        let chosen = now.presets.chosen();
        presets.retain(|(name, _)| chosen.find(name).is_none());

        let categories = old.settings.get(&["ratings", "categories"]);
        let categories = match categories {
            Some(Value::List(list)) => list.len(),
            _ => 0,
        };
        let mut found = plots::Found::default();
        if let Some((mut database, prefix)) = old.database().map_err(|problem| vec![*problem])? {
            let read = plots::read(&mut database, prefix, &mut view, categories, &reading);
            found = read.map_err(|what| vec![Problem::of(old.database_name(), what)])?;
        }
        for new in &mut areas {
            new.plots = keep_new(&mut view, &new.name, now.view);
        }
        Ok(Self {
            settings: changed,
            areas,
            presets: presets.into_iter().collect(),
            clusters: found.clusters,
            players: found.players,
            schematics: old.schematics.clone(),
            backups: backups(&old.backups, &view),
            problems,
            lost: found.lost,
            view,
        })
    }

    /// Whether plots would come to areas that have some already.
    pub fn meets_plots(&self) -> bool {
        self.areas.iter().any(|area| area.before > 0)
    }

    /// Whether there is nothing to take over.
    pub fn is_empty(&self) -> bool {
        self.settings.is_empty()
            && self
                .areas
                .iter()
                .all(|area| area.settings.is_none() && area.plots == 0)
            && self.presets.iter().next().is_none()
            && self.players.is_empty()
            && self.schematics.is_empty()
            && self.backups.is_empty()
    }
}

/// Those of plots that come over and still belong to the same player, as the original has them.
fn backups(old: &[OldBackup], view: &View) -> Vec<NewBackup> {
    let new = old.iter().filter_map(|old| {
        let (_, area) = view.find(&old.area)?;
        let plot = area.plots.get(area.plots.at(old.id)?)?;
        plot.is_owner(old.owner).then(|| NewBackup {
            from: old.path.clone(),
            area: area.name.to_string(),
            id: old.id,
            backup: Backup::of(
                shape_at(area, old.id),
                Why::Imported,
                Some(old.owner),
                old.made_ms,
            ),
        })
    });
    new.collect()
}

/// Whether plots with the same ids lie in the same place.
fn is_same_ground(one: &Grid, other: &Grid) -> bool {
    let ground = |grid: &Grid| (grid.size(), grid.road(), grid.offset());
    ground(one) == ground(other)
}

/// Takes out the plots and clusters that are there already, and counts the others.
fn keep_new(view: &mut View, name: &str, now: &View) -> usize {
    let Some((number, area)) = view.find(name) else {
        return 0;
    };
    let known = now.find(name).map(|(_, known)| known);
    let old = |number| known.is_some_and(|known| known.plots.get(number).is_some());
    let mut plots = Plots::new(*area.plots.grid());
    for (number, plot) in area.plots.iter() {
        if !old(number) {
            // All of them had room beside each other.
            let _ = plots.insert(plot.clone());
        }
    }
    let is_new =
        |name: &str| known.is_none_or(|known| known.clusters.iter().all(|own| *own.name != *name));
    let clusters = area.clusters.iter().filter(|own| is_new(&own.name));
    let clusters = clusters.cloned().collect();
    let count = plots.len();
    if let Some(area) = view.area_mut(number) {
        area.plots = plots;
        area.clusters = clusters;
    }
    count
}
