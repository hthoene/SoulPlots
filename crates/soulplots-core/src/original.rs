//! The ground single plots had before they were plots. Clearing one and giving it up bring it back.
//!
//! It is in a file for each area, as [`Kept`](crate::work::Kept) reads it. All functions touch files.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::backup::folder_name;

/// The folder with these files.
#[derive(Clone, Debug)]
pub struct Originals(PathBuf);

impl Originals {
    /// Those in the plugin's folder.
    pub fn of(plugin: &Path) -> Self {
        Self(plugin.join("originals"))
    }

    /// Where the file of an area lies.
    pub fn path(&self, area: &str) -> PathBuf {
        let name = folder_name(&area.to_ascii_lowercase());
        self.0.join(format!("{name}.ground"))
    }

    /// Takes over a file that is complete and on the disk.
    pub fn put(&self, area: &str, file: &Path) -> io::Result<()> {
        fs::create_dir_all(&self.0)?;
        fs::rename(file, self.path(area))?;
        // Otherwise a loss of power could undo it when nobody writes the ground down any more. Not
        // every system can do that with a folder.
        if let Ok(folder) = File::open(&self.0) {
            let _ = folder.sync_all();
        }
        Ok(())
    }

    /// Gives a copy of an area the same, unless it has some.
    pub fn copy(&self, from: &str, to: &str) -> io::Result<()> {
        let (from, to) = (self.path(from), self.path(to));
        if from.try_exists()? && !to.try_exists()? {
            fs::copy(from, to)?;
        }
        Ok(())
    }

    /// Forgets the ground of an area that is not there any more.
    pub fn remove(&self, area: &str) -> io::Result<()> {
        match fs::remove_file(self.path(area)) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }
}
