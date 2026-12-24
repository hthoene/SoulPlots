//! A plot as a set of blocks.

use std::sync::Arc;

use souledit_core::common::section::BlockSet;
use souledit_core::common::shape::Shape;
use soulkit::pos::{BlockBox, BlockPos, ChunkPos, SectionPos};

use super::begin::lots;
use super::repaint::inside;
use super::site::{Scope, Site};
use crate::blank::layers;
use crate::plot::Plot;
use crate::set::Plots;

/// The blocks of a plot from one height to another, both included, with the roads between joined
/// ones.
#[derive(Debug)]
pub struct PlotShape {
    site: Arc<Site>,
    heights: [i32; 2],
}

impl PlotShape {
    /// Those of a plot in this set.
    pub fn new(plots: &Plots, plot: &Plot, heights: [i32; 2]) -> Self {
        Self {
            site: Arc::new(Site::new(plots, &lots(plot))),
            heights,
        }
    }
}

impl Shape for PlotShape {
    fn bounds(&self) -> BlockBox {
        let ground = self.site.ground();
        let (min, max) = (ground.min(), ground.max());
        BlockBox::new(
            BlockPos::new(min.x, self.heights[0], min.z),
            BlockPos::new(max.x, self.heights[1], max.z),
        )
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let chunks = self.site.chunks(Scope::Whole).into_iter();
        Some(chunks.map(|[x, z]| ChunkPos::new(x, z)).collect())
    }

    fn blocks_in(&self, section: SectionPos) -> BlockSet {
        let mut set = layers(section, self.heights[0], self.heights[1]);
        if !set.is_empty() {
            set.intersect(&inside(&self.site.columns(section.chunk())));
        }
        set
    }
}
