//! Putting a schematic on plots.

use std::fmt;
use std::sync::{Arc, OnceLock};

use souledit_core::clipboard::{Clipboard, Content, Filter, HeldClipboard, PastedEntities};
use souledit_core::common::context::Tile;
use souledit_core::common::section::SectionContent;
use souledit_core::common::shared::Failure;
use souledit_core::engine::RecordError;
use souledit_core::op::{ColumnOperation, EntityOperation as _, Reach};
use souledit_core::world::{Entity, OldWorld};
use soulkit::pos::{BlockBox, BlockPos, ChunkPos};

use super::Tables;
use super::repaint::inside;
use super::site::{Scope, Site, around};
use crate::blank::{Base, Blank, columns, layers};
use crate::grid::Plan;

/// Writes the blocks of a schematic on plots, its lowest corner on that of all of them together.
/// What lies beyond their edges is left out, and where it has nothing, everything stays.
pub(super) struct Pasting {
    site: Arc<Site>,
    held: HeldClipboard,
    tile: Box<dyn Tile>,
    has_biomes: bool,
    /// Where its box comes to lie.
    lies: BlockBox,
    /// Of all that is written.
    heights: [i32; 2],
    failure: OnceLock<Failure>,
}

impl fmt::Debug for Pasting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pasting")
            .field("lies", &self.lies)
            .finish_non_exhaustive()
    }
}

impl Pasting {
    pub fn new(
        site: Arc<Site>,
        blank: &Blank,
        clip: Arc<Clipboard>,
        base: Base,
        tables: &Tables,
    ) -> Self {
        let corner = site.ground().min();
        let [x, y, z] = clip.bounds().size().map(|size| size.saturating_sub(1));
        let heights = blank.heights();
        // One as tall as the area holds what lies below the floor, too.
        let is_whole = y >= heights[0].abs_diff(heights[1]);
        let low = if is_whole {
            heights[0]
        } else {
            blank.plots_from(base)
        };
        let from = BlockPos::new(corner.x, low, corner.z);
        let has_biomes = clip.content().is_ok_and(Content::has_biomes);
        let held = HeldClipboard::new(clip);
        let biomes = has_biomes;
        let filter = Filter {
            biomes,
            ..Filter::default()
        };
        Self {
            tile: held.tile(&tables.states, filter),
            held,
            has_biomes,
            lies: BlockBox::new(
                from,
                BlockPos::new(
                    from.x.saturating_add_unsigned(x),
                    from.y.saturating_add_unsigned(y),
                    from.z.saturating_add_unsigned(z),
                ),
            ),
            heights,
            site,
            failure: OnceLock::new(),
        }
    }

    /// How many blocks it writes at most.
    pub fn size(&self) -> u64 {
        self.lies.size().into_iter().map(u64::from).product()
    }

    /// Its beings at their places, with ids made of the seed.
    pub fn beings(&self, seed: u64) -> Result<Vec<Entity>, RecordError> {
        let corner = self.held.bounds_at(BlockPos::new(0, 0, 0)).min();
        let to = self.lies.min();
        let mut pasted = PastedEntities {
            held: self.held.clone(),
            at: to.offset([
                0_i32.saturating_sub(corner.x),
                0_i32.saturating_sub(corner.y),
                0_i32.saturating_sub(corner.z),
            ]),
            bounds: Plan {
                min: [to.x, to.z],
                max: [to.x, to.z],
            }
            .between(self.heights[0], self.heights[1]),
            most: u64::MAX,
            seed,
        };
        pasted.added()
    }
}

impl ColumnOperation for Pasting {
    fn bounds(&self) -> BlockBox {
        let chunks = self.site.chunks(Scope::Whole);
        let (min, max) = (self.lies.min(), self.lies.max());
        around(
            &chunks,
            min.y.max(self.heights[0]),
            max.y.min(self.heights[1]),
        )
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let (min, max) = (self.lies.min(), self.lies.max());
        let is_in = |low: i32, at: i32, high: i32| (low >> 4..=high >> 4).contains(&at);
        let chunks = self.site.chunks(Scope::Whole).into_iter();
        let chunks = chunks.filter(|&[x, z]| is_in(min.x, x, max.x) && is_in(min.z, z, max.z));
        Some(chunks.map(|[x, z]| ChunkPos::new(x, z)).collect())
    }

    fn reach(&self) -> Reach {
        Reach {
            biomes: self.has_biomes,
            ..Reach::NONE
        }
    }

    fn failure(&self) -> Option<&Failure> {
        self.failure.get()
    }

    fn compute(&self, at: ChunkPos, _: &dyn OldWorld, new: &mut [SectionContent]) {
        let (min, max) = (self.lies.min(), self.lies.max());
        let first = at.section(0).bounds().min();
        let step = |step: usize| i32::try_from(step).unwrap_or(0);
        let mut plots = columns(|column| {
            (min.x..=max.x).contains(&(first.x + step(column % 16)))
                && (min.z..=max.z).contains(&(first.z + step(column / 16)))
        });
        plots.intersect(&inside(&self.site.columns(at)));
        if plots.is_empty() {
            return;
        }
        for section in new {
            let place = at.section(section.y);
            let mut set = layers(
                place,
                min.y.max(self.heights[0]),
                max.y.min(self.heights[1]),
            );
            set.intersect(&plots);
            if set.is_empty() {
                continue;
            }
            let start = place.bounds().min();
            let from =
                [(start.x, min.x), (start.y, min.y), (start.z, min.z)].map(|(own, corner)| {
                    std::array::from_fn(|at| (own + step(at)).wrapping_sub(corner))
                });
            if let Err(error) = self.tile.fill(&from, &set, section) {
                let _ = self.failure.set(Failure::Clipboard(error.to_string()));
                return;
            }
        }
    }
}
