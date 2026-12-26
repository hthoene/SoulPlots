//! Putting ground from a file on plots, which may be others than those it was on.

use std::collections::{BTreeSet, HashSet};
use std::sync::{Arc, OnceLock};

use souledit_core::common::biome::BiomeId;
use souledit_core::common::section::{BlockEntity, BlockSet, SectionContent};
use souledit_core::common::shared::Failure;
use souledit_core::common::state::StateId;
use souledit_core::engine::RecordError;
use souledit_core::op::{ColumnOperation, EntityOperation, Reach, Within};
use souledit_core::world::{Entity, OldWorld};
use soulkit::pos::{BlockBox, BlockIndex, ChunkPos};

use super::kept::{self, Kept};
use super::repaint::{HEIGHTS, Repaint, inside};
use super::site::{Columns, Scope, Site, around};
use crate::blank::{Blank, Cover, columns, is_from_design};

/// So far from its plot a being can have gone since it was written down.
const FAR: i32 = 16;

/// Writes the ground of a file on plots. Where the file says nothing, the untouched ground returns.
#[derive(Debug)]
pub(super) struct Laying {
    /// Roads, walls and signs around it.
    around: Repaint,
    site: Arc<Site>,
    blank: Arc<Blank>,
    kept: Arc<Kept>,
    /// From the place in the file to this one, in x and z.
    by: [i32; 2],
    chunks: BTreeSet<[i32; 2]>,
    failure: OnceLock<Failure>,
}

impl Laying {
    pub fn new(
        around: Repaint,
        site: Arc<Site>,
        blank: Arc<Blank>,
        kept: Arc<Kept>,
        by: [i32; 2],
    ) -> Self {
        let mut chunks = site.chunks(Scope::Whole);
        let more = around.chunks().unwrap_or_default();
        chunks.extend(more.iter().map(|chunk| [chunk.x, chunk.z]));
        Self {
            around,
            site,
            blank,
            kept,
            by,
            chunks,
            failure: OnceLock::new(),
        }
    }

    /// Puts what the file has for some columns of a chunk into its sections.
    fn lay(&self, at: ChunkPos, set: &BlockSet, new: &mut [SectionContent]) {
        let heights = new.iter().map(|section| section.y);
        let Some((low, high)) = heights.clone().min().zip(heights.max()) else {
            return;
        };
        // Where the first column of the chunk comes from. It can lie anywhere in a chunk there.
        let first = at.section(0).bounds().min();
        let from = first.offset([-self.by[0], 0, -self.by[1]]);
        let (start, shift) = (from.section().chunk(), [from.x & 15, from.z & 15]);
        for step in [[0, 0], [1, 0], [0, 1], [1, 1]] {
            // The columns that come from this chunk.
            let mut part = columns(|column| {
                let own = [column & 15, column >> 4];
                (0..2).all(|axis| i32::from(own[axis] >= to_usize(16 - shift[axis])) == step[axis])
            });
            part.intersect(set);
            if part.is_empty() {
                continue;
            }
            let source = ChunkPos::new(start.x + step[0], start.z + step[1]);
            let read = self.kept.content.each_section(source, low..=high, |old| {
                if let Some(into) = new.iter_mut().find(|section| section.y == old.y) {
                    shift_section(old, shift, &part, into);
                }
            });
            if let Err(error) = read {
                let _ = self.failure.set(Failure::Backup(error.to_string()));
                return;
            }
        }
    }
}

const fn to_usize(small: i32) -> usize {
    small.cast_unsigned() as usize
}

/// Gives blocks of `set` what lies so far to the east and south of them in `old`, in the same chunk
/// or, seen from its other end, in the one before.
fn shift_section(old: &SectionContent, shift: [i32; 2], set: &BlockSet, into: &mut SectionContent) {
    let moved = |block: BlockIndex, [x, z]: [i32; 2]| {
        let at = i32::try_from(block.get()).unwrap_or(0);
        // Only the last four bits of each count.
        BlockIndex::at((at & 15) + x, at >> 8, (at >> 4 & 15) + z)
    };
    let from = |block| moved(block, shift);
    let state = |state| (state != StateId::KEEP).then_some(state);
    into.blocks.fill_from(set, &old.blocks, from, state);
    if let Some(biomes) = &old.biomes
        && biomes.as_uniform() != Some(BiomeId::KEEP)
    {
        let biome = |biome| (biome != BiomeId::KEEP).then_some(biome);
        into.biomes_mut().fill_from(set, biomes, from, biome);
    }
    if !into.block_entities.is_empty() {
        // Those of untouched ground stay only where it stays.
        let is_kept = |e: &BlockEntity| {
            !set.contains(e.block) || old.blocks.get(from(e.block)) == StateId::KEEP
        };
        into.block_entities.retain(is_kept);
    }
    let back = shift.map(|by| 16 - by);
    for entity in &old.block_entities {
        let block = moved(entity.block, back);
        if set.contains(block) {
            into.block_entities.push(BlockEntity {
                block,
                data: entity.data.clone(),
            });
        }
    }
}

impl ColumnOperation for Laying {
    fn bounds(&self) -> BlockBox {
        around(&self.chunks, HEIGHTS[0], HEIGHTS[1])
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let chunks = self.chunks.iter();
        Some(chunks.map(|&[x, z]| ChunkPos::new(x, z)).collect())
    }

    fn reach(&self) -> Reach {
        Reach {
            biomes: true,
            ..self.around.reach()
        }
    }

    fn failure(&self) -> Option<&Failure> {
        self.failure.get().or_else(|| self.around.failure())
    }

    fn compute(&self, at: ChunkPos, old: &dyn OldWorld, new: &mut [SectionContent]) {
        self.around.compute(at, old, new);
        let set = inside(&self.site.columns(at));
        if set.is_empty() {
            return;
        }
        for section in &mut *new {
            let place = at.section(section.y);
            self.blank.fill_as(Cover::Plot, place, &set, section);
            section.biomes_mut().fill_set(&set, self.blank.biome());
        }
        self.lay(at, &set, new);
    }
}

/// Takes beings away where their ground goes, and puts them where it comes to.
#[derive(Debug, Default)]
pub(super) struct Arriving {
    /// Those that go, wherever they are by now: they are written down, and somebody with their data
    /// arrives elsewhere.
    pub leaving: HashSet<u128>,
    /// Those that come.
    pub coming: Vec<Entity>,
    /// What becomes of all others on the plots.
    pub others: Others,
}

/// Beings on plots that are neither written down nor come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Others {
    #[default]
    Stay,
    /// Only those that belong to untouched ground go. A crash can have brought them back.
    DesignGoes,
    Go,
}

/// [`Arriving`] at some plots.
#[derive(Debug)]
pub(super) struct Beings {
    site: Arc<Site>,
    who: Arriving,
    /// Only in these chunks; `None` for all.
    chunks: Option<BTreeSet<[i32; 2]>>,
    found: Vec<Entity>,
}

impl Beings {
    pub const fn new(site: Arc<Site>, who: Arriving, chunks: Option<BTreeSet<[i32; 2]>>) -> Self {
        Self {
            site,
            who,
            chunks,
            found: Vec::new(),
        }
    }

    fn is_in_question(&self, being: &Entity) -> bool {
        let chunk = being.chunk();
        let chunks = self.chunks.as_ref();
        chunks.is_none_or(|chunks| chunks.contains(&[chunk.x, chunk.z]))
    }
}

impl EntityOperation for Beings {
    fn within(&self) -> Within {
        if self.who.leaving.is_empty() && self.who.coming.is_empty() {
            let chunks = self.site.chunks(Scope::Whole);
            return Within::Blocks(around(&chunks, HEIGHTS[0], HEIGHTS[1]));
        }
        Within::Blocks(far_around(&self.site))
    }

    fn found(&mut self, entities: Vec<Entity>) {
        self.found = entities;
    }

    fn removed(&mut self) -> Result<Vec<Entity>, RecordError> {
        let mut came = HashSet::new();
        for being in &self.who.coming {
            came.extend(kept::ids(being)?);
        }
        let is_whole = self.chunks.is_none();
        let mut found = std::mem::take(&mut self.found);
        found.retain(|being| {
            // Those that came in an attempt that was cut off come once more, together with the
            // blocks they may hang on, and can have gone from the plot meanwhile.
            let has_come = came.contains(&being.uuid);
            if self.who.leaving.contains(&being.uuid) || (is_whole && has_come) {
                return true;
            }
            let goes = match self.who.others {
                Others::Stay => false,
                Others::DesignGoes => is_from_design(being),
                Others::Go => true,
            };
            (goes || has_come) && self.is_in_question(being) && is_inside(&self.site, being)
        });
        Ok(found)
    }

    fn added(&mut self) -> Result<Vec<Entity>, RecordError> {
        let mut coming = std::mem::take(&mut self.who.coming);
        coming.retain(|being| self.is_in_question(being));
        Ok(coming)
    }
}

/// The plots and as much around them as a being can have gone.
pub(super) fn far_around(site: &Site) -> BlockBox {
    let near = around(&site.chunks(Scope::Whole), HEIGHTS[0], HEIGHTS[1]);
    BlockBox::new(
        near.min().offset([-FAR, 0, -FAR]),
        near.max().offset([FAR, 0, FAR]),
    )
}

fn is_inside(site: &Site, being: &Entity) -> bool {
    let at = being.block();
    let columns: Columns = site.columns(being.chunk());
    let column = columns.of(at);
    column.is_inside && column.now == Cover::Plot
}
