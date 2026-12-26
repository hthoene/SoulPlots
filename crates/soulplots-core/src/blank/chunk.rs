//! Whether a chunk still is as it was made.

use soulkit::pos::ChunkPos;

use super::Blank;
use crate::grid::Plan;

/// The blocks of a layer and of a section.
const LAYER: usize = 16 * 16;
const SECTION: usize = LAYER * 16;

/// A chunk as the generator makes it. One can be used for many chunks and keeps its memory.
#[derive(Debug, Default)]
pub struct Made {
    /// The lowest section with blocks.
    lowest: i32,
    /// Its states as in [`Blank::write`]. Above and below it is air.
    blocks: Vec<u32>,
    air: u32,
    biome: u32,
}

impl Blank {
    /// Whether chunks here consist of nothing but blocks: schematics put no data and no beings into
    /// this one.
    pub fn is_plain(&self, chunk: ChunkPos) -> bool {
        let low = chunk.section(0).bounds();
        let here = Plan {
            min: [low.min().x, low.min().z],
            max: [low.max().x, low.max().z],
        };
        !self.has_contents()
            || self.contents(chunk).is_empty()
                && self
                    .beings(&here, |at| at.section().chunk() == chunk)
                    .is_empty()
    }

    /// Makes a chunk to compare with.
    pub fn make(&self, chunk: ChunkPos, made: &mut Made) {
        let [low, high] = self.heights().map(|height| height >> 4);
        let sections = usize::try_from(high - low + 1).unwrap_or(0);
        made.lowest = low;
        made.air = self.air().get().into();
        made.biome = self.biome().get().into();
        made.blocks.clear();
        made.blocks.resize(sections * SECTION, made.air);
        self.write(chunk, low * 16, &mut made.blocks);
    }
}

impl Made {
    /// Whether a section has these blocks. `indices` say for each, x first, then z, then y, which
    /// state of the palette it is. No state stands in the palette twice.
    pub fn has_blocks(&self, y: i32, palette: &[u32], indices: &[u16]) -> bool {
        let from = usize::try_from(i64::from(y) - i64::from(self.lowest));
        let from = from.ok().and_then(|section| section.checked_mul(SECTION));
        let made = from.and_then(|from| self.blocks.get(from..from.checked_add(SECTION)?));
        if indices.len() != SECTION {
            return false;
        }
        let number = |state: u32| {
            let found = palette.iter().position(|one| *one == state);
            found.and_then(|at| u16::try_from(at).ok())
        };
        let Some(made) = made else {
            let air = number(self.air);
            return air.is_some_and(|air| indices.iter().all(|index| *index == air));
        };
        // Most layers are like the one below, and so are most blocks and the one before.
        let (mut row, mut last) = ([0; LAYER], None);
        let layers = made.as_chunks::<LAYER>().0.iter();
        layers
            .zip(indices.as_chunks::<LAYER>().0)
            .all(|(layer, found)| {
                if last != Some(layer) {
                    let mut before = None;
                    for (state, index) in layer.iter().zip(&mut row) {
                        if before.is_none_or(|(one, _)| one != *state) {
                            let Some(number) = number(*state) else {
                                return false;
                            };
                            before = Some((*state, number));
                        }
                        *index = before.map_or(0, |(_, number)| number);
                    }
                    last = Some(layer);
                }
                row == *found
            })
    }

    /// Whether these biomes are the one it was made with.
    pub fn has_biomes(&self, biomes: &[u32]) -> bool {
        biomes.iter().all(|biome| *biome == self.biome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blank::ground::tests::tables;
    use crate::settings::AreaSettings;

    #[test]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "a section is small"
    )]
    fn a_single_other_block_or_biome_is_found() {
        let blank = Blank::new("w", &AreaSettings::default(), &tables()).unwrap();
        let mut made = Made::default();
        for chunk in [ChunkPos::new(0, 0), ChunkPos::new(-3, 7)] {
            blank.make(chunk, &mut made);
            for y in -4..20 {
                let mut palette = Vec::new();
                let mut indices = vec![0; SECTION];
                let low = chunk.section(y).bounds().min();
                for (at, index) in indices.iter_mut().enumerate() {
                    let [x, z, up] = [at % 16, at / 16 % 16, at / 256].map(|at| at as i32);
                    let block = soulkit::pos::BlockPos::new(low.x + x, low.y + up, low.z + z);
                    let state = u32::from(blank.state(block).get());
                    let known = palette.iter().position(|one| *one == state);
                    *index = known.unwrap_or_else(|| {
                        palette.push(state);
                        palette.len() - 1
                    }) as u16;
                }
                assert!(made.has_blocks(y, &palette, &indices), "{chunk:?} {y}");
                palette.push(u32::MAX);
                assert!(made.has_blocks(y, &palette, &indices), "nothing uses it");
                for at in [0, 1234, SECTION - 1] {
                    let before = std::mem::replace(&mut indices[at], palette.len() as u16 - 1);
                    assert!(
                        !made.has_blocks(y, &palette, &indices),
                        "{chunk:?} {y} {at}"
                    );
                    indices[at] = before;
                }
                assert!(!made.has_blocks(y, &palette, &[]), "nothing was read");
            }
            let biome = u32::from(blank.biome().get());
            assert!(made.has_biomes(&[biome; 64]));
            assert!(!made.has_biomes(&[biome, biome + 1]));
        }
    }
}
