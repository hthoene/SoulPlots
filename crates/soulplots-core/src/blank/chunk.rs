//! What a chunk consists of when it is made.

use soulkit::pos::ChunkPos;

use super::Blank;
use crate::grid::Plan;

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
}
