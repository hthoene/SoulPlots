//! The ground of an area.

use std::array;
use std::sync::Arc;

use souledit_core::common::biome::BiomeId;
use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::common::state::{Block, StateId, StateSet, StateTable};
use souledit_core::common::tables::Tables;
use souledit_core::parse::Context;
use souledit_core::pattern::Pattern;
use souledit_core::world::{Entity, OldWorld};
use soulkit::pos::{BlockBox, BlockIndex, BlockPos, ChunkPos, SectionPos};

use super::design::{Base, Designs, Laid, Misfit};
use super::repeated::{Mix, Mixing};
use super::{BlankError, bucket};
use crate::grid::{Grid, Plan, PlotId};
use crate::settings::AreaSettings;
use crate::view::Terrain;

/// The narrowest road with room for a sign between the walls.
const SIGN_ROAD: i32 = 3;
/// Blocks of a layer of a chunk or section.
const LAYER: usize = 16 * 16;
/// Squares of four blocks in a layer of a chunk.
const CELLS: usize = 4 * 4;

/// What a column of blocks belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// A plot.
    Plot,
    /// The outermost line of the road around a plot.
    Wall,
    /// The rest of the road.
    Road,
}

/// The untouched ground of an area.
#[derive(Debug)]
pub struct Blank {
    grid: Grid,
    biome: BiomeId,
    /// The lowest and the highest layer that is generated.
    heights: [i32; 2],
    /// From the bottom to the top, by [`Cover`].
    stacks: [Vec<Layer>; 3],
    /// The same cut into heights at which nothing changes in any of them, without those that are
    /// air everywhere.
    bands: Vec<Band>,
    levels: Levels,
    /// The wall's top while nobody owns the plot, and as soon as somebody does.
    tops: [Arc<dyn Pattern>; 2],
    /// Whether walls have a top at all.
    has_tops: bool,
    /// What says whose a plot is; `None` if there are no signs.
    sign: Option<StateId>,
    air: StateId,
    /// The schematics over all of that.
    laid: Option<Laid>,
}

/// The heights of an area. Each layer named here is included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levels {
    /// The lowest layer that is not bedrock.
    pub lowest: i32,
    /// The floor of the plots.
    pub floor: i32,
    /// The highest layer of the wall without its top.
    pub wall: i32,
    /// The highest layer that is generated.
    pub highest: i32,
}

/// The same blocks from the layer below, up to a height.
#[derive(Clone, Debug)]
struct Layer {
    top: i32,
    blocks: Blocks,
}

/// What a setting names.
#[derive(Clone, Debug)]
struct Blocks {
    pattern: Arc<dyn Pattern>,
    /// The same if it is a mixture the server picks from.
    mix: Option<Arc<Mix>>,
}

#[derive(Debug)]
struct Band {
    low: i32,
    high: i32,
    /// The state for each [`Cover`]; `None` if one of them is a mixture.
    states: Option<[u32; 3]>,
}

/// Blocks of the ground do not look at the world.
struct Nowhere;

impl OldWorld for Nowhere {
    fn section(&self, _: SectionPos) -> Option<&SectionContent> {
        None
    }
}

impl Cover {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Plot, Self::Wall, Self::Road];

    /// By the distance from the plot along one axis. A column is the later one of its two axes.
    const fn of(from_plot: i32) -> Self {
        match from_plot {
            0 => Self::Plot,
            1 => Self::Wall,
            _ => Self::Road,
        }
    }
}

impl Blank {
    /// The ground of the area with this name. The name decides which block of a mixture comes
    /// where.
    pub fn new(name: &str, settings: &AreaSettings, tables: &Tables) -> Result<Self, BlankError> {
        Self::mixed(name, settings, tables, Mixing::Engine)
    }

    /// The same with the rule that picks the blocks of mixtures.
    pub fn mixed(
        name: &str,
        settings: &AreaSettings,
        tables: &Tables,
        mixing: Mixing,
    ) -> Result<Self, BlankError> {
        let AreaSettings {
            plot,
            wall,
            road,
            world,
            ..
        } = settings;
        let grid = settings.grid().map_err(BlankError::Grid)?;
        let biome = tables.biomes.find(&plot.biome);
        let biome = biome.ok_or_else(|| BlankError::Biome(plot.biome.clone()))?;

        let (low, high) = (world.min_gen_height, world.max_gen_height);
        let above = i32::from(wall.place_top_block);
        for (key, height, max) in [
            ("world.max_gen_height", high, i32::MAX),
            ("plot.height", plot.height, high),
            ("wall.height", wall.height, high - above),
            ("road.height", road.height, high),
        ] {
            if !(low + 1..=max).contains(&height) {
                let min = low + 1;
                return Err(BlankError::Height { key, min, max });
            }
        }

        let blocks = |number: u64, key: &'static str, text: &str| {
            // Each with a seed of its own, so that a change to one text moves no other's blocks.
            let seed = seed(name).wrapping_add(number);
            let nowhere = BlockPos::new(0, 0, 0);
            let area = BlockBox::new(nowhere, nowhere);
            let (states, biomes) = (Arc::clone(&tables.states), Arc::clone(&tables.biomes));
            let mut context = Context::new(states, biomes, area, seed);
            context.allows_data = false;
            let wrong = |from| BlankError::Blocks { key, from };
            let pattern: Arc<dyn Pattern> = bucket::parse(text, &context).map_err(wrong)?.into();
            if mixing == Mixing::Engine || pattern.only_state().is_some() {
                return Ok(Blocks { pattern, mix: None });
            }
            let shares = bucket::shares(text, &context).map_err(wrong)?;
            let mix = Arc::new(Mix::new(seed, &shares));
            Ok(Blocks {
                pattern: Arc::<Mix>::clone(&mix),
                mix: Some(mix),
            })
        };
        let air = blocks(0, "", "air")?;
        let empty = air.pattern.only_state().unwrap_or(StateId::KEEP);
        let bedrock = blocks(0, "plot.bedrock", "bedrock")?;
        let filling = blocks(1, "plot.filling", &plot.filling)?;
        let floor = blocks(2, "plot.floor", &plot.floor)?;
        let body = blocks(3, "wall.filling", &wall.filling)?;
        let top = blocks(4, "wall.block", &wall.block)?;
        let surface = blocks(5, "road.block", &road.block)?;
        let claimed = if wall.place_top_block {
            blocks(6, "wall.block-claimed", &wall.block_claimed)?
        } else {
            air.clone()
        };
        let sign = plot.create_signs.then(|| sign(&plot.sign_material, tables));

        let stack = |layers: &[(i32, &Blocks)]| {
            // Without bedrock its layer ends where the air below does, so there is none.
            let bottom = [(low - 1, &air), (low - i32::from(!plot.bedrock), &bedrock)];
            let above = [(i32::MAX, &air)];
            let layers = bottom.iter().chain(layers).chain(&above);
            let mut stack: Vec<Layer> = Vec::new();
            for &(top, blocks) in layers {
                if stack.last().is_none_or(|below| below.top < top) {
                    let blocks = blocks.clone();
                    stack.push(Layer { top, blocks });
                }
            }
            stack
        };
        let stacks = [
            stack(&[(plot.height - 1, &filling), (plot.height, &floor)]),
            stack(&[(wall.height, &body), (wall.height + above, &top)]),
            stack(&[(road.height, &surface)]),
        ];
        Ok(Self {
            grid,
            biome,
            heights: [low, high],
            bands: bands(&stacks, low),
            levels: Levels {
                lowest: low + i32::from(plot.bedrock),
                floor: plot.height,
                wall: wall.height,
                highest: high,
            },
            tops: [if wall.place_top_block { top } else { air }, claimed]
                .map(|blocks| blocks.pattern),
            has_tops: wall.place_top_block,
            sign: sign.transpose()?.filter(|_| grid.road() >= SIGN_ROAD),
            stacks,
            air: empty,
            laid: None,
        })
    }

    /// The same with these schematics instead of those it has.
    pub fn with_designs(
        self,
        name: &str,
        designs: &Designs,
        tables: &Tables,
    ) -> Result<Self, Misfit> {
        let laid = (!designs.is_empty()).then(|| {
            let lows = [
                self.plots_from(designs.plots_from),
                self.roads_from(designs.roads_from),
            ];
            let states = (&tables.states, self.air);
            Laid::new(name, self.grid, designs, lows, self.heights, states)
        });
        let laid = laid.transpose()?;
        Ok(Self { laid, ..self })
    }

    /// The height at which schematics of plots begin.
    pub const fn plots_from(&self, base: Base) -> i32 {
        match base {
            Base::Bottom => self.levels.lowest,
            Base::Floor | Base::FloorOrWall => self.levels.floor,
        }
    }

    /// The height at which schematics of roads begin.
    pub fn roads_from(&self, base: Base) -> i32 {
        let Levels {
            lowest,
            floor,
            wall,
            ..
        } = self.levels;
        let road = self.stacks[Cover::Road as usize].iter().rev().nth(1);
        let road = road.map_or(floor, |layer| layer.top).min(floor);
        match base {
            Base::Bottom => lowest,
            Base::Floor => road,
            Base::FloorOrWall => road.min(wall),
        }
    }

    /// The highest layer of roads and walls, schematics included.
    pub fn roads_to(&self) -> i32 {
        let stacks = [Cover::Wall, Cover::Road].map(|cover| &self.stacks[cover as usize]);
        let tops = stacks.map(|stack| stack.iter().rev().nth(1).map(|layer| layer.top));
        let laid = self.laid.as_ref().and_then(Laid::roads_to);
        let highest = tops.into_iter().chain([laid]).flatten().max();
        highest.unwrap_or(self.levels.floor)
    }

    /// Where its layers lie.
    pub const fn levels(&self) -> Levels {
        self.levels
    }

    /// The sign of a claimed plot, facing north; `None` if plots have none.
    pub const fn sign(&self) -> Option<StateId> {
        self.sign
    }

    /// Where the sign of the plot with this id hangs: on the outside of its north wall, at the
    /// west end.
    pub const fn sign_place(&self, id: PlotId) -> BlockPos {
        let [x, z] = self.grid.plot(id).min;
        BlockPos::new(
            x.saturating_sub(1),
            self.levels.floor + 1,
            z.saturating_sub(2),
        )
    }

    /// How its cells lie. It fills the world, whatever ids the area allows.
    pub const fn grid(&self) -> &Grid {
        &self.grid
    }

    /// The biome everywhere in it.
    pub const fn biome(&self) -> BiomeId {
        self.biome
    }

    /// The lowest and the highest layer that is generated. A world has to have both.
    pub const fn heights(&self) -> [i32; 2] {
        self.heights
    }

    /// What a column belongs to as long as no plots are joined.
    pub const fn cover(&self, x: i32, z: i32) -> Cover {
        let (x, z) = (self.grid.from_plot(0, x), self.grid.from_plot(1, z));
        Cover::of(if x > z { x } else { z })
    }

    pub(super) const fn air(&self) -> StateId {
        self.air
    }

    /// All mixtures the server picks from.
    pub(super) fn mixes(&self) -> Vec<&Mix> {
        let layers = self.stacks.iter().flatten();
        layers
            .filter_map(|layer| layer.blocks.mix.as_deref())
            .collect()
    }

    /// What a kind of columns consists of without schematics, each up to a height: always the same
    /// state, or a mixture.
    pub(super) fn layers(
        &self,
        cover: Cover,
    ) -> impl Iterator<Item = (i32, Option<StateId>, Option<&Mix>)> {
        self.stacks[cover as usize].iter().map(|layer| {
            let Blocks { pattern, mix } = &layer.blocks;
            (layer.top, pattern.only_state(), mix.as_deref())
        })
    }

    /// The columns of a chunk that have a schematic.
    pub(super) fn designed(&self, chunk: ChunkPos) -> BlockSet {
        let laid = self.laid.as_ref();
        laid.map_or(BlockSet::EMPTY, |laid| laid.columns(chunk))
    }

    /// The height from which on a schematic takes a column, up to the sky.
    pub(super) fn design_from(&self, at: BlockPos) -> Option<i32> {
        self.laid.as_ref()?.lowest_at(at)
    }

    /// The height of the highest block of a column that is not air.
    pub fn surface(&self, x: i32, z: i32) -> i32 {
        if let Some(laid) = &self.laid {
            let place = BlockPos::new(x, 0, z);
            let own = columns(|at| at == place.index().get() % LAYER);
            let designed = laid.columns(place.section().chunk());
            if let Some([low, high]) = laid.heights().filter(|_| designed.contains(place.index())) {
                for y in (low >> 4..=high >> 4).rev() {
                    let at = SectionPos::new(x >> 4, y, z >> 4);
                    let mut new = SectionContent::keep(y);
                    let mut set = layers(at, low, high);
                    set.intersect(&own);
                    laid.lay(at, &set, &mut new);
                    let is_block = |state| state != StateId::KEEP && state != self.air;
                    set.intersect(&new.blocks.blocks_where(is_block));
                    if let Some(top) = set.iter().last() {
                        return at.block(top).y;
                    }
                }
                return low - 1;
            }
        }
        let stack = &self.stacks[self.cover(x, z) as usize];
        // The last one is the air above.
        let layer = stack.iter().rev().nth(1);
        layer.map_or(self.heights[0], |layer| layer.top)
    }

    /// The untouched block at a place. For few of them; [`Self::fill`] is for many.
    pub fn state(&self, at: BlockPos) -> StateId {
        let mut set = BlockSet::EMPTY;
        set.insert(at.index());
        let mut new = SectionContent::keep(at.section().y);
        self.fill(at.section(), &set, &mut new);
        new.blocks.get(at.index())
    }

    /// Puts the untouched blocks of `set` into `new`, also air. Biomes stay as they are.
    pub fn fill(&self, at: SectionPos, set: &BlockSet, new: &mut SectionContent) {
        for (cover, mut part) in Cover::ALL.into_iter().zip(self.columns(at.chunk())) {
            part.intersect(set);
            self.fill_as(cover, at, &part, new);
        }
    }

    /// The same with all of these columns as if they belonged to one kind, wherever they lie: a
    /// road between joined plots is plot, and at its ends there is wall.
    pub fn fill_as(&self, cover: Cover, at: SectionPos, set: &BlockSet, new: &mut SectionContent) {
        if set.is_empty() {
            return;
        }
        let bounds = at.bounds();
        let (mut low, high) = (bounds.min().y, bounds.max().y);
        for layer in &self.stacks[cover as usize] {
            if layer.top < low {
                continue;
            }
            let top = layer.top.min(high);
            let mut part = rows(low, top);
            part.intersect(set);
            if !part.is_empty() {
                layer.blocks.pattern.fill(at, &Nowhere, &part, new);
            }
            if top == high {
                break;
            }
            low = top + 1;
        }
        if let Some(laid) = &self.laid {
            // Where the ground counts as something else than it is, no schematic fits.
            let mut own = laid.columns(at.chunk());
            own.intersect(&self.columns(at.chunk())[cover as usize]);
            own.intersect(set);
            laid.lay(at, &own, new);
        }
    }

    /// Puts a wall into these columns, up to its top and nothing above.
    pub fn fill_wall(
        &self,
        is_claimed: bool,
        at: SectionPos,
        set: &BlockSet,
        new: &mut SectionContent,
    ) {
        let mut body = layers(at, i32::MIN, self.levels.wall);
        body.intersect(set);
        self.fill_as(Cover::Wall, at, &body, new);
        self.fill_top(is_claimed, at, set, new);
    }

    /// Puts the top of the wall into these columns.
    pub fn fill_top(
        &self,
        is_claimed: bool,
        at: SectionPos,
        set: &BlockSet,
        new: &mut SectionContent,
    ) {
        let height = self.levels.wall + 1;
        let mut top = layers(at, height, height);
        top.intersect(set);
        if top.is_empty() {
            return;
        }
        if let Some(laid) = &self.laid {
            if is_claimed && self.has_tops {
                new.block_entities
                    .retain(|entity| !top.contains(entity.block));
            } else {
                let mut own = laid.columns(at.chunk());
                own.intersect(&self.columns(at.chunk())[Cover::Wall as usize]);
                own.intersect(&top);
                laid.lay(at, &own, new);
                top.subtract(&own);
            }
        }
        if !top.is_empty() {
            self.tops[usize::from(is_claimed)].fill(at, &Nowhere, &top, new);
        }
    }

    /// Whether new chunks need [`contents`](Self::contents) or [`beings`](Self::beings).
    pub fn has_contents(&self) -> bool {
        self.laid.as_ref().is_some_and(Laid::has_contents)
    }

    /// Whether there are ever [`beings`](Self::beings).
    pub fn has_beings(&self) -> bool {
        self.laid.as_ref().is_some_and(Laid::has_beings)
    }

    /// The blocks with data of a chunk, which [`write`](Self::write) leaves out. Nothing else is in
    /// these sections.
    pub fn contents(&self, chunk: ChunkPos) -> Vec<SectionContent> {
        let mut contents = Vec::new();
        self.each_laid(chunk, |_, new| {
            if new.block_entities.is_empty() {
                return;
            }
            let mut only = SectionContent::keep(new.y);
            for entity in std::mem::take(&mut new.block_entities) {
                only.blocks.set(entity.block, new.blocks.get(entity.block));
                only.block_entities.push(entity);
            }
            contents.push(only);
        });
        contents
    }

    /// The beings of schematics that stand in blocks for which `is_in` says so, near a part of the
    /// world. They are the same ones each time.
    pub fn beings(&self, near: &Plan, is_in: impl Fn(BlockPos) -> bool) -> Vec<Entity> {
        let laid = self.laid.as_ref();
        laid.map_or_else(Vec::new, |laid| laid.beings(near, is_in))
    }

    /// Hands over each section of a chunk with what schematics put there.
    fn each_laid(&self, chunk: ChunkPos, mut with: impl FnMut(SectionPos, &mut SectionContent)) {
        let Some(laid) = &self.laid else { return };
        let own = laid.columns(chunk);
        let Some([low, high]) = laid.heights().filter(|_| !own.is_empty()) else {
            return;
        };
        // Up to where the blocks of the settings may lie, which go.
        let tops = self
            .stacks
            .iter()
            .filter_map(|stack| stack.iter().rev().nth(1));
        let high = tops.fold(high, |high, layer| high.max(layer.top));
        let mut new = SectionContent::keep(0);
        for y in low >> 4..=high >> 4 {
            let at = chunk.section(y);
            let mut set = layers(at, low, high);
            set.intersect(&own);
            new.reset(y);
            laid.lay(at, &set, &mut new);
            with(at, &mut new);
        }
    }

    /// Writes a chunk that is all air so far: states with x first, then z, then y from `lowest`
    /// on. The same blocks as [`fill`](Self::fill), but faster, and air for those with data.
    /// Requests no memory unless there are mixtures or schematics.
    pub fn write(&self, chunk: ChunkPos, lowest: i32, blocks: &mut [u32]) {
        let covers = self.covers(chunk);
        let layers = blocks.as_chunks_mut::<LAYER>().0;
        let mut mixed = None;
        for band in &self.bands {
            let place = |y: i32| usize::try_from(i64::from(y) - i64::from(lowest)).unwrap_or(0);
            let (from, to) = (place(band.low), place(band.high.saturating_add(1)));
            let to = to.min(layers.len());
            let Some(layers) = layers.get_mut(from..to) else {
                continue;
            };
            if let Some(states) = band.states {
                let layer = covers.map(|cover| states[cover as usize]);
                layers.fill(layer);
            } else {
                let new = mixed.get_or_insert_with(|| SectionContent::keep(0));
                self.write_mixed(chunk, lowest.max(band.low), layers, new);
            }
        }
        self.each_laid(chunk, |at, new| {
            for entity in &new.block_entities {
                new.blocks.set(entity.block, self.air);
            }
            let palette = new.blocks.palette();
            let indices = new.blocks.indices().filter(|_| palette.len() > 1);
            let height = |y: usize| at.bounds().min().y + i32::try_from(y).unwrap_or(0);
            for y in 0..16 {
                let place = i64::from(height(y)) - i64::from(lowest);
                let layer = usize::try_from(place).ok();
                let Some(layer) = layer.and_then(|place| layers.get_mut(place)) else {
                    continue;
                };
                for (at, block) in layer.iter_mut().enumerate() {
                    let index = indices.map_or(0, |indices| indices[y * LAYER + at]);
                    let state = palette[usize::from(index)];
                    if state != StateId::KEEP {
                        *block = state.get().into();
                    }
                }
            }
        });
    }

    /// Writes layers from the height `low` on, section by section.
    fn write_mixed(
        &self,
        chunk: ChunkPos,
        mut low: i32,
        mut layers: &mut [[u32; LAYER]],
        new: &mut SectionContent,
    ) {
        while !layers.is_empty() {
            let first = layer_in_section(low);
            let count = (16 - first).min(layers.len());
            let (part, rest) = layers.split_at_mut(count);
            let set = BlockSet::from_rows(first * LAYER..(first + count) * LAYER);
            new.reset(low >> 4);
            self.fill(chunk.section(low >> 4), &set, new);
            let palette = new.blocks.palette();
            match new.blocks.indices().filter(|_| palette.len() > 1) {
                Some(indices) => {
                    let indices = &indices.as_chunks::<LAYER>().0[first..];
                    for (layer, indices) in part.iter_mut().zip(indices) {
                        for (block, &index) in layer.iter_mut().zip(indices) {
                            *block = palette[usize::from(index)].get().into();
                        }
                    }
                }
                None => part.as_flattened_mut().fill(palette[0].get().into()),
            }
            low = low.saturating_add(16 - low.rem_euclid(16));
            layers = rest;
        }
    }

    /// The blocks of `set` that are filling below the floor of a plot, in columns without a
    /// schematic. Those are where [`Terrain::Ore`] keeps ores.
    pub(crate) fn filling(&self, at: SectionPos, set: &BlockSet) -> BlockSet {
        let mut filling = layers(at, self.levels.lowest, self.levels.floor - 1);
        filling.intersect(set);
        if let Some(laid) = self.laid.as_ref().filter(|_| !filling.is_empty()) {
            let mut own = laid.columns(at.chunk());
            own.intersect(&self.columns(at.chunk())[Cover::Plot as usize]);
            filling.subtract(&own);
        }
        filling
    }

    /// Puts what the settings say into a chunk the generator of the world has made, in the order of
    /// [`write`](Self::write). What stays of it `terrain` decides. Doing it twice changes nothing more.
    pub fn settle(
        &self,
        chunk: ChunkPos,
        lowest: i32,
        (terrain, ores): (Terrain, &StateSet),
        blocks: &mut [u32],
    ) {
        if self.is_wild(chunk, terrain) {
            return;
        }
        let mut own = vec![u32::from(self.air.get()); blocks.len()];
        self.write(chunk, lowest, &mut own);
        let covers = self.covers(chunk);
        let designed = self.laid.as_ref().map(|laid| laid.columns(chunk));
        let stays = |column: usize| match terrain {
            Terrain::Road => covers[column] == Cover::Plot,
            Terrain::Ore => {
                let at = BlockIndex::at(
                    i32::try_from(column % 16).unwrap_or(0),
                    0,
                    i32::try_from(column / 16).unwrap_or(0),
                );
                covers[column] == Cover::Plot
                    && !designed
                        .as_ref()
                        .is_some_and(|designed| designed.contains(at))
            }
            _ => false,
        };
        let stays: [bool; LAYER] = array::from_fn(stays);
        let is_ore = |state: u32| StateId::new(state).is_some_and(|state| ores.contains(state));
        let heights = lowest..;
        let layers = blocks.as_chunks_mut::<LAYER>().0.iter_mut();
        for ((y, layer), own) in heights.zip(layers).zip(own.as_chunks::<LAYER>().0) {
            let has_ores = (self.levels.lowest..self.levels.floor).contains(&y);
            for ((block, own), stays) in layer.iter_mut().zip(own).zip(stays) {
                let stays = stays && (terrain == Terrain::Road || (has_ores && is_ore(*block)));
                if !stays {
                    *block = *own;
                }
            }
        }
    }

    /// Whether [`settle`](Self::settle) leaves a chunk as the generator of the world has made it.
    pub fn is_wild(&self, chunk: ChunkPos, terrain: Terrain) -> bool {
        match terrain {
            Terrain::All | Terrain::Kept => true,
            Terrain::Road => self.covers(chunk).iter().all(|it| *it == Cover::Plot),
            Terrain::None | Terrain::Ore => false,
        }
    }

    /// Gives a chunk the generator of the world has made the biome of the settings, where that belongs.
    /// `biomes` has one for each cube of four blocks, x first, then z, from the bottom to the top.
    pub fn settle_biomes(&self, chunk: ChunkPos, terrain: Terrain, biomes: &mut [u32]) {
        let own = self.own_cells(chunk, terrain);
        for layer in biomes.as_chunks_mut::<CELLS>().0 {
            for (biome, _) in layer.iter_mut().zip(own).filter(|(_, is_own)| *is_own) {
                *biome = self.biome.get().into();
            }
        }
    }

    /// The columns of a chunk that have the biome of the settings beside a landscape, before plots are
    /// joined, as blocks of any of its sections.
    pub(crate) fn own_biomes(&self, chunk: ChunkPos, terrain: Terrain) -> BlockSet {
        let own = self.own_cells(chunk, terrain);
        columns(|at| own[at / 64 * 4 + at % 16 / 4])
    }

    /// The same by squares of four blocks, x first: new chunks can have only one biome in each. A plot
    /// with a landscape keeps those it has a part of.
    fn own_cells(&self, chunk: ChunkPos, terrain: Terrain) -> [bool; CELLS] {
        match terrain {
            Terrain::All | Terrain::Kept => [false; CELLS],
            Terrain::None | Terrain::Ore => [true; CELLS],
            Terrain::Road => {
                let mut own = [true; CELLS];
                for (at, cover) in self.covers(chunk).into_iter().enumerate() {
                    own[at / 64 * 4 + at % 16 / 4] &= cover != Cover::Plot;
                }
                own
            }
        }
    }

    /// What the columns of a chunk belong to, x first.
    fn covers(&self, chunk: ChunkPos) -> [Cover; LAYER] {
        let axis = |number: usize, section: i32| -> [i32; 16] {
            let mut at = section.wrapping_mul(16);
            array::from_fn(|_| {
                let from_plot = self.grid.from_plot(number, at);
                at = at.wrapping_add(1);
                from_plot
            })
        };
        let (xs, zs) = (axis(0, chunk.x), axis(1, chunk.z));
        array::from_fn(|at| Cover::of(xs[at % 16].max(zs[at / 16])))
    }

    /// The columns of each [`Cover`] in a chunk, as blocks of any of its sections.
    fn columns(&self, chunk: ChunkPos) -> [BlockSet; 3] {
        let covers = self.covers(chunk);
        Cover::ALL.map(|cover| columns(|at| covers[at] == cover))
    }
}

/// The blocks that count as ores for [`Terrain::Ore`].
pub fn ores(states: &StateTable) -> StateSet {
    let mut ores = StateSet::default();
    let is_ore = |block: &Block| {
        let name = block.name();
        name.ends_with("_ore") || name.ends_with(":ancient_debris")
    };
    for state in states.states() {
        if states.block_of(state).is_some_and(is_ore) {
            ores.insert(state);
        }
    }
    ores
}

/// Whole columns of a section: those of the numbers, x first, for which `is_in` says so.
pub(crate) fn columns(is_in: impl Fn(usize) -> bool) -> BlockSet {
    let layer: [u64; LAYER / 64] = array::from_fn(|word| {
        let numbers = (word * 64..(word + 1) * 64).rev();
        numbers.fold(0, |bits, at| bits << 1 | u64::from(is_in(at)))
    });
    BlockSet::from_words(array::from_fn(|word| layer[word % layer.len()]))
}

/// The layers of a section from one height of the world to another, both included.
pub(crate) fn layers(at: SectionPos, low: i32, high: i32) -> BlockSet {
    let bounds = at.bounds();
    let (low, high) = (low.max(bounds.min().y), high.min(bounds.max().y));
    if low > high {
        BlockSet::EMPTY
    } else {
        rows(low, high)
    }
}

/// The state of a sign that looks north.
fn sign(text: &str, tables: &Tables) -> Result<StateId, BlankError> {
    let states = &tables.states;
    let wrong = || BlankError::Blocks {
        key: "plot.sign-material",
        from: text.to_owned(),
    };
    let state = states.parse(text).map_err(|_| wrong())?;
    let block = states.block_of(state).ok_or_else(wrong)?;
    if !block.name().ends_with("_sign") {
        return Err(wrong());
    }
    // One on the wall and one on a post.
    let turned = [("facing", "north"), ("rotation", "8")];
    let mut turned = turned
        .into_iter()
        .filter_map(|(property, value)| states_with(block, state, property, value));
    Ok(turned.next().unwrap_or(state))
}

fn states_with(block: &Block, state: StateId, property: &str, value: &str) -> Option<StateId> {
    block.with(state, block.property(property)?, value)
}

/// The blocks of a section from one height to another, both in it.
fn rows(low: i32, high: i32) -> BlockSet {
    BlockSet::from_rows(layer_in_section(low) * LAYER..(layer_in_section(high) + 1) * LAYER)
}

/// Which of the 16 layers of its section a height is.
const fn layer_in_section(y: i32) -> usize {
    BlockIndex::at(0, y, 0).get() / LAYER
}

fn bands(stacks: &[Vec<Layer>; 3], low: i32) -> Vec<Band> {
    let mut tops: Vec<i32> = stacks.iter().flatten().map(|layer| layer.top).collect();
    tops.sort_unstable();
    tops.dedup();
    let mut low = low;
    let mut bands = Vec::new();
    // The highest one is the air above all.
    tops.pop();
    for high in tops {
        if high < low {
            continue;
        }
        let states = stacks.each_ref().map(|stack| {
            let layer = stack.iter().find(|layer| layer.top >= high);
            layer.and_then(|layer| layer.blocks.pattern.only_state())
        });
        let states = match states {
            [Some(plot), Some(wall), Some(road)] => {
                Some([plot, wall, road].map(|state: StateId| state.get().into()))
            }
            _ => None,
        };
        bands.push(Band { low, high, states });
        low = high + 1;
    }
    bands
}

/// A number from a name that is the same in every version (FNV-1a).
pub(super) fn seed(name: &str) -> u64 {
    let start = 0xcbf2_9ce4_8422_2325;
    name.bytes().fold(start, |seed, byte| {
        (seed ^ u64::from(byte.to_ascii_lowercase())).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use souledit_core::common::biome::BiomeTable;
    use souledit_core::common::state::{DataVersion, Fact, StateInfo, StateTableBuilder};
    use soulkit::testing::Rng;

    use super::*;

    /// Blocks for the ground, and some for players to build with.
    pub(crate) fn tables() -> Tables {
        tables_of(DataVersion(4000))
    }

    /// The same as another version of the game had them.
    pub(crate) fn tables_of(version: DataVersion) -> Tables {
        let mut states = StateTableBuilder::new(version);
        let names = [
            "air",
            "bedrock",
            "stone",
            "grass_block",
            "stone_slab",
            "quartz_block",
            "andesite",
            "sandstone_slab",
            "oak_wall_sign",
            "coal_ore",
        ];
        for (number, name) in (0..).zip(names) {
            let name = format!("minecraft:{name}");
            let state = StateId::new(number).unwrap();
            let facts = [(0, Fact::Air), (8, Fact::BlockEntity)];
            let facts = facts.iter().filter(|fact| fact.0 == number);
            let info = StateInfo {
                text: name.clone(),
                facts: facts.map(|fact| fact.1).collect(),
                map_color: None,
                light: 0,
                opacity: 0,
            };
            states.add_block(&name, state, state, vec![info]).unwrap();
        }
        Tables {
            states: Arc::new(states.finish().unwrap()),
            biomes: Arc::new(BiomeTable::new(["minecraft:plains", "minecraft:forest"])),
            entity_types: Arc::new([]),
            placeable: Arc::default(),
        }
    }

    /// The name of a block, as `fill` gives it.
    fn block(blank: &Blank, tables: &Tables, at: [i32; 3]) -> String {
        let at = BlockPos::new(at[0], at[1], at[2]);
        let mut new = SectionContent::keep(0);
        blank.fill(at.section(), &BlockSet::FULL, &mut new);
        let text = tables.states.text(new.blocks.get(at.index())).to_string();
        text.trim_start_matches("minecraft:").to_owned()
    }

    #[test]
    fn the_defaults_look_as_observed() {
        let tables = tables();
        let blank = Blank::new("plotworld", &AreaSettings::default(), &tables).unwrap();
        let column =
            |x, z| [-65, -64, -63, 61, 62, 63, 64].map(|y| block(&blank, &tables, [x, y, z]));
        let plot = [
            "air",
            "bedrock",
            "stone",
            "stone",
            "grass_block",
            "air",
            "air",
        ];
        let wall = [
            "air",
            "bedrock",
            "stone",
            "stone",
            "stone",
            "stone_slab",
            "air",
        ];
        let road = [
            "air",
            "bedrock",
            "quartz_block",
            "quartz_block",
            "quartz_block",
            "air",
            "air",
        ];
        for (x, z, expected, surface) in [
            (4, 4, &plot, 62),
            (45, 4, &plot, 62),
            (-4, -4, &plot, 62),
            (3, 3, &wall, 63),
            (46, 20, &wall, 63),
            (-3, 20, &wall, 63),
            (0, 20, &road, 62),
            (47, 47, &road, 62),
        ] {
            assert_eq!(column(x, z), *expected, "{x} {z}");
            assert_eq!(blank.surface(x, z), surface);
        }
        assert_eq!(tables.biomes.name(blank.biome()), Some("minecraft:forest"));
    }

    #[test]
    fn a_new_chunk_is_what_clearing_gives_back() {
        let tables = tables();
        let mut random = Rng::new(116);
        for round in 0..60 {
            let mut settings = AreaSettings::default();
            let mut below = |end: u32| random.below(end);
            settings.plot.size = 1 + below(50);
            settings.road.width = below(9);
            settings.plot.height = -60 + below(70).cast_signed();
            settings.wall.height = -60 + below(70).cast_signed();
            settings.road.height = -60 + below(70).cast_signed();
            settings.wall.place_top_block = below(2) == 0;
            settings.plot.bedrock = below(2) == 0;
            if below(3) != 0 {
                "stone:70,andesite:30".clone_into(&mut settings.plot.filling);
            }
            if below(3) == 0 {
                "andesite,stone_slab".clone_into(&mut settings.road.block);
            }
            let blank = Blank::new("a", &settings, &tables).unwrap();
            let chunk = ChunkPos::new(
                below(2000).cast_signed() - 1000,
                below(2000).cast_signed() - 1000,
            );
            // The array begins below the ground or, once, in the middle of it.
            let lowest = if round == 0 { -40 } else { -80 };
            let mut blocks = vec![0; 112 * LAYER];
            blank.write(chunk, lowest, &mut blocks);
            for (part, y) in blocks.chunks(16 * LAYER).zip(0..) {
                // A section of the array is one of the world only if it begins like one.
                let mut new = [0, 1].map(|_| SectionContent::keep(0));
                let first = lowest + y * 16;
                for (new, height) in new.iter_mut().zip([first >> 4, (first >> 4) + 1]) {
                    blank.fill(chunk.section(height), &BlockSet::FULL, new);
                }
                for (at, &state) in part.iter().enumerate() {
                    let height = first + i32::try_from(at / LAYER).unwrap();
                    let from = &new[usize::try_from((height >> 4) - (first >> 4)).unwrap()];
                    let index = BlockIndex::at(0, height, 0).get() + at % LAYER;
                    let expected = from.blocks.get(BlockIndex::new(index).unwrap());
                    assert_eq!(
                        state,
                        u32::from(expected.get()),
                        "round {round}, {at} at {height}"
                    );
                }
            }
        }
    }

    #[test]
    fn columns_can_count_as_something_else() {
        let tables = tables();
        let blank = Blank::new("a", &AreaSettings::default(), &tables).unwrap();
        let road = BlockPos::new(0, 62, 20);
        let mut new = SectionContent::keep(3);
        blank.fill_as(Cover::Plot, road.section(), &BlockSet::FULL, &mut new);
        assert_eq!(new.blocks.get(road.index()).get(), 3);
    }

    #[test]
    fn mixtures_have_their_shares_wherever_they_are_written() {
        let tables = tables();
        let share = |text: &str| {
            let mut settings = AreaSettings::default();
            text.clone_into(&mut settings.plot.filling);
            settings.plot.size = 1000;
            let blank = Blank::new("a", &settings, &tables).unwrap();
            let mut new = SectionContent::keep(0);
            blank.fill(SectionPos::new(5, 0, 5), &BlockSet::FULL, &mut new);
            let andesite = tables.states.parse("andesite").unwrap();
            new.blocks.blocks_of(andesite).count() * 100 / 4096
        };
        for (text, expected) in [
            ("stone,minecraft:andesite", 50),
            ("stone:30, minecraft:andesite:10", 25),
            ("75%stone,25%andesite", 25),
            ("andesite:7", 100),
        ] {
            assert!(
                share(text).abs_diff(expected) < 4,
                "{text}: {}",
                share(text)
            );
        }
    }

    #[test]
    fn mistakes_name_their_setting() {
        let tables = tables();
        let error = |change: fn(&mut AreaSettings)| {
            let mut settings = AreaSettings::default();
            change(&mut settings);
            Blank::new("a", &settings, &tables).unwrap_err()
        };
        for (text, from) in [
            ("stone:50, stnoe:50", "stnoe:50"),
            ("stone,", ""),
            ("#existing", "#existing"),
            ("hand", "hand"),
            ("stone,^andesite", "^andesite"),
        ] {
            let mut settings = AreaSettings::default();
            text.clone_into(&mut settings.wall.block);
            let from = from.to_owned();
            let key = "wall.block";
            let found = Blank::new("a", &settings, &tables).unwrap_err();
            assert_eq!(found, BlankError::Blocks { key, from }, "{text}");
        }
        let found = error(|settings| settings.wall.height = 319);
        let (key, min, max) = ("wall.height", -63, 318);
        assert_eq!(found, BlankError::Height { key, min, max });
        let found = error(|settings| "nowhere".clone_into(&mut settings.plot.biome));
        assert_eq!(found, BlankError::Biome("nowhere".to_owned()));
    }
}
