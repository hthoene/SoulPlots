//! The folder of the original.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use soulkit::files::Problem;
use soulkit::foreign::{Foreign, Value};
use soulkit::message::Message;
use soulkit::uuid;

use super::Database;
use crate::grid::PlotId;
use crate::schematic::{Name, ROADS};

/// The areas, below the folder.
const WORLDS: &str = "config/worlds.yml";
/// What `/plot components` offers.
const COMPONENTS: &str = "config/components.yml";
/// The backups of plots.
const BACKUPS: &str = "backups";
/// Where the original keeps its plots.
const STORAGE: &str = "config/storage.yml";
/// How deep folders of schematics go.
const MOST_DEPTH: usize = 8;

/// What the folder has. It is only read, never changed.
#[derive(Debug)]
pub struct Old {
    pub(super) settings: Foreign,
    pub(super) worlds: Foreign,
    pub(super) components: Foreign,
    /// The file with the plots, how it is called in messages, and what stands in front of the names
    /// of its tables.
    database: Option<(PathBuf, String, String)>,
    pub(super) schematics: Vec<(PathBuf, Name)>,
    pub(super) backups: Vec<OldBackup>,
    /// What an admin should know before anything else.
    pub(super) notes: Vec<Problem>,
}

/// A backup of a plot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OldBackup {
    pub path: PathBuf,
    /// As the area is called here.
    pub area: String,
    pub id: PlotId,
    /// Whose plot it was.
    pub owner: u128,
    pub made_ms: i64,
}

/// The first of these places where such a folder is. Touches files.
pub fn find(places: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    let is_there =
        |path: &PathBuf| path.join(WORLDS).is_file() || path.join("storage.db").is_file();
    places.into_iter().find(is_there)
}

impl Old {
    /// Reads the settings of a folder, and looks for its plots and schematics. Touches files.
    pub fn open(folder: &Path) -> Result<Self, Vec<Problem>> {
        let shown = folder.file_name().unwrap_or_default().to_string_lossy();
        let mut problems = Vec::new();
        let mut read = |name: &str| {
            let read = yaml(&folder.join(name), &format!("{shown}/{name}"));
            read.unwrap_or_else(|problem| {
                problems.push(*problem);
                Foreign::default()
            })
        };
        let settings = read("config/settings.yml");
        let worlds = read(WORLDS);
        let components = read(COMPONENTS);
        let storage = read(STORAGE);
        let mut notes = Vec::new();
        let database = database(folder, &shown, &storage, &mut notes);
        let database = database.unwrap_or_else(|problem| {
            problems.push(*problem);
            None
        });
        let own = settings.get(&["paths", "schematics"]);
        let own = own.and_then(Value::text).unwrap_or("schematics");
        // Those of a folder elsewhere stay there: the setting goes on naming it.
        let mut schematics = Vec::new();
        if Path::new(own).is_relative()
            && let Err(error) = files(&folder.join(own), "", 0, &mut schematics)
        {
            problems.push(Problem::failed(format!("{shown}/{own}"), &error));
        }
        let mut backups = Vec::new();
        if let Err(error) = self::backups(&folder.join(BACKUPS), &mut backups) {
            problems.push(Problem::failed(format!("{shown}/{BACKUPS}"), &error));
        }
        if problems.is_empty() {
            Ok(Self {
                settings,
                worlds,
                components,
                database,
                schematics,
                backups,
                notes,
            })
        } else {
            Err(problems)
        }
    }

    /// Only the areas of a file, as guides have them. Touches files.
    pub fn areas(file: &Path) -> Result<Self, Vec<Problem>> {
        let shown = file.file_name().unwrap_or_default().to_string_lossy();
        let worlds = yaml(file, &shown).map_err(|problem| vec![*problem])?;
        Ok(Self {
            settings: Foreign::default(),
            worlds,
            components: Foreign::default(),
            database: None,
            schematics: Vec::new(),
            backups: Vec::new(),
            notes: Vec::new(),
        })
    }

    /// The database with the plots, its name, and what stands in front of the names of its tables;
    /// `None` if there is none. Touches files.
    pub(super) fn database(&self) -> Result<Option<(Database<File>, &str)>, Box<Problem>> {
        let Some((path, shown, prefix)) = &self.database else {
            return Ok(None);
        };
        let failed = |error: io::Error| Box::new(Problem::failed(&**shown, &error));
        // Half of a change may lie in files beside it, which only the original can put in.
        for ending in ["-journal", "-wal"] {
            let mut beside = path.clone().into_os_string();
            beside.push(ending);
            match fs::metadata(beside) {
                Ok(file) if file.len() > 0 => {
                    let what = Message::new("import.database.journal").arg(ending);
                    return Err(Box::new(Problem::of(&**shown, what)));
                }
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(failed(error)),
                _ => {}
            }
        }
        let file = File::open(path).map_err(failed)?;
        let database = Database::open(file);
        let database = database.map_err(|what| Box::new(Problem::of(&**shown, what)))?;
        Ok(Some((database, prefix)))
    }

    /// The name of the file with the plots in messages.
    pub(super) fn database_name(&self) -> &str {
        self.database.as_ref().map_or("", |(_, shown, _)| shown)
    }
}

fn yaml(path: &Path, shown: &str) -> Result<Foreign, Box<Problem>> {
    match fs::read_to_string(path) {
        Ok(text) => Foreign::read(shown, &text),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Foreign::default()),
        Err(error) => Err(Box::new(Problem::failed(shown, &error))),
    }
}

/// Where the plots are, by the file that says it.
fn database(
    folder: &Path,
    shown: &str,
    storage: &Foreign,
    notes: &mut Vec<Problem>,
) -> Result<Option<(PathBuf, String, String)>, Box<Problem>> {
    let text = |path: &[&str], usual: &str| {
        let text = storage.get(path).and_then(Value::text);
        text.unwrap_or(usual).to_owned()
    };
    let name = format!("{}.db", text(&["sqlite", "db"], "storage"));
    let path = folder.join(&name);
    let is_mysql = storage.get(&["mysql", "use"]).and_then(Value::is_on) == Some(true);
    if !path.is_file() {
        if is_mysql {
            let what = Message::new("import.database.mysql");
            return Err(Box::new(Problem::of(format!("{shown}/{STORAGE}"), what)));
        }
        return Ok(None);
    }
    if is_mysql {
        let what = Message::new("import.database.was-mysql").arg(name.clone());
        notes.push(Problem::of(format!("{shown}/{STORAGE}"), what));
    }
    Ok(Some((
        path,
        format!("{shown}/{name}"),
        text(&["prefix"], ""),
    )))
}

/// The name of an area as that of a folder. Areas inside of a world are written in another way.
fn area_name(folder: &str) -> String {
    folder.replacen(';', ":", 1)
}

/// The backups: `<area>/<x>-<z>/<owner>/<area>-<x>;<z>-<milliseconds>.schem`. What is called otherwise is
/// none.
fn backups(folder: &Path, found: &mut Vec<OldBackup>) -> io::Result<()> {
    for (area, path) in named(folder)? {
        for (id, path) in named(&path)? {
            // Each number may have a minus in front.
            let cut = id.char_indices().skip(1).find(|(_, letter)| *letter == '-');
            let id =
                cut.and_then(|(at, _)| Some((id[..at].parse().ok()?, id[at + 1..].parse().ok()?)));
            let Some((x, z)) = id else { continue };
            for (owner, path) in named(&path)? {
                let Some(owner) = uuid::read(&owner) else {
                    continue;
                };
                for (file, path) in named(&path)? {
                    let made = file
                        .strip_suffix(".schem")
                        .and_then(|name| name.rsplit_once('-'));
                    let Some(made_ms) = made.and_then(|(_, made)| made.parse().ok()) else {
                        continue;
                    };
                    found.push(OldBackup {
                        path,
                        area: area_name(&area),
                        id: PlotId::new(x, z),
                        owner,
                        made_ms,
                    });
                }
            }
        }
    }
    Ok(())
}

/// What is in a folder, by its names. Nothing if it is a file or not there.
fn named(folder: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let entries = match fs::read_dir(folder) {
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Ok(Vec::new());
        }
        entries => entries?,
    };
    let mut all = Vec::new();
    for entry in entries {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str() {
            all.push((name.to_owned(), entry.path()));
        }
    }
    all.sort_unstable();
    Ok(all)
}

/// All files below a folder that schematics can be, those of roads as well.
pub(super) fn files(
    folder: &Path,
    before: &str,
    depth: usize,
    found: &mut Vec<(PathBuf, Name)>,
) -> io::Result<()> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str() {
            names.push((name.to_owned(), entry.file_type()?.is_dir()));
        }
    }
    names.sort_unstable();
    for (name, is_folder) in names {
        let path = folder.join(&name);
        // Areas inside of a world are written in another way.
        let name = match before.strip_suffix('/') {
            Some(ROADS) if is_folder => Name::of(&area_name(&name)).text().to_owned(),
            _ => name,
        };
        let whole = format!("{before}{name}");
        if is_folder && depth < MOST_DEPTH {
            files(&path, &format!("{whole}/"), depth + 1, found)?;
        } else if !is_folder
            && let Ok(name) = Name::parse(&whole)
            && name.is_schematic()
        {
            found.push((path, name));
        }
    }
    Ok(())
}
