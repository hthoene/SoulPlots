//! Untouched ground in areas that have something of the landscape the world has without them: what the
//! settings say, over what the generator of the world makes.
//!
//! The generator is asked before the blocks change, square by square, by the operation the engine does
//! first; see [`Wanted`]. It makes the same each time, so a work can be done again after a crash.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use souledit_core::clipboard::{Clipboard, Filter, HeldClipboard};
use souledit_core::common::biome::BiomeId;
use souledit_core::common::context::Tile;
use souledit_core::common::nbt::{EncodedCompound, Limits};
use souledit_core::common::section::{BlockEntity, BlockSet, SectionContent};
use souledit_core::common::shape::Shape;
use souledit_core::common::shared::Failure;
use souledit_core::common::state::{StateId, StateSet};
use soulkit::pos::{BlockBox, BlockPos, ChunkPos, SectionPos};

use super::Materials;
use crate::blank::{Blank, Cover, ores};
use crate::view::{Area, Terrain};

/// The chunks along a side of a square that is generated at once.
const SQUARE: i32 = 16;
/// The same for a work on fewer chunks than [`FEW`]: most of a large square would be for nothing.
const SMALL_SQUARE: u32 = 4;
const FEW: usize = 64;
/// Data of a container that takes more memory than this is left out.
const DATA_BYTES: usize = 1 << 20;
/// What would give things each time a plot is cleared.
const TREASURES: [&str; 4] = ["LootTable", "LootTableSeed", "Items", "item"];

/// What the generator of the world has to make before some of the chunks of a job change.
#[derive(Clone, Debug)]
pub struct Wanted {
    /// Those chunks.
    pub(super) chunks: Vec<ChunkPos>,
    /// Where it has to go, before the blocks change.
    pub clipboard: Arc<Clipboard>,
    /// Which blocks are needed.
    pub shape: Arc<dyn Shape>,
    /// How many chunks each side of what is generated at once has.
    pub side: u32,
}

/// The untouched ground of an area, for one job.
#[derive(Debug)]
pub(super) struct Ground {
    blank: Arc<Blank>,
    terrain: Terrain,
    /// `None` if the settings say all of it.
    natural: Option<Natural>,
}

/// What comes from the generator.
#[derive(Debug)]
struct Natural {
    /// The lowest and the highest layer of the world.
    heights: [i32; 2],
    states: Arc<souledit_core::common::state::StateTable>,
    ores: StateSet,
    /// Whether biomes come from it, too. Otherwise the settings have one for the area.
    has_biomes: bool,
    /// By their numbers. Each comes to be when its chunks are generated.
    squares: OnceLock<BTreeMap<[i32; 2], Square>>,
    failure: OnceLock<Failure>,
}

#[derive(Debug)]
struct Square {
    corner: BlockPos,
    tile: Box<dyn Tile>,
}

/// Whole columns in some chunks, as high as the world.
#[derive(Debug)]
struct Pillars {
    bounds: BlockBox,
    /// For each chunk its columns, x first.
    chunks: BTreeMap<[i32; 2], [u64; 4]>,
}

impl Shape for Pillars {
    fn bounds(&self) -> BlockBox {
        self.bounds
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let chunks = self.chunks.keys();
        Some(chunks.map(|&[x, z]| ChunkPos::new(x, z)).collect())
    }

    fn blocks_in(&self, section: SectionPos) -> BlockSet {
        let heights = self.bounds.section_heights();
        let columns = self.chunks.get(&[section.x, section.z]);
        match columns.filter(|_| heights.contains(&section.y)) {
            Some(columns) => crate::blank::columns(|at| columns[at / 64] >> (at % 64) & 1 == 1),
            None => BlockSet::EMPTY,
        }
    }
}

/// The columns of a set of whole ones.
fn pillar(set: &BlockSet) -> [u64; 4] {
    let mut columns = [0; 4];
    for block in set.iter().take_while(|block| block.get() < 256) {
        columns[block.get() / 64] |= 1 << (block.get() % 64);
    }
    columns
}

fn number(chunk: ChunkPos) -> [i32; 2] {
    [chunk.x.div_euclid(SQUARE), chunk.z.div_euclid(SQUARE)]
}

impl Ground {
    pub fn new(area: &Area, with: &Materials<'_>) -> Arc<Self> {
        let terrain = area.rules.terrain;
        let heights = with.heights.filter(|_| area.is_natural());
        let states = &with.tables.states;
        let natural = heights.map(|heights| Natural {
            heights,
            states: Arc::clone(states),
            ores: if terrain == Terrain::Ore {
                ores(states)
            } else {
                StateSet::default()
            },
            has_biomes: area.rules.is_augmented || matches!(terrain, Terrain::Road | Terrain::All),
            squares: OnceLock::new(),
            failure: OnceLock::new(),
        });
        Arc::new(Self {
            blank: Arc::clone(with.blank),
            terrain,
            natural,
        })
    }

    /// The ground of the settings alone.
    pub fn plain(blank: &Arc<Blank>) -> Arc<Self> {
        Arc::new(Self {
            blank: Arc::clone(blank),
            terrain: Terrain::None,
            natural: None,
        })
    }

    pub const fn blank(&self) -> &Arc<Blank> {
        &self.blank
    }

    /// Whether there are roads and walls.
    pub fn has_roads(&self) -> bool {
        self.terrain != Terrain::All
    }

    /// Whether the generator of the world is asked.
    pub const fn is_generated(&self) -> bool {
        self.natural.is_some()
    }

    pub fn failure(&self) -> Option<&Failure> {
        self.natural.as_ref()?.failure.get()
    }

    /// What has to be generated before these chunks change, in which `written` columns get their
    /// untouched ground. Once for each ground.
    pub fn plan(
        &self,
        chunks: impl IntoIterator<Item = ChunkPos>,
        written: impl Fn(ChunkPos) -> BlockSet,
    ) -> Vec<Wanted> {
        let Some(natural) = &self.natural else {
            return Vec::new();
        };
        let mut squares: BTreeMap<_, BTreeMap<_, _>> = BTreeMap::new();
        let mut count = 0;
        for chunk in chunks {
            let written = written(chunk);
            if !written.is_empty() {
                let square = squares.entry(number(chunk)).or_default();
                square.insert([chunk.x, chunk.z], pillar(&written));
                count += 1;
            }
        }
        let side = if count < FEW {
            SMALL_SQUARE
        } else {
            SQUARE.unsigned_abs()
        };
        let [low, high] = natural.heights.map(|y| y >> 4);
        let mut wanted = Vec::with_capacity(squares.len());
        let mut tiles = BTreeMap::new();
        for (number, chunks) in squares {
            let all = || chunks.keys().map(|&[x, z]| ChunkPos::new(x, z));
            let boxes = all().map(|chunk| {
                let corner = chunk.section(low).bounds().min();
                BlockBox::new(corner, chunk.section(high).bounds().max())
            });
            let Some(bounds) = boxes.reduce(|one, two| one.union(&two)) else {
                continue;
            };
            let clipboard = Arc::new(Clipboard::new(bounds, bounds.min()));
            let filter = Filter {
                biomes: true,
                ..Filter::default()
            };
            let held = HeldClipboard::new(Arc::clone(&clipboard));
            let square = Square {
                corner: bounds.min(),
                tile: held.tile(&natural.states, filter),
            };
            tiles.insert(number, square);
            wanted.push(Wanted {
                chunks: all().collect(),
                clipboard,
                side,
                shape: Arc::new(Pillars { bounds, chunks }),
            });
        }
        let _ = natural.squares.set(tiles);
        wanted
    }

    /// Puts the untouched ground into whole columns of a chunk, each as what it belongs to now. Tops
    /// of walls are up to the caller.
    pub fn lay(&self, at: ChunkPos, covers: &[(Cover, BlockSet); 3], new: &mut [SectionContent]) {
        let mut whole = BlockSet::EMPTY;
        for (_, set) in covers {
            whole.unite(set);
        }
        if whole.is_empty() {
            return;
        }
        let Some(natural) = &self.natural else {
            for section in new {
                self.fill(at.section(section.y), covers, section);
                section.biomes_mut().fill_set(&whole, self.blank.biome());
            }
            return;
        };
        let mut raw = SectionContent::keep(0);
        for section in new {
            let place = at.section(section.y);
            raw.reset(section.y);
            raw.biomes_mut();
            if let Err(why) = natural.read(place, &whole, &mut raw) {
                let _ = natural.failure.set(Failure::Clipboard(why));
                return;
            }
            let stays = match self.terrain {
                Terrain::All => whole.clone(),
                Terrain::Road => plots(covers),
                _ => BlockSet::EMPTY,
            };
            if self.has_roads() {
                self.fill(place, covers, section);
            }
            if !stays.is_empty() {
                take(&stays, &mut raw, section);
            }
            if self.terrain == Terrain::Ore {
                let mut found = self.blank.filling(place, &plots(covers));
                found.intersect(&raw.blocks.matching(&natural.ores));
                section
                    .blocks
                    .fill_from(&found, &raw.blocks, |block| block, Some);
            }
            if !natural.has_biomes {
                section.biomes_mut().fill_set(&whole, self.blank.biome());
            } else if let Some(biomes) = &raw.biomes {
                let known = |biome| (biome != BiomeId::KEEP).then_some(biome);
                section
                    .biomes_mut()
                    .fill_from(&whole, biomes, |block| block, known);
            }
        }
    }

    fn fill(&self, at: SectionPos, covers: &[(Cover, BlockSet); 3], new: &mut SectionContent) {
        for (cover, set) in covers {
            self.blank.fill_as(*cover, at, set, new);
        }
    }
}

fn plots(covers: &[(Cover, BlockSet); 3]) -> BlockSet {
    let mut plots = BlockSet::EMPTY;
    for (_, set) in covers.iter().filter(|(cover, _)| *cover == Cover::Plot) {
        plots.unite(set);
    }
    plots
}

impl Natural {
    /// The generated blocks and biomes of a section, or why there are none.
    fn read(&self, at: SectionPos, set: &BlockSet, raw: &mut SectionContent) -> Result<(), String> {
        let squares = self.squares.get();
        let square = squares.and_then(|squares| squares.get(&number(at.chunk())));
        let square = square.ok_or_else(|| "this ground was not generated".to_owned())?;
        let (first, corner) = (at.bounds().min(), square.corner);
        let along = |from: i32, corner: i32| {
            std::array::from_fn(|step| from - corner + i32::try_from(step).unwrap_or(0))
        };
        let from = [
            along(first.x, corner.x),
            along(first.y, corner.y),
            along(first.z, corner.z),
        ];
        let read = square.tile.fill(&from, set, raw);
        read.map_err(|error| error.to_string())
    }
}

/// Puts blocks with their data into a section. Containers come empty: each time a plot is cleared they
/// would have something else in them.
fn take(set: &BlockSet, from: &mut SectionContent, new: &mut SectionContent) {
    let known = |state| (state != StateId::KEEP).then_some(state);
    new.blocks
        .fill_from(set, &from.blocks, |block| block, known);
    new.block_entities.retain(|data| !set.contains(data.block));
    let taken = std::mem::take(&mut from.block_entities).into_iter();
    let taken = taken.filter(|data| set.contains(data.block));
    new.block_entities
        .extend(taken.filter_map(without_treasure));
}

fn without_treasure(mut entity: BlockEntity) -> Option<BlockEntity> {
    let mut data = entity.data.decode(Limits::of_bytes(DATA_BYTES)).ok()?;
    if TREASURES.iter().any(|name| data.get(name).is_some()) {
        for name in TREASURES {
            data.remove(name);
        }
        entity.data = EncodedCompound::new(&data).ok()?;
    }
    Some(entity)
}
