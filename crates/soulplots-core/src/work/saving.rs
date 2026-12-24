//! Writing down the ground of plots before anything on it changes. The world stays as it is.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use souledit_core::common::biome::BiomeId;
use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::common::shared::Failure;
use souledit_core::common::state::StateId;
use souledit_core::engine::{Change, RecordError};
use souledit_core::op::{ColumnOperation, EntityOperation, Reach, Within};
use souledit_core::world::{Entity, OldWorld};
use soulkit::pos::{BlockBox, ChunkPos};

use super::kept::{Keeper, lasts};
use super::repaint::HEIGHTS;
use super::site::{Column, Scope, Site, around};
use crate::blank::{Blank, Cover};

/// Puts blocks and biomes of plots into a file.
#[derive(Debug)]
pub(super) struct Saving {
    site: Arc<Site>,
    blank: Arc<Blank>,
    /// Leaves out what is as on untouched ground.
    is_backup: bool,
    keeper: Keeper,
    chunks: BTreeSet<[i32; 2]>,
    failure: OnceLock<Failure>,
}

/// Whether a column belonged to a plot of the work when it began.
const fn was_inside(column: Column) -> bool {
    column.is_inside && matches!(column.was, Cover::Plot)
}

impl Saving {
    pub fn new(site: Arc<Site>, blank: Arc<Blank>, is_backup: bool, keeper: Keeper) -> Self {
        Self {
            chunks: site.chunks(Scope::Whole),
            site,
            blank,
            is_backup,
            keeper,
            failure: OnceLock::new(),
        }
    }
}

impl ColumnOperation for Saving {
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
            ..Reach::NONE
        }
    }

    fn failure(&self) -> Option<&Failure> {
        self.failure.get()
    }

    fn compute(&self, at: ChunkPos, old: &dyn OldWorld, new: &mut [SectionContent]) {
        let set = self.site.columns(at).pick(|column| was_inside(*column));
        if set.is_empty() {
            return;
        }
        let mut found = Vec::new();
        for section in &*new {
            let place = at.section(section.y);
            let Some(old) = old.section(place) else {
                continue;
            };
            // The file keeps what is there wherever this has a value.
            let mut other = SectionContent::keep(section.y);
            self.blank.fill_as(Cover::Plot, place, &set, &mut other);
            other.biomes_mut().fill_set(&set, self.blank.biome());
            if self.is_backup {
                leave_out(&mut other, old, &set);
            }
            let has_blocks = other.blocks.as_uniform() != Some(StateId::KEEP);
            if has_blocks || !other.block_entities.is_empty() || has_biomes(&other) {
                found.push((old, other));
            }
        }
        if found.is_empty() {
            return;
        }
        let changes: Vec<_> = found.iter().map(|(old, new)| Change { old, new }).collect();
        if let Err(error) = self.keeper.keep(at, &changes) {
            let _ = self.failure.set(Failure::Backup(error.to_string()));
        }
    }
}

/// Leaves only what differs from the old content.
fn leave_out(other: &mut SectionContent, old: &SectionContent, set: &BlockSet) {
    other.blocks.keep_unchanged(&old.blocks);
    for entity in &old.block_entities {
        let block = entity.block;
        if set.contains(block) && other.blocks.get(block) == StateId::KEEP {
            other.block_entities.push(entity.clone());
        }
    }
    let same = other.differing_biomes(old);
    let mut same_biomes = set.clone();
    same_biomes.subtract(&same);
    other.biomes_mut().fill_set(&same_biomes, BiomeId::KEEP);
}

fn has_biomes(content: &SectionContent) -> bool {
    let biomes = content.biomes.as_ref();
    biomes.is_some_and(|biomes| biomes.as_uniform() != Some(BiomeId::KEEP))
}

/// Puts the beings of plots into the same file. They stay.
#[derive(Debug)]
pub(super) struct Staying {
    pub site: Arc<Site>,
    pub keeper: Keeper,
    pub found: Vec<Entity>,
}

impl EntityOperation for Staying {
    fn within(&self) -> Within {
        let chunks = self.site.chunks(Scope::Whole);
        Within::Blocks(around(&chunks, HEIGHTS[0], HEIGHTS[1]))
    }

    fn found(&mut self, entities: Vec<Entity>) {
        self.found = entities;
    }

    fn removed(&mut self) -> Result<Vec<Entity>, RecordError> {
        let mut beings = Vec::new();
        for being in std::mem::take(&mut self.found) {
            let at = being.block();
            if was_inside(self.site.column(at.x, at.z)) && lasts(&being)? {
                beings.push(being);
            }
        }
        if !beings.is_empty() {
            self.keeper.keep_beings(&beings)?;
        }
        Ok(Vec::new())
    }

    fn added(&mut self) -> Result<Vec<Entity>, RecordError> {
        Ok(Vec::new())
    }
}
