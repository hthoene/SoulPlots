//! The signs of claimed plots.

use souledit_core::common::nbt::{Compound, EncodedCompound, Tag};
use souledit_core::common::section::{BlockEntity, SectionContent};
use souledit_core::common::state::StateId;
use souledit_core::world::OldWorld;
use soulkit::pos::{BlockPos, ChunkPos};

use super::site::Columns;
use crate::blank::{Blank, Cover, columns as single, layers};

/// The lines of a sign.
pub type SignText = [String; 4];

/// The places of signs, each with its text or with what belongs there without a sign.
#[derive(Debug, Default)]
pub(super) struct Signs(Vec<(BlockPos, Option<EncodedCompound>)>);

impl Signs {
    /// Hangs up a sign, or takes one down.
    pub fn put_at(&mut self, at: BlockPos, text: Option<SignText>) {
        let data = text.and_then(|text| {
            let compound = |name: &str, value| Compound::from_iter([(Box::from(name), value)]);
            let lines = Tag::List(text.into_iter().map(Tag::String).collect());
            let side = Tag::Compound(compound("messages", lines));
            // Four short texts always fit.
            EncodedCompound::new(&compound("front_text", side)).ok()
        });
        self.0.push((at, data));
    }

    pub fn chunks(&self) -> impl Iterator<Item = [i32; 2]> {
        self.0.iter().map(|(at, _)| [at.x >> 4, at.z >> 4])
    }

    /// Writes those in a chunk. A sign that has to go is taken down only if there is one.
    pub fn put(
        &self,
        at: ChunkPos,
        columns: &Columns,
        blank: &Blank,
        old: &dyn OldWorld,
        new: &mut [SectionContent],
    ) {
        let Some(sign) = blank.sign() else { return };
        for (place, data) in &self.0 {
            let section = place.section();
            if section.chunk() != at {
                continue;
            }
            let Some(new) = new.iter_mut().find(|new| new.y == section.y) else {
                continue;
            };
            let (column, block) = (columns.of(*place), place.index());
            if let Some(data) = data {
                if column.now != Cover::Plot {
                    new.blocks.set(block, sign);
                    let data = data.clone();
                    new.block_entities.push(BlockEntity { block, data });
                }
                continue;
            }
            let before = old.section(section).map(|old| old.blocks.get(block));
            if before != Some(sign) || new.blocks.get(block) != StateId::KEEP {
                continue;
            }
            // Signs hang only over roads, joined ones that are still as they were included.
            let mut only = layers(section, place.y, place.y);
            only.intersect(&single(|at| at == block.get() % 256));
            blank.fill_as(Cover::Road, section, &only, new);
        }
    }
}
