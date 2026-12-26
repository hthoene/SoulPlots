//! The folder with schematics as the commands see it.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use soulkit::message::Message;
use soulkit_server::sdk::scheduler;
use soulplots_commands::{Found, Schematics};
use soulplots_core::schematic::{self, Name};

use crate::files::Files;

/// So long the names are suggested without looking again.
const FRESH: Duration = Duration::from_secs(5);

/// See the module. Copies share it.
#[derive(Clone)]
pub struct Library {
    files: Files,
    known: Arc<Mutex<Known>>,
}

#[derive(Default)]
struct Known {
    names: Arc<Vec<Name>>,
    /// When somebody has looked the last time.
    looked: Option<Instant>,
}

impl fmt::Debug for Library {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Library").finish_non_exhaustive()
    }
}

impl Library {
    pub fn new(files: Files) -> Self {
        let known = Arc::default();
        Self { files, known }
    }

    fn folder(&self) -> std::path::PathBuf {
        self.files.folder(&self.files.settings().paths.schematics)
    }
}

impl Schematics for Library {
    fn known(&self) -> Arc<Vec<Name>> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if known.looked.is_none_or(|last| last.elapsed() > FRESH) {
            known.looked = Some(Instant::now());
            let this = self.clone();
            // The next suggestions have them. An error is told by whoever asks for the list.
            let _ = scheduler::run_async(move || drop(this.all()));
        }
        Arc::clone(&known.names)
    }

    fn all(&self) -> Result<Vec<Name>, Message> {
        let names = Name::all(&self.folder());
        let names = names.map_err(|error| schematic::explain(&error.into()))?;
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.names = Arc::new(names.clone());
        Ok(names)
    }

    fn look_at(&self, name: &Name) -> Result<Found, Message> {
        let folder = self.folder();
        let name = name.find(&folder);
        let name = name.ok_or_else(|| Message::new("file.gone"))?;
        let tables = self.files.tables();
        let tables = tables.map_err(|error| Message::new("file.io").arg(error.to_string()))?;
        let most = self.files.settings().schematics.most_bytes();
        let loaded = schematic::load(&name.below(&folder), &tables, most, &self.files.upgraders());
        let loaded = loaded.map_err(|error| schematic::explain(&error))?;
        Ok(Found {
            name,
            size: loaded.clip.bounds().size(),
            losses: loaded.losses,
        })
    }
}
