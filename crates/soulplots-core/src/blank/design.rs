//! Schematics for roads and plots, laid over the ground of the settings.

use std::array;
use std::sync::Arc;

use souledit_core::clipboard::{Clipboard, Filter, HeldClipboard, PastedEntities};
use souledit_core::common::context::Tile;
use souledit_core::common::nbt::{EncodedCompound, Limits, Tag};
use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::common::state::{Axis, StateId, StateTable, Turn};
use souledit_core::op::EntityOperation as _;
use souledit_core::world::Entity;
use soulkit::pos::{BlockBox, BlockPos, ChunkPos, SectionPos};

use super::ground::{columns, layers, seed};
use crate::grid::{Grid, Plan, PlotId};

/// What all beings from these schematics carry among their tags, so that they can go again.
const TAG: &str = "soulplots_design";
/// The data of a being, as large as the game itself reads it.
pub const BEING: Limits = Limits::of_bytes(2 << 20);

/// The schematics of an area.
#[derive(Clone, Debug, Default)]
pub struct Designs {
    /// The road on the west side of a plot, as wide as the road and as long as the plot.
    pub sideroad: Option<Arc<Clipboard>>,
    /// Where roads cross, as large as the road is wide.
    pub intersection: Option<Arc<Clipboard>>,
    /// What stands on each plot.
    pub plot: Option<Arc<Clipboard>>,
    /// Where roads begin.
    pub roads_from: Base,
    /// Where plots begin.
    pub plots_from: Base,
}

/// The height at which the lowest layer of a schematic comes to lie.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Base {
    /// That of the floor. A schematic of a plot that is as tall as the whole area begins at the
    /// bottom all the same.
    #[default]
    Floor,
    /// The same, or that of the wall if it is lower.
    FloorOrWall,
    /// The lowest one that is not bedrock.
    Bottom,
}

/// Which schematic does not fit the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Misfit {
    /// The name of its file, without the extension.
    pub name: &'static str,
    /// Its blocks along x and z.
    pub size: [u32; 2],
    /// What they have to be.
    pub wanted: [i32; 2],
}

/// Where the schematics lie, by whether x and z are those of a road: the plot, the roads north and
/// south of it, those west and east, and the crossing.
#[derive(Debug)]
pub(super) struct Laid {
    grid: Grid,
    zones: [Option<Zone>; 4],
    air: StateId,
    seed: u64,
}

/// A schematic that repeats in every cell.
#[derive(Debug)]
struct Zone {
    held: HeldClipboard,
    tile: Box<dyn Tile>,
    low: i32,
    high: i32,
}

/// Where a coordinate lies in its zone, and whether that is a road.
type Place = (bool, i32);

impl Designs {
    /// Whether there are none.
    pub const fn is_empty(&self) -> bool {
        self.sideroad.is_none() && self.intersection.is_none() && self.plot.is_none()
    }
}

impl Laid {
    /// Turns the road for the other two sides. `lows` are the heights at which plots and roads
    /// begin, `heights` the lowest and the highest layer for blocks.
    pub fn new(
        name: &str,
        grid: Grid,
        designs: &Designs,
        [plots, roads]: [i32; 2],
        heights: [i32; 2],
        (states, air): (&Arc<StateTable>, StateId),
    ) -> Result<Self, Misfit> {
        let ([wide, long], road) = (grid.size(), grid.road());
        let zone = |clip: &Option<Arc<Clipboard>>, name, quarters, low, wanted: [i32; 2]| {
            let Some(clip) = clip else { return Ok(None) };
            let [x, y, z] = clip.bounds().size();
            if [x, z] != wanted.map(i32::cast_unsigned) {
                let size = [x, z];
                return Err(Misfit { name, size, wanted });
            }
            let turn = Turn::around(Axis::Y, quarters);
            let held = HeldClipboard::new(Arc::clone(clip)).turned(turn);
            let filter = Filter::default();
            Ok(Some(Zone {
                tile: held.tile(states, filter),
                held,
                low,
                high: low.saturating_add_unsigned(y - 1).min(heights[1]),
            }))
        };
        // One as tall as the area holds what lies below the floor, too.
        let tall = heights[1].abs_diff(heights[0]) + 1;
        let is_tall = |clip: &Arc<Clipboard>| clip.bounds().size()[1] >= tall;
        let mut plot = zone(&designs.plot, "plot", 0, plots, [wide, long])?;
        if let Some(zone) = &mut plot
            && designs.plot.as_ref().is_some_and(is_tall)
        {
            (zone.low, zone.high) = (heights[0], heights[1]);
        }
        let straight =
            |quarters| zone(&designs.sideroad, "sideroad", quarters, roads, [road, long]);
        let crossing = zone(
            &designs.intersection,
            "intersection",
            0,
            roads,
            [road, road],
        )?;
        Ok(Self {
            grid,
            // Seen from above, the west side becomes the south side by a quarter to the left.
            zones: [plot, straight(-1)?, straight(0)?, crossing],
            air,
            seed: seed(name),
        })
    }

    /// Which zone a block lies in, and where in it.
    fn place(&self, axis: usize, at: i32) -> Place {
        let first = self.grid.plot(PlotId::new(1, 1)).min[axis];
        let along = at.wrapping_sub(first).rem_euclid(self.grid.cell()[axis]);
        let size = self.grid.size()[axis];
        if along < size {
            (false, along)
        } else {
            (true, along - size)
        }
    }

    fn places(&self, axis: usize, first: i32) -> [Place; 16] {
        let mut at = first;
        array::from_fn(|_| {
            let place = self.place(axis, at);
            at = at.wrapping_add(1);
            place
        })
    }

    const fn number(is_road: [bool; 2]) -> usize {
        is_road[0] as usize * 2 + is_road[1] as usize
    }

    /// The columns of a chunk that have a schematic, as blocks of any of its sections.
    pub fn columns(&self, chunk: ChunkPos) -> BlockSet {
        let first = chunk.section(0).bounds().min();
        let (xs, zs) = (self.places(0, first.x), self.places(1, first.z));
        columns(|at| self.zones[Self::number([xs[at % 16].0, zs[at / 16].0])].is_some())
    }

    /// The height at which the schematic of a column begins.
    pub fn lowest_at(&self, at: BlockPos) -> Option<i32> {
        let number = Self::number([self.place(0, at.x).0, self.place(1, at.z).0]);
        self.zones[number].as_ref().map(|zone| zone.low)
    }

    /// The lowest and the highest layer of all schematics; `None` if there are none.
    pub fn heights(&self) -> Option<[i32; 2]> {
        let zones = self.zones.iter().flatten();
        let heights = zones.map(|zone| [zone.low, zone.high]);
        heights.reduce(|one, two| [one[0].min(two[0]), one[1].max(two[1])])
    }

    /// The highest layer of those for roads.
    pub fn roads_to(&self) -> Option<i32> {
        let roads = self.zones[1..].iter().flatten();
        roads.map(|zone| zone.high).max()
    }

    /// Lays them over the ground in these blocks. What lies above their lowest layer goes.
    pub fn lay(&self, at: SectionPos, set: &BlockSet, new: &mut SectionContent) {
        let first = at.bounds().min();
        let (xs, zs) = (self.places(0, first.x), self.places(1, first.z));
        for (number, zone) in self.zones.iter().enumerate() {
            let Some(zone) = zone else { continue };
            let mut part = layers(at, zone.low, i32::MAX);
            part.intersect(set);
            if part.is_empty() {
                continue;
            }
            let is_here = |at: usize| Self::number([xs[at % 16].0, zs[at / 16].0]) == number;
            part.intersect(&columns(is_here));
            if part.is_empty() {
                continue;
            }
            new.blocks.fill_set(&part, self.air);
            new.block_entities
                .retain(|entity| !part.contains(entity.block));
            part.intersect(&layers(at, zone.low, zone.high));
            let mut height = first.y.wrapping_sub(zone.low).wrapping_sub(1);
            let heights = array::from_fn(|_| {
                height = height.wrapping_add(1);
                height
            });
            let from = [xs.map(|place| place.1), heights, zs.map(|place| place.1)];
            // It lies in the memory, where reading does not fail.
            let read = zone.tile.fill(&from, &part, new);
            debug_assert!(read.is_ok());
        }
    }

    /// Whether any of them has blocks with data or beings.
    pub fn has_contents(&self) -> bool {
        let mut contents = self
            .zones
            .iter()
            .flatten()
            .filter_map(|zone| zone.held.clipboard.content().ok());
        contents.any(|content| content.block_entities() > 0) || self.has_beings()
    }

    /// Whether any of them has beings.
    pub fn has_beings(&self) -> bool {
        self.zones.iter().flatten().any(Zone::has_beings)
    }

    /// The beings that stand in blocks for which `is_in` says so, near a part of the world. They
    /// are the same ones each time.
    pub fn beings(&self, near: &Plan, is_in: impl Fn(BlockPos) -> bool) -> Vec<Entity> {
        let mut beings = Vec::new();
        if !self.has_beings() {
            return beings;
        }
        // A road belongs to the cell before it here, wherever its middle lies.
        let cell = self.grid.cell();
        let first = self.grid.plot(PlotId::new(1, 1)).min;
        let corners = |axis: usize| {
            let (first, cell) = (first[axis], cell[axis]);
            let cell_of = |at: i32| at.saturating_sub(first).div_euclid(cell);
            (cell_of(near.min[axis])..=cell_of(near.max[axis]))
                .map(move |number| number.saturating_mul(cell).saturating_add(first))
        };
        let size = self.grid.size();
        for (x, z) in corners(0).flat_map(|x| corners(1).map(move |z| (x, z))) {
            for (number, zone) in self.zones.iter().enumerate() {
                let Some(zone) = zone.as_ref().filter(|zone| zone.has_beings()) else {
                    continue;
                };
                let [x, z] = [(x, number & 2 != 0, size[0]), (z, number & 1 != 0, size[1])]
                    .map(|(at, is_road, size)| at.saturating_add(if is_road { size } else { 0 }));
                let place = [x, z, i32::try_from(number).unwrap_or(0)];
                let seed = place.iter().fold(self.seed, |seed, part| {
                    let mixed = seed ^ u64::from(part.cast_unsigned());
                    mixed.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31)
                });
                beings.extend(zone.beings_at([x, z], seed));
            }
        }
        beings.retain(|being| is_in(being.block()));
        beings
    }
}

impl Zone {
    fn has_beings(&self) -> bool {
        let content = self.held.clipboard.content();
        content.is_ok_and(|content| content.entity_count() > 0)
    }

    fn beings_at(&self, [x, z]: [i32; 2], seed: u64) -> impl Iterator<Item = Entity> {
        let corner = self.held.bounds_at(BlockPos::new(0, 0, 0)).min();
        let at = BlockPos::new(
            x.saturating_sub(corner.x),
            self.low.saturating_sub(corner.y),
            z.saturating_sub(corner.z),
        );
        let mut pasted = PastedEntities {
            held: self.held.clone(),
            at,
            bounds: BlockBox::new(
                BlockPos::new(x, self.low, z),
                BlockPos::new(x, self.high, z),
            ),
            most: u64::MAX,
            seed,
        };
        // They lie in the memory. One whose data cannot be read was never one.
        let beings = pasted.added().unwrap_or_default();
        beings.into_iter().filter_map(tagged)
    }
}

/// Marks a being as one from a schematic of an area.
fn tagged(mut being: Entity) -> Option<Entity> {
    let mut data = being.data.decode(BEING).ok()?;
    let mut tags = match data.remove("Tags") {
        Some(Tag::List(tags)) => tags,
        _ => Vec::new(),
    };
    if !tags.iter().any(is_tag) {
        tags.push(Tag::String(TAG.to_owned()));
    }
    data.insert("Tags", Tag::List(tags));
    being.data = EncodedCompound::new(&data).ok()?;
    Some(being)
}

/// Whether a being comes from a schematic of an area.
pub(crate) fn is_from_design(being: &Entity) -> bool {
    let data = being.data.decode(BEING);
    let tags = data.ok().and_then(|mut data| data.remove("Tags"));
    matches!(tags, Some(Tag::List(tags)) if tags.iter().any(is_tag))
}

fn is_tag(tag: &Tag) -> bool {
    matches!(tag, Tag::String(text) if text == TAG)
}
