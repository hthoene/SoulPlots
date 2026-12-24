//! Ground in a file: written by [`Keeper`], read by [`Kept`].
//!
//! It is a file of SoulEdit's history: packed, with the names of blocks instead of numbers and a
//! checksum for each part.

use std::fmt;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use souledit_core::clipboard::{Clipboard, ContentBuilder, HeldClipboard, PastedEntities, Room};
use souledit_core::common::nbt::{Compound, Limits, NbtError, Tag};
use souledit_core::common::section::SectionContent;
use souledit_core::common::tables::Tables;
use souledit_core::engine::{
    Change, EntityChange, EntityTruth, Memory, RecordError, Recorder, Summary,
};
use souledit_core::history::{
    EditInfo, EditRecorder, Folder, History, HistoryError, KeepLimits, OldContent,
};
use souledit_core::op::EntityOperation as _;
use souledit_core::world::Entity;
use soulkit::pos::{BlockBox, BlockPos, ChunkPos, SectionPos};

use crate::view::Area;

/// The first file in an empty folder.
const NAME: &str = "000001.seh";

/// More than the data of any being. It comes from the server itself.
const LIMITS: Limits = Limits::of_bytes(1 << 30);

/// What the game makes itself and does not keep.
const FLEETING: [&str; 3] = [
    "minecraft:leash_knot",
    "minecraft:fishing_bobber",
    "minecraft:lightning_bolt",
];

/// What goes by itself after some minutes, or as soon as somebody comes near.
const PASSING: [&str; 5] = [
    "minecraft:item",
    "minecraft:experience_orb",
    "minecraft:arrow",
    "minecraft:spectral_arrow",
    "minecraft:tnt",
];

/// Writes the ground of plots into a file while an edit reads it. Copies share it; one of them has
/// to be the recorder of the edit, so that the file gets its end.
#[derive(Clone, Debug)]
pub struct Keeper(Arc<Mutex<Writing>>);

#[derive(Debug)]
struct Writing {
    file: EditRecorder<Folder>,
    corner: BlockPos,
    is_empty: bool,
}

impl Keeper {
    /// Makes the file at [`Self::path`] in a folder that is empty or not there. `ground` are the plots
    /// with all that lies between them.
    pub fn new(folder: &Path, ground: BlockBox, tables: &Tables) -> Result<Self, HistoryError> {
        let info = EditInfo {
            id: 0,
            player: 0,
            time_ms: 0,
            seed: 0,
            bounds: ground,
            world: String::new(),
            command: String::new(),
        };
        let all = KeepLimits {
            age_ms: u64::MAX,
            bytes: u64::MAX,
            edits: u64::MAX,
        };
        let history = History::open(Folder::new(folder))?;
        Ok(Self(Arc::new(Mutex::new(Writing {
            file: history.recorder(info, tables.clone().into(), all),
            corner: ground.min(),
            is_empty: true,
        }))))
    }

    /// Where the file lies.
    pub fn path(folder: &Path) -> PathBuf {
        folder.join(NAME)
    }

    fn writing(&self) -> MutexGuard<'_, Writing> {
        // After a panic the edit has failed, and the file is thrown away.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds the sections of a chunk.
    pub(super) fn keep(&self, chunk: ChunkPos, sections: &[Change<'_>]) -> Result<(), RecordError> {
        let mut writing = self.writing();
        writing.is_empty = false;
        writing.file.record(chunk, sections)
    }

    /// Adds beings.
    pub(super) fn keep_beings(&self, beings: &[Entity]) -> Result<(), RecordError> {
        let mut writing = self.writing();
        writing.is_empty = false;
        writing.file.record_entities(EntityChange::Removed, beings)
    }
}

impl Recorder for Keeper {
    fn record(&mut self, _: ChunkPos, _: &[Change<'_>]) -> Result<(), RecordError> {
        Ok(())
    }

    fn correct(&mut self, _: ChunkPos, _: &[SectionContent]) -> Result<(), RecordError> {
        Ok(())
    }

    fn record_entities(&mut self, _: EntityChange, _: &[Entity]) -> Result<(), RecordError> {
        Ok(())
    }

    fn correct_entities(&mut self, _: EntityChange, _: &[EntityTruth]) -> Result<(), RecordError> {
        Ok(())
    }

    fn flush(&mut self) -> Result<(), RecordError> {
        Ok(())
    }

    fn finish(&mut self, summary: &Summary, _: &[SectionPos]) -> Result<(), RecordError> {
        let mut writing = self.writing();
        if writing.is_empty {
            // Untouched ground is a file as well.
            let at = writing.corner.section();
            let nothing = SectionContent::keep(at.y);
            let change = Change {
                old: &nothing,
                new: &nothing,
            };
            writing.file.record(at.chunk(), &[change])?;
        }
        // The edit itself has changed nothing, but this is no reason to throw the file away.
        let summary = Summary {
            changed: summary.changed.max(1),
            ..summary.clone()
        };
        writing.file.finish(&summary, &[])
    }
}

/// The ground of plots in a file.
pub struct Kept {
    pub(super) content: OldContent<File>,
}

impl fmt::Debug for Kept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Kept")
            .field("ground", &self.content.info().bounds)
            .finish_non_exhaustive()
    }
}

impl Kept {
    /// Opens a file and checks it. An error as well if not all of the ground is in it.
    pub fn open(path: &Path, tables: &Tables) -> Result<Self, HistoryError> {
        let content = OldContent::read(File::open(path)?, &tables.clone().into())?;
        if content.is_complete() {
            Ok(Self { content })
        } else {
            Err(HistoryError::Damaged)
        }
    }

    /// Whether it is the ground of all plots of an area that has an end.
    pub fn is_of(&self, area: &Area) -> bool {
        let extent = area.plots.grid().extent();
        let (min, max) = (self.ground().min(), self.ground().max());
        extent.is_some_and(|all| all.min == [min.x, min.z] && all.max == [max.x, max.z])
    }

    /// Where the ground lay.
    pub(super) fn corner(&self) -> BlockPos {
        self.content.info().bounds.min()
    }

    /// The box around the plots and all between them.
    pub(super) fn ground(&self) -> BlockBox {
        self.content.info().bounds
    }

    /// All of its beings, as they were.
    pub(super) fn beings(&self) -> Result<Vec<Entity>, RecordError> {
        let beings = self.content.removed_entities();
        beings.map_err(|error| RecordError::Failed(error.to_string()))
    }
}

/// Beings that come to another place, so many blocks to the east and south. They get new ids, which
/// are the same each time for the same seed.
pub(super) fn shifted(
    beings: Vec<Entity>,
    [x, z]: [i32; 2],
    ground: BlockBox,
    seed: u64,
) -> Result<Vec<Entity>, RecordError> {
    let blocks = beings.iter().map(Entity::block);
    let blocks = blocks.map(|at| BlockBox::new(at, at));
    let Some(around) = blocks.reduce(|one, two| one.union(&two)) else {
        return Ok(Vec::new());
    };
    // With the ground they know places in, but no higher than they are themselves.
    let level = |at: BlockPos, y| BlockPos::new(at.x, y, at.z);
    let bounds = around.union(&BlockBox::new(
        level(ground.min(), around.min().y),
        level(ground.max(), around.max().y),
    ));
    let clipboard = Arc::new(Clipboard::new(bounds, bounds.min()));
    let room = Room::of(Arc::new(Memory::new(usize::MAX)));
    let content = ContentBuilder::new(&bounds, room).and_then(|all| all.finish(beings));
    let content = content.map_err(|why| RecordError::Failed(format!("{why:?}")))?;
    clipboard.fill(Ok(content));
    let at = bounds.min().offset([x, 0, z]);
    let held = HeldClipboard::new(clipboard);
    PastedEntities {
        bounds: held.bounds_at(at),
        held,
        at,
        most: u64::MAX,
        seed,
    }
    .added()
}

/// The id of a being and of all that ride it.
pub(super) fn ids(being: &Entity) -> Result<Vec<u128>, RecordError> {
    let mut ids = vec![being.uuid];
    riders(&decode(being)?, &mut ids);
    Ok(ids)
}

/// Whether a being can come to another place.
pub(super) fn lasts(being: &Entity) -> Result<bool, RecordError> {
    is_none_of(being, &FLEETING)
}

/// Whether a being is still there after a while if nobody does anything to it.
pub(super) fn stays(being: &Entity) -> Result<bool, RecordError> {
    is_none_of(being, &PASSING)
}

fn is_none_of(being: &Entity, kinds: &[&str]) -> Result<bool, RecordError> {
    let data = decode(being)?;
    let is_it = |kind: &&str| matches!(data.get("id"), Some(Tag::String(id)) if id == kind);
    Ok(!kinds.iter().any(is_it))
}

fn decode(being: &Entity) -> Result<Compound, RecordError> {
    let unreadable = |why: NbtError| RecordError::Failed(why.to_string());
    being.data.decode(LIMITS).map_err(unreadable)
}

fn riders(data: &Compound, ids: &mut Vec<u128>) {
    let Some(Tag::List(all)) = data.get("Passengers") else {
        return;
    };
    for rider in all {
        let Tag::Compound(rider) = rider else {
            continue;
        };
        if let Some(Tag::IntArray(numbers)) = rider.get("UUID") {
            let add = |id: u128, &number: &i32| id << 32 | u128::from(number.cast_unsigned());
            ids.push(numbers.iter().fold(0, add));
        }
        riders(rider, ids);
    }
}
