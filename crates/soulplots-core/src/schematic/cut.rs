//! Taking a part of an area out of the world.

use std::io::ErrorKind;
use std::sync::Arc;

use souledit_core::clipboard::{
    Clipboard, ContentBuilder, Copy, Filter, HeldClipboard, Missing, PastedEntities, Room,
};
use souledit_core::common::context::Tile;
use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::common::shape::Shape;
use souledit_core::common::state::{Fact, StateId};
use souledit_core::common::tables::Tables;
use souledit_core::engine::Memory;
use souledit_core::op::{EntityOperation, Operation};
use soulkit::pos::{BlockBox, BlockPos, SectionPos};

use crate::blank::Blank;
use crate::grid::{Grid, Plan, PlotId};
use crate::view::Area;
use crate::work::PlotShape;

/// More blocks with data and beings than one builds.
const MOST_CONTENTS: u64 = 1 << 20;

/// What of an area becomes a schematic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The plot with this id, from the lowest to the highest layer. Of a merged one all of it.
    Plot(PlotId),
    /// The road on the west side of this plot, from this height on.
    Sideroad(PlotId, i32),
    /// The crossing at its corner in the north-west.
    Crossing(PlotId, i32),
}

/// A part on its way into the memory.
#[derive(Debug)]
pub struct Copying {
    clip: Arc<Clipboard>,
    room: Room,
}

/// What the engine has to do for it.
#[derive(Debug)]
pub struct Task {
    /// The blocks and biomes.
    pub blocks: Operation,
    /// The beings.
    pub beings: Option<Box<dyn EntityOperation>>,
}

/// A box.
#[derive(Debug)]
struct All(BlockBox);

impl Shape for All {
    fn bounds(&self) -> BlockBox {
        self.0
    }

    fn blocks_in(&self, section: SectionPos) -> BlockSet {
        BlockSet::from_box(section, &self.0)
    }
}

/// The roads beside a plot: how far they reach.
fn plan(grid: &Grid, part: Part) -> Option<Plan> {
    let road = grid.road();
    let beside = |at: i32| [at.saturating_sub(road), at.saturating_sub(1)];
    let (id, is_crossing) = match part {
        Part::Plot(_) => return None,
        Part::Sideroad(id, _) => (id, false),
        Part::Crossing(id, _) => (id, true),
    };
    let Plan { min, max } = grid.plot(id);
    let [x, to_x] = beside(min[0]);
    let [z, to_z] = if is_crossing {
        beside(min[1])
    } else {
        [min[1], max[1]]
    };
    Some(Plan {
        min: [x, z],
        max: [to_x, to_z],
    })
}

impl Copying {
    /// What the engine has to do for a part, which changes nothing. `None` if there is no such
    /// part. Takes at most so many bytes.
    pub fn new(
        part: Part,
        area: &Area,
        blank: &Blank,
        tables: &Tables,
        most_bytes: usize,
    ) -> Option<(Self, Task)> {
        let [low, high] = blank.heights();
        let shape: Arc<dyn Shape> = match part {
            Part::Plot(id) => {
                let plot = area.plots.at(id).and_then(|plot| area.plots.get(plot))?;
                Arc::new(PlotShape::new(&area.plots, plot, [low, high]))
            }
            Part::Sideroad(_, from) | Part::Crossing(_, from) => {
                let grid = blank.grid();
                let plan = plan(grid, part).filter(|_| grid.road() > 0)?;
                Arc::new(All(plan.between(from, high)))
            }
        };
        let bounds = shape.bounds();
        let clip = Arc::new(Clipboard::new(bounds, bounds.min()));
        let room = Room::of(Arc::new(Memory::new(most_bytes)));
        let copy = Copy {
            clipboard: Arc::clone(&clip),
            shape,
            mask: None,
            air: air(tables),
            cut: None,
            copies: None,
            biomes: matches!(part, Part::Plot(_)),
            entities: Some(MOST_CONTENTS),
            room: room.clone(),
            max_block_entities: MOST_CONTENTS,
            shared: Arc::default(),
        };
        let (blocks, beings) = copy.into_operation();
        Some((Self { clip, room }, Task { blocks, beings }))
    }

    /// What was copied, once the engine is through. Roads end with their highest block.
    pub fn finish(self, part: Part, tables: &Tables) -> Result<Arc<Clipboard>, Missing> {
        self.clip.content()?;
        if matches!(part, Part::Plot(_)) {
            return Ok(self.clip);
        }
        let Self { clip, room } = self;
        cropped(&clip, tables, room).map(Arc::new)
    }
}

fn air(tables: &Tables) -> StateId {
    let states = tables.states.with_fact(Fact::Air).iter();
    states.min().unwrap_or(StateId::KEEP)
}

/// The sections of a clipboard where they lay in the world.
#[derive(Debug)]
pub(super) struct Tiles {
    tile: Box<dyn Tile>,
    corner: BlockPos,
}

impl Tiles {
    pub fn new(clip: &Arc<Clipboard>, tables: &Tables) -> Self {
        let filter = Filter {
            biomes: true,
            ..Filter::default()
        };
        let held = HeldClipboard::new(Arc::clone(clip));
        Self {
            tile: held.tile(&tables.states, filter),
            corner: clip.bounds().min(),
        }
    }

    /// Reads what of a section lies within a box, which must not be larger than the clipboard.
    pub fn read(
        &self,
        at: SectionPos,
        bounds: &BlockBox,
        into: &mut SectionContent,
    ) -> Result<(), Missing> {
        into.reset(at.y);
        let (start, min) = (at.bounds().min(), self.corner);
        let from = [(start.x, min.x), (start.y, min.y), (start.z, min.z)].map(|(own, low)| {
            let mut next = own.wrapping_sub(low).wrapping_sub(1);
            std::array::from_fn(|_| {
                next = next.wrapping_add(1);
                next
            })
        });
        self.tile
            .fill(&from, &BlockSet::from_box(at, bounds), into)?;
        Ok(())
    }
}

/// The same without the air above it. At least one layer stays.
fn cropped(clip: &Arc<Clipboard>, tables: &Tables, room: Room) -> Result<Clipboard, Missing> {
    let bounds = clip.bounds();
    let (min, max) = (bounds.min(), bounds.max());
    let held = HeldClipboard::new(Arc::clone(clip));
    let tiles = Tiles::new(clip, tables);
    let sections = |bounds: &BlockBox| {
        let heights = bounds.section_heights();
        let chunks = bounds.chunks();
        chunks.flat_map(move |chunk| heights.clone().map(move |y| chunk.section(y)))
    };
    let airs = tables.states.with_fact(Fact::Air);
    let mut new = SectionContent::keep(0);
    let mut top = min.y;
    for at in sections(&bounds) {
        tiles.read(at, &bounds, &mut new)?;
        let is_block = |state| state != StateId::KEEP && !airs.contains(state);
        let highest = new.blocks.blocks_where(is_block).iter().last();
        top = highest.map_or(top, |block| top.max(at.block(block).y));
    }
    let bounds = BlockBox::new(min, BlockPos::new(max.x, top, max.z));
    let mut content = ContentBuilder::new(&bounds, room)?;
    for at in sections(&bounds) {
        tiles.read(at, &bounds, &mut new)?;
        let entities = std::mem::take(&mut new.block_entities);
        content.put(at, &mut new.blocks, entities, new.biomes.as_mut())?;
    }
    let mut beings = PastedEntities {
        at: clip.origin(),
        held,
        bounds,
        most: u64::MAX,
        seed: 0,
    };
    let beings = beings
        .added()
        .map_err(|_| Missing::Disk(ErrorKind::InvalidData))?;
    let cropped = Clipboard::new(bounds, min);
    cropped.fill(Ok(content.finish(beings)?));
    Ok(cropped)
}
