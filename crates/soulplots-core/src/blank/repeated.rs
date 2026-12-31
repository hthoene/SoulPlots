//! The ground as a pattern the server itself repeats, for worlds whose chunks need no plugin
//! (`docs/plugins-worlds.md` of Soulshale, "Repeat a pattern"): one cell of the grid, column by column.

use std::collections::HashMap;

use serde::Serialize;
use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::common::state::{StateId, StateTable};
use souledit_core::common::tables::Tables;
use souledit_core::op::Reach;
use souledit_core::pattern::Pattern;
use souledit_core::world::OldWorld;
use soulkit::message::Message;
use soulkit::pos::{BlockPos, ChunkPos, SectionPos};

use super::{Blank, Cover};
use crate::grid::PlotId;

/// The most blocks of a cell along x and z.
const MOST_BLOCKS: i32 = 1024;
/// The most different columns.
const MOST_COLUMNS: usize = 1 << 16;
/// The most bytes of a description.
const MOST_BYTES: usize = 1 << 20;
/// The most all weights of a mixture make together, and what shares are turned into.
const MOST_WEIGHT: f64 = 1_000_000.0;
const WEIGHTS: f64 = 900_000.0;

/// Who picks the block of a mixture at a place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mixing {
    /// SoulEdit's engine, as the generator of the native build always has.
    #[default]
    Engine,
    /// The server, in a world of a repeated pattern.
    Server,
}

/// Why the ground cannot be described.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unrepeatable {
    /// A plot and its road are too wide together.
    Wide,
    /// The schematics have too many different columns.
    Large,
}

impl Unrepeatable {
    /// The reason for people.
    pub fn message(self) -> Message {
        match self {
            Self::Wide => Message::new("setup.pattern-wide").arg(MOST_BLOCKS),
            Self::Large => Message::new("setup.pattern-large"),
        }
    }
}

/// Blocks of which a number computed from the place picks one, with the formula the server
/// documents for its patterns.
#[derive(Debug)]
pub(super) struct Mix {
    seed: i64,
    /// Each state with its own weight.
    blocks: Vec<(StateId, u32)>,
}

impl Mix {
    /// From states and their shares, which are above 0.
    pub fn new(seed: u64, shares: &[(StateId, f64)]) -> Self {
        let whole: f64 = shares.iter().map(|&(_, share)| share).sum();
        let is_exact = whole <= MOST_WEIGHT && shares.iter().all(|(_, share)| share.fract() == 0.0);
        let scale = if is_exact { 1.0 } else { WEIGHTS / whole };
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "at most a million"
        )]
        let weight = |share: f64| (share * scale).round().max(1.0) as u32;
        Self {
            seed: seed.cast_signed(),
            blocks: shares
                .iter()
                .map(|&(state, s)| (state, weight(s)))
                .collect(),
        }
    }

    fn total(&self) -> u64 {
        self.blocks
            .iter()
            .map(|&(_, weight)| u64::from(weight))
            .sum()
    }

    /// The hash of a column. All blocks of it share this part.
    fn column(&self, x: i32, z: i32) -> u64 {
        let seed = scramble(self.seed.cast_unsigned());
        scramble(scramble(seed ^ wide(x)) ^ wide(z))
    }

    fn pick(&self, column: u64, y: i32, total: u64) -> StateId {
        let mut place = ((scramble(column ^ wide(y)) >> 32) * total) >> 32;
        for &(state, weight) in &self.blocks {
            match place.checked_sub(weight.into()) {
                Some(left) => place = left,
                None => return state,
            }
        }
        StateId::KEEP
    }
}

const fn scramble(value: u64) -> u64 {
    let value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// A coordinate with its sign.
fn wide(at: i32) -> u64 {
    i64::from(at).cast_unsigned()
}

#[cfg(test)]
impl Mix {
    /// The block at a place.
    pub fn at(&self, at: BlockPos) -> StateId {
        self.pick(self.column(at.x, at.z), at.y, self.total())
    }
}

impl Pattern for Mix {
    fn reach(&self) -> Reach {
        Reach::NONE
    }

    fn fill(&self, at: SectionPos, _: &dyn OldWorld, set: &BlockSet, new: &mut SectionContent) {
        let total = self.total();
        let mut columns = [None; 256];
        for block in set.iter() {
            let place = at.block(block);
            let number = block.get() % 256;
            let column = *columns[number].get_or_insert_with(|| self.column(place.x, place.z));
            new.blocks.set(block, self.pick(column, place.y, total));
        }
    }
}

/// What the server reads.
#[derive(Serialize)]
struct Description {
    size: [i32; 2],
    offset: [i32; 2],
    columns: Vec<Column>,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Column {
    biome: String,
    layers: Vec<Part>,
}

#[derive(Serialize)]
struct Part {
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mix: Option<Vec<(String, u32)>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<i64>,
    height: u32,
}

#[derive(PartialEq, Serialize)]
struct Row {
    repeat: u32,
    /// How many blocks have which column.
    columns: Vec<(u32, usize)>,
}

/// One block of a column: always the same one, or the mixture with this number.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Fill {
    Block(StateId),
    Mix(usize),
}

impl Blank {
    /// One cell as JSON for the server's generator `pattern`, in a world with this lowest layer. The
    /// ground must have been made with [`Mixing::Server`].
    pub fn describe(&self, lowest: i32, tables: &Tables) -> Result<String, Unrepeatable> {
        let size = self.grid().cell();
        if size.iter().any(|&blocks| blocks > MOST_BLOCKS) {
            return Err(Unrepeatable::Wide);
        }
        let first = self.grid().plot(PlotId::new(1, 1)).min;
        let mixes = self.mixes();
        let mut known: HashMap<Vec<(Fill, u32)>, usize> = HashMap::new();
        // Those without a schematic are all alike.
        let mut plain = [None; Cover::ALL.len()];
        let mut cell = vec![0; area(size)];
        let last = [first[0] + size[0] - 1, first[1] + size[1] - 1];
        // From chunk to chunk, so that never more than one lies here block by block.
        for z in first[1] >> 4..=last[1] >> 4 {
            for x in first[0] >> 4..=last[0] >> 4 {
                let chunk = ChunkPos::new(x, z);
                let designed = self.designed(chunk);
                let blocks = (!designed.is_empty()).then(|| self.blocks(chunk));
                for block in BlockSet::from_rows(0..256).iter() {
                    let place = chunk.section(0).block(block);
                    let within = [place.x - first[0], place.z - first[1]];
                    if (0..2).any(|axis| !(0..size[axis]).contains(&within[axis])) {
                        continue;
                    }
                    let cover = self.cover(place.x, place.z);
                    let blocks = blocks.as_ref().filter(|_| designed.contains(block));
                    let alike = &mut plain[cover as usize];
                    let number = match (*alike, blocks) {
                        (Some(number), None) => number,
                        _ => {
                            let along = block.get() % 256;
                            let own = blocks.map(|blocks| (&blocks[..], along, place));
                            let column = self.column(cover, lowest, own, &mixes);
                            let next = known.len();
                            let number = *known.entry(column).or_insert(next);
                            if blocks.is_none() {
                                *alike = Some(number);
                            }
                            number
                        }
                    };
                    if number >= MOST_COLUMNS {
                        return Err(Unrepeatable::Large);
                    }
                    cell[area([size[0], within[1]]) + area([within[0], 1])] = number;
                }
            }
        }
        let mut columns: Vec<_> = known.into_iter().collect();
        columns.sort_unstable_by_key(|&(_, number)| number);
        let biome = tables.biomes.name(self.biome()).unwrap_or_default();
        let columns = columns.into_iter().map(|(layers, _)| Column {
            biome: biome.to_owned(),
            layers: parts(&layers, &mixes, &tables.states),
        });
        let description = Description {
            size,
            offset: first,
            columns: columns.collect(),
            rows: rows(&cell, area([size[0], 1])),
        };
        let text = serde_json::to_string(&description).unwrap_or_default();
        if text.is_empty() || text.len() > MOST_BYTES {
            return Err(Unrepeatable::Large);
        }
        Ok(text)
    }

    /// The states of a chunk from the lowest layer of the ground on.
    fn blocks(&self, chunk: ChunkPos) -> Vec<u32> {
        let [low, high] = self.heights();
        let mut blocks = vec![0; usize::try_from(high - low + 1).unwrap_or(0) * 256];
        self.write(chunk, low, &mut blocks);
        blocks
    }

    /// What a column consists of from the lowest layer of the world up, with the heights of the
    /// parts. The air above is left out. One with a schematic is read from the blocks of its chunk,
    /// where it has this number, and lies at this place.
    fn column(
        &self,
        cover: Cover,
        lowest: i32,
        own: Option<(&[u32], usize, BlockPos)>,
        mixes: &[&Mix],
    ) -> Vec<(Fill, u32)> {
        let [low, high] = self.heights();
        let mut parts: Vec<(Fill, u32)> = Vec::new();
        let mut add = |fill: Fill, height: i32| match (parts.last_mut(), height.cast_unsigned()) {
            _ if height <= 0 => {}
            (Some((last, tall)), height) if *last == fill => *tall += height,
            (_, height) => parts.push((fill, height)),
        };
        let air = Fill::Block(self.air());
        add(air, low - lowest);
        let begins = own.and_then(|(_, _, place)| self.design_from(place));
        let begins = begins.unwrap_or(high + 1).clamp(low, high + 1);
        let mut next = low;
        for (top, state, mix) in self.layers(cover) {
            let end = top.min(begins - 1);
            let mix = mix.and_then(|mix| mixes.iter().position(|&one| std::ptr::eq(one, mix)));
            let fill = mix.map_or(Fill::Block(state.unwrap_or(self.air())), Fill::Mix);
            add(fill, end.saturating_add(1) - next);
            next = next.max(end.saturating_add(1));
        }
        if let Some((blocks, along, _)) = own {
            let layers = blocks.as_chunks::<256>().0;
            for layer in layers.iter().skip(area([begins - low, 1])) {
                add(
                    Fill::Block(StateId::new(layer[along]).unwrap_or(self.air())),
                    1,
                );
            }
        }
        if parts.last().is_some_and(|(fill, _)| *fill == air) {
            parts.pop();
        }
        parts
    }
}

/// The blocks of an area, or 0 if it has none.
fn area([x, z]: [i32; 2]) -> usize {
    usize::try_from(x).unwrap_or(0) * usize::try_from(z).unwrap_or(0)
}

fn parts(layers: &[(Fill, u32)], mixes: &[&Mix], states: &StateTable) -> Vec<Part> {
    let text = |state: StateId| states.text(state).to_string();
    let part = |&(fill, height): &(Fill, u32)| match fill {
        Fill::Block(state) => Part {
            block: Some(text(state)),
            mix: None,
            seed: None,
            height,
        },
        Fill::Mix(number) => {
            let mix = mixes[number];
            let blocks = mix
                .blocks
                .iter()
                .map(|&(state, weight)| (text(state), weight));
            Part {
                block: None,
                mix: Some(blocks.collect()),
                seed: Some(mix.seed),
                height,
            }
        }
    };
    layers.iter().map(part).collect()
}

/// The rows of a cell, equal ones beside each other only once.
fn rows(cell: &[usize], width: usize) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for line in cell.chunks(width) {
        let mut columns: Vec<(u32, usize)> = Vec::new();
        for &column in line {
            match columns.last_mut() {
                Some((count, last)) if *last == column => *count += 1,
                _ => columns.push((1, column)),
            }
        }
        match rows.last_mut() {
            Some(row) if row.columns == columns => row.repeat += 1,
            _ => rows.push(Row { repeat: 1, columns }),
        }
    }
    rows
}
