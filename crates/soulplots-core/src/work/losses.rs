//! Counting what players have built where a road will be again.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use souledit_core::common::section::SectionContent;
use souledit_core::common::state::{Fact, StateSet};
use souledit_core::op::{ColumnOperation, Reach};
use souledit_core::world::OldWorld;
use soulkit::pos::{BlockBox, BlockIndex, ChunkPos};

use super::Materials;
use super::natural::Ground;
use super::repaint::Repaint;
use super::sign::Signs;
use super::site::{Scope, Site};
use crate::blank::Cover;
use crate::grid::Joins;
use crate::plot::Plot;
use crate::view::Area;

/// Counts the blocks between the joined lots of a plot that untouched ground does not have there. Only
/// for areas whose ground is all in the settings.
/// It changes nothing.
#[derive(Debug)]
pub struct Losses {
    /// Would lay the ground the plot had right after it was joined.
    untouched: Repaint,
    site: Arc<Site>,
    air: StateSet,
    count: Arc<AtomicU64>,
}

impl Losses {
    /// The operation and what it has counted so far.
    pub fn new(area: &Area, plot: &Plot, with: &Materials<'_>) -> (Self, Arc<AtomicU64>) {
        let lots = plot.lots().iter().map(|lot| (lot.id(), Joins::default()));
        let site = Arc::new(Site::new(&area.plots, &lots.collect::<Vec<_>>()));
        let scopes = [Scope::Changed, Scope::Signs];
        let count = Arc::new(AtomicU64::new(0));
        let losses = Self {
            untouched: Repaint::new(
                Arc::clone(&site),
                Ground::plain(with.blank),
                scopes,
                false,
                Signs::default(),
            ),
            site,
            air: with.tables.states.with_fact(Fact::Air).clone(),
            count: Arc::clone(&count),
        };
        (losses, count)
    }
}

impl ColumnOperation for Losses {
    fn bounds(&self) -> BlockBox {
        self.untouched.bounds()
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        self.untouched.chunks()
    }

    fn reach(&self) -> Reach {
        self.untouched.reach()
    }

    fn compute(&self, at: ChunkPos, old: &dyn OldWorld, new: &mut [SectionContent]) {
        // Where walls and roads come back.
        let columns = self.site.columns(at);
        let roads = columns.pick(|column| column.now == Cover::Plot && column.was != Cover::Plot);
        if roads.is_empty() {
            return;
        }
        let heights = new.iter().map(|section| section.y);
        let mut ground: Vec<_> = heights.map(SectionContent::keep).collect();
        self.untouched.compute(at, old, &mut ground);
        let mut lost = 0;
        for ground in &ground {
            let Some(old) = old.section(at.section(ground.y)) else {
                continue;
            };
            let is_lost = |block: &BlockIndex| {
                let (is, was) = (old.blocks.get(*block), ground.blocks.get(*block));
                is != was && !self.air.contains(is)
            };
            lost += roads.iter().filter(is_lost).count() as u64;
        }
        self.count.fetch_add(lost, Ordering::Relaxed);
    }
}
