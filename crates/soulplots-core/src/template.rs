//! Templates: what an area is like, to set up the same one elsewhere.
//!
//! Each is a folder with a `worlds.toml`, in which the area has its section, and the schematics of its
//! roads and plots as far as there are any. All functions touch files.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use soulkit::files::{self, Problem};
use soulkit::message::Message;

use crate::schematic::{Name, road_file};
use crate::settings::{AreaSettings, Areas};

/// The file with the settings.
const SETTINGS: &str = "worlds.toml";
/// The names of the schematics an area can have.
const SCHEMATICS: [&str; 3] = ["sideroad", "intersection", "plot"];

/// The folder with all templates.
#[derive(Clone, Debug)]
pub struct Templates(PathBuf);

impl Templates {
    /// Those in a folder, which is made with the first one.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self(folder.into())
    }

    /// The names of all of them.
    pub fn all(&self) -> io::Result<Vec<String>> {
        let entries = match fs::read_dir(&self.0) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut found = Vec::new();
        for entry in entries {
            let entry = entry?;
            if entry.path().join(SETTINGS).is_file()
                && let Some(name) = entry.file_name().to_str()
            {
                found.push(name.to_owned());
            }
        }
        found.sort_unstable();
        Ok(found)
    }

    /// Writes an area down, instead of an earlier template of this name. `schematics` is the folder
    /// with those of all areas. Answers the name of the template.
    pub fn export(
        &self,
        area: &str,
        settings: &AreaSettings,
        schematics: &Path,
    ) -> Result<String, Box<Problem>> {
        let name = Name::of(area).text().to_owned();
        let failed = |error: &io::Error| Box::new(Problem::failed(&*name, error));
        let folder = self.0.join(&name);
        fs::create_dir_all(&folder).map_err(|error| failed(&error))?;
        remove(&folder.join(SETTINGS)).map_err(|error| failed(&error))?;
        // What differs from the defaults SoulPlots comes with, so that nothing depends on others.
        let mut areas = Areas::load(&folder, &AreaSettings::default(), &[]);
        let problems = areas.set_up(&folder, area, |own| own.clone_from(settings));
        if let Some(problem) = problems.into_iter().next() {
            return Err(Box::new(problem));
        }
        for own in SCHEMATICS {
            let to = folder.join(file(own));
            put(&road_file(area, own).below(schematics), &to).map_err(|error| failed(&error))?;
        }
        Ok(name)
    }

    /// The settings of a template; `None` if there is no such one.
    pub fn read(&self, name: &Name) -> Result<Option<AreaSettings>, Vec<Problem>> {
        let folder = name.below(&self.0);
        if !folder.join(SETTINGS).is_file() {
            return Ok(None);
        }
        let areas = Areas::read(&folder, &AreaSettings::default(), &[]);
        if !areas.problems().is_empty() {
            return Err(areas.problems().to_vec());
        }
        let name = areas.names().next();
        let settings = name.and_then(|name| areas.get(name)).cloned();
        settings.map(Some).ok_or_else(|| {
            let what = Message::new("setup.template.empty");
            vec![Problem::of(SETTINGS, what)]
        })
    }

    /// Gives a new area the schematics of a template. Those it had before go.
    pub fn give(&self, name: &Name, area: &str, schematics: &Path) -> io::Result<()> {
        let folder = name.below(&self.0);
        SCHEMATICS.into_iter().try_for_each(|own| {
            let to = road_file(area, own).below(schematics);
            put(&folder.join(file(own)), &to)
        })
    }
}

fn file(schematic: &str) -> String {
    format!("{schematic}.schem")
}

/// Copies a file; if it is not there, none is there afterwards.
fn put(from: &Path, to: &Path) -> io::Result<()> {
    match fs::read(from) {
        Ok(content) => {
            if let Some(folder) = to.parent() {
                fs::create_dir_all(folder)?;
            }
            files::write(to, &content)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => remove(to),
        Err(error) => Err(error),
    }
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_makes_the_same_area_again() {
        let folder = soulkit::testing::folder("templates");
        let schematics = folder.join("schematics");
        let road = road_file("world:yard", "sideroad").below(&schematics);
        fs::create_dir_all(road.parent().unwrap()).unwrap();
        fs::write(&road, "road").unwrap();
        let templates = Templates::new(folder.join("templates"));
        assert_eq!(templates.all().unwrap(), Vec::<String>::new());

        let mut settings = AreaSettings::default();
        settings.plot.size = 77;
        settings.road.width = 9;
        let name = templates
            .export("world:yard", &settings, &schematics)
            .unwrap();
        assert_eq!(name, "world_yard");
        assert_eq!(templates.all().unwrap(), ["world_yard"]);
        let name = Name::parse(&name).unwrap();
        assert_eq!(templates.read(&name).unwrap(), Some(settings.clone()));
        templates.give(&name, "other", &schematics).unwrap();
        let other = |own| road_file("other", own).below(&schematics);
        assert_eq!(fs::read(other("sideroad")).unwrap(), b"road");
        assert!(!other("plot").exists());

        // What the area has no longer is not in a newer one either.
        fs::remove_file(road).unwrap();
        settings.plot.size = 12;
        templates
            .export("world:yard", &settings, &schematics)
            .unwrap();
        assert_eq!(templates.read(&name).unwrap(), Some(settings));
        templates.give(&name, "other", &schematics).unwrap();
        assert!(!other("sideroad").exists());

        assert_eq!(templates.read(&Name::parse("none").unwrap()).unwrap(), None);
        fs::write(folder.join("templates/world_yard").join(SETTINGS), "").unwrap();
        assert!(templates.read(&name).is_err());
    }
}
