//! Reading and writing schematics. All functions touch files and take their time.

use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::Arc;

use souledit_core::clipboard::{Clipboard, Content, HeldClipboard, Missing, Room};
use souledit_core::common::tables::Tables;
use souledit_core::engine::Memory;
use souledit_core::format::{
    Format, FormatError, LoadOrder, Loading, MOST_UNPACKED, SaveOrder, Saving,
};
use souledit_core::upgrade::Upgraders;
use soulkit::files::NewFile;
use soulkit::message::Message;

use super::name::road_file;
use crate::blank::Designs;

/// Larger boxes are no buildings.
const MOST_BLOCKS: u64 = 1 << 32;
/// The same for blocks with data and for beings.
const MOST_CONTENTS: u64 = 1 << 20;
/// Written is what most editors read.
const FORMAT: &str = "sponge.3";

/// A schematic in the memory.
#[derive(Clone, Debug)]
pub struct Loaded {
    /// Its blocks.
    pub clip: Arc<Clipboard>,
    /// What did not come along.
    pub losses: Losses,
}

/// How much of a file did not come along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Losses {
    /// How many blocks this server does not know. There is air for them.
    pub unknown: u64,
    /// How many blocks have lost their data and how many beings are missing, because the server
    /// could not upgrade them.
    pub not_upgraded: u64,
}

/// Reads a file that takes so many bytes at most in the memory. One of an older version of the
/// game is upgraded.
pub fn load(
    path: &Path,
    tables: &Tables,
    most_bytes: usize,
    upgraders: &Upgraders,
) -> Result<Loaded, FormatError> {
    let mut loading = Loading::new(LoadOrder {
        file: Box::new(File::open(path)?),
        format: None,
        states: Arc::clone(&tables.states),
        biomes: Arc::clone(&tables.biomes),
        room: Room::of(Arc::new(Memory::new(most_bytes))),
        max_unpacked: MOST_UNPACKED,
        max_volume: MOST_BLOCKS,
        max_block_entities: MOST_CONTENTS,
        max_entities: MOST_CONTENTS,
        upgraders: Some(upgraders.clone()),
        // They lie in the folder of the server.
        without_commands: false,
    })?;
    loop {
        if let Some(loaded) = loading.step()? {
            let left_out = loaded.left_out;
            return Ok(Loaded {
                clip: Arc::new(loaded.clipboard),
                losses: Losses {
                    unknown: loaded.unknown_count.into(),
                    not_upgraded: left_out.block_entities + left_out.entities,
                },
            });
        }
    }
}

/// Writes a file. An older one with this name stays until the new one is complete.
pub fn save(
    path: &Path,
    clip: &Arc<Clipboard>,
    tables: &Tables,
    now_ms: i64,
) -> Result<(), FormatError> {
    let new = NewFile::beside(path)?;
    // Writing takes the file away; its end comes back through this.
    let (file, comes_back) = Lent::new(new);
    let mut saving = Saving::new(SaveOrder {
        file: Box::new(file),
        format: Format::named(FORMAT).ok_or(FormatError::Unknown)?,
        held: HeldClipboard::new(Arc::clone(clip)),
        states: Arc::clone(&tables.states),
        biomes: Arc::clone(&tables.biomes),
        time_ms: now_ms,
        // Only a clipboard that stands at an angle needs some, and none does.
        room: Room::of(Arc::new(Memory::new(usize::MAX))),
    })?;
    let written = loop {
        if let Some(file) = saving.step()? {
            break file;
        }
    };
    drop(written);
    let new = comes_back.try_recv();
    let new = new.map_err(|_| io::Error::other("the file is lost"))?;
    new.finish()?.put(path)?;
    Ok(())
}

/// The schematics of an area below the folder of all, as far as there are any, and what of
/// them did not come along. An error names the file.
pub fn designs(
    folder: &Path,
    area: &str,
    tables: &Tables,
    most_bytes: usize,
    upgraders: &Upgraders,
) -> Result<(Designs, Losses), (String, FormatError)> {
    let mut losses = Losses::default();
    let mut left = most_bytes;
    let mut read = |name| {
        let name = road_file(area, name);
        match load(&name.below(folder), tables, left, upgraders) {
            Ok(loaded) => {
                losses.unknown += loaded.losses.unknown;
                losses.not_upgraded += loaded.losses.not_upgraded;
                let content = loaded.clip.content().ok();
                left = left.saturating_sub(content.map_or(0, Content::bytes));
                Ok(Some(loaded.clip))
            }
            Err(FormatError::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err((name.text().to_owned(), error)),
        }
    };
    let designs = Designs {
        sideroad: read("sideroad")?,
        intersection: read("intersection")?,
        plot: read("plot")?,
        ..Designs::default()
    };
    Ok((designs, losses))
}

/// Why a file cannot be read or written, for players and the log.
pub fn explain(error: &FormatError) -> Message {
    match error {
        FormatError::Io(error) if error.kind() == io::ErrorKind::NotFound => {
            Message::new("file.gone")
        }
        FormatError::Io(error) => Message::new("file.io").arg(error.to_string()),
        FormatError::Unread(_)
        | FormatError::TooOld(_)
        | FormatError::NotUpgraded
        | FormatError::UpgradeDenied
        | FormatError::UpgradeRefused(_) => Message::new("file.old"),
        FormatError::TooLarge { .. }
        | FormatError::TooManyStates { .. }
        | FormatError::TooManyBlockEntities { .. }
        | FormatError::MemoryFull
        | FormatError::DiskFull
        | FormatError::NoRoom
        | FormatError::UpgradeTooLarge
        | FormatError::NoContent(
            Missing::MemoryFull
            | Missing::FileFull
            | Missing::TooManyBlockEntities
            | Missing::TooManyEntities,
        ) => Message::new("file.large"),
        FormatError::NoBlocks | FormatError::NoContent(_) => Message::new("file.empty"),
        FormatError::Damaged | FormatError::Unknown | FormatError::Other(_) => {
            Message::new("file.damaged")
        }
    }
}

/// A file that comes back when it is dropped.
struct Lent {
    file: Option<NewFile>,
    back: std::sync::mpsc::Sender<NewFile>,
}

impl Lent {
    fn new(file: NewFile) -> (Self, std::sync::mpsc::Receiver<NewFile>) {
        let (back, comes_back) = std::sync::mpsc::channel();
        let file = Some(file);
        (Self { file, back }, comes_back)
    }

    fn file(&mut self) -> io::Result<&mut NewFile> {
        self.file
            .as_mut()
            .ok_or_else(|| io::ErrorKind::BrokenPipe.into())
    }
}

impl io::Write for Lent {
    fn write(&mut self, content: &[u8]) -> io::Result<usize> {
        self.file()?.write(content)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file()?.flush()
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        if let Some(file) = self.file.take() {
            // Nobody waits for it after an error.
            let _ = self.back.send(file);
        }
    }
}
