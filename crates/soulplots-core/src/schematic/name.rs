//! Names of files as they are typed. What passes here is a harmless path on every system.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use soulkit::message::Message;

/// The folder with those of roads, below the folder of schematics.
pub const ROADS: &str = "GEN_ROAD_SCHEMATIC";

/// Files with these endings are schematics, the first one also those that are written.
const ENDINGS: [&str; 3] = ["schem", "schematic", "nbt"];
/// Names that open a device on Windows, with whatever ending.
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];
/// What no system but one allows, or what means something in a path.
const REFUSED: [char; 9] = ['<', '>', ':', '"', '\\', '|', '?', '*', '/'];
/// Bytes of the name of a folder or file; more is left for our own additions.
const MOST_BYTES: usize = 200;
/// Folders and file.
const MOST_PARTS: usize = 8;
/// So many files are listed at most.
const MOST_FILES: usize = 10_000;

/// A file below a folder, perhaps in others.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name(String);

impl Name {
    /// Reads a typed name, or says what is wrong with it.
    pub fn parse(text: &str) -> Result<Self, Message> {
        let mut parts = text.split('/');
        if parts.clone().count() <= MOST_PARTS && parts.all(is_harmless) {
            Ok(Self(text.to_owned()))
        } else {
            Err(Message::new("file.not-name"))
        }
    }

    /// The same made of a text that may have anything in it.
    pub fn of(text: &str) -> Self {
        let is_refused = |c: char| c.is_control() || REFUSED.contains(&c);
        let name: String = text.replace(is_refused, "_");
        let mut end = name.len().min(MOST_BYTES);
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        let name = name[..end].trim_matches([' ', '.']);
        Self(if is_harmless(name) {
            name.to_owned()
        } else {
            format!("_{name}")
        })
    }

    /// The name with slashes.
    pub fn text(&self) -> &str {
        &self.0
    }

    /// Whether a file with this name is a schematic.
    pub(crate) fn is_schematic(&self) -> bool {
        ending(&self.0).is_some()
    }

    /// The name of a new file.
    #[must_use]
    pub fn written(&self) -> Self {
        if ending(&self.0) == Some(0) {
            self.clone()
        } else {
            Self(format!("{}.{}", self.0, ENDINGS[0]))
        }
    }

    /// The name of the archive with a world.
    #[must_use]
    pub fn packed(&self) -> Self {
        Self(format!("{}.zip", self.0))
    }

    /// Where it lies.
    pub fn below(&self, folder: &Path) -> PathBuf {
        let mut path = folder.to_owned();
        path.extend(self.0.split('/'));
        path
    }

    /// The file this name means, with or without its ending. Touches files.
    pub fn find(&self, folder: &Path) -> Option<Self> {
        let typed = ending(&self.0).map(|_| self.clone());
        let with = ENDINGS.map(|ending| Self(format!("{}.{ending}", self.0)));
        let mut names = typed.into_iter().chain(with);
        names.find(|name| name.below(folder).is_file())
    }

    /// All schematics below a folder in the order of their names, without those of roads. Touches
    /// files.
    pub fn all(folder: &Path) -> io::Result<Vec<Self>> {
        let mut found = Vec::new();
        let mut folders = vec![(folder.to_owned(), String::new())];
        while let Some((path, before)) = folders.pop() {
            let entries = match fs::read_dir(&path) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                entries => entries?,
            };
            for entry in entries {
                let entry = entry?;
                let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                    continue;
                };
                let whole = format!("{before}{name}");
                let Ok(name) = Self::parse(&whole) else {
                    continue;
                };
                let kind = entry.file_type()?;
                if kind.is_dir() && whole != ROADS {
                    folders.push((entry.path(), format!("{whole}/")));
                } else if !kind.is_dir() && ending(&whole).is_some() && found.len() < MOST_FILES {
                    found.push(name);
                }
            }
        }
        found.sort_unstable();
        Ok(found)
    }
}

/// The file with a road, crossing or plot of an area, below the folder of schematics.
pub fn road_file(area: &str, name: &str) -> Name {
    let area = Name::of(area);
    Name(format!("{ROADS}/{}/{name}.{}", area.0, ENDINGS[0]))
}

/// The number of a file's ending.
fn ending(name: &str) -> Option<usize> {
    let (stem, ending) = name.rsplit_once('.')?;
    let is_name = !stem.is_empty() && !stem.ends_with('/');
    let mut all = ENDINGS.iter();
    all.position(|own| own.eq_ignore_ascii_case(ending))
        .filter(|_| is_name)
}

fn is_harmless(part: &str) -> bool {
    let is_refused = |c: char| c.is_control() || REFUSED.contains(&c);
    let stem = part.split('.').next().unwrap_or(part).trim_end();
    let stem = stem.to_ascii_lowercase();
    let port = stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"));
    let is_port = port.is_some_and(|number| {
        let mut digits = number.chars();
        let is_number = |c: char| c.is_ascii_digit() || "¹²³".contains(c);
        digits.next().is_some_and(is_number) && digits.next().is_none()
    });
    !part.is_empty()
        && part.len() <= MOST_BYTES
        && !part.contains(is_refused)
        && !part.starts_with([' ', '.'])
        && !part.ends_with([' ', '.'])
        && !is_port
        && !DEVICES.contains(&&*stem)
}
