//! Giving ground back what belongs there: for clearing, joining, unlinking and claiming.

use std::collections::BTreeSet;
use std::sync::Arc;

use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::common::shared::Failure;
use souledit_core::common::state::StateId;
use souledit_core::op::{ColumnOperation, Reach};
use souledit_core::world::OldWorld;
use soulkit::pos::{BlockBox, BlockIndex, BlockPos, ChunkPos};

use super::natural::Ground;
use super::sign::Signs;
use super::site::{Column, Columns, Scope, Site, around};
use crate::blank::{Cover, Levels, columns as single, layers};

/// Walls are continued across roads up to this width; wider ones get the blocks of the settings.
/// The engine keeps as many old blocks around each chunk.
const MOST_BESIDE: i32 = 64;

/// Below and above every world.
pub(super) const HEIGHTS: [i32; 2] = [-2048, 2047];

/// Writes what the plots, walls and roads of a work look like now. It never looks at what it has
/// written itself, so it can be repeated from the start at any time.
#[derive(Debug)]
pub(super) struct Repaint {
    site: Arc<Site>,
    ground: Arc<Ground>,
    scope: Scope,
    /// All walls of the plots get new tops, because they have an owner now, or none any more.
    is_renewed: bool,
    /// New walls continue those beside them, so far away at most.
    beside: i32,
    signs: Signs,
    /// None if there is no list of them, only what lies around them.
    chunks: Option<BTreeSet<[i32; 2]>>,
    within: BlockBox,
}

impl Repaint {
    pub fn new(
        site: Arc<Site>,
        ground: Arc<Ground>,
        [scope, tops]: [Scope; 2],
        continues_walls: bool,
        signs: Signs,
    ) -> Self {
        let mut chunks = site.chunks(scope);
        chunks.extend(site.chunks(tops));
        let mut heights = HEIGHTS;
        if scope == Scope::Signs {
            let Levels { wall, floor, .. } = ground.blank().levels();
            heights = [wall.min(floor) + 1, wall.max(floor) + 1];
        }
        chunks.extend(signs.chunks());
        let within =
            area_box(&site, scope).unwrap_or_else(|| around(&chunks, heights[0], heights[1]));
        // From the middle of the road to its wall.
        let beside = site.grid().road() / 2 + 1;
        let beside = if continues_walls && scope == Scope::Changed && beside <= MOST_BESIDE {
            beside
        } else {
            0
        };
        Self {
            site,
            ground,
            scope,
            is_renewed: tops == Scope::Walls,
            beside,
            signs,
            chunks: (scope != Scope::Area).then_some(chunks),
            within,
        }
    }

    /// Whether all of a column is written.
    pub fn is_whole(scope: Scope, column: Column) -> bool {
        match scope {
            Scope::Whole if column.is_inside => true,
            Scope::Whole | Scope::Changed => {
                (column.is_inside || column.is_beside) && column.was != column.now
            }
            Scope::Area => column.is_in_area,
            Scope::Walls | Scope::Signs => false,
        }
    }

    /// The columns of a chunk that get their untouched ground.
    pub fn written(&self, at: ChunkPos) -> BlockSet {
        let columns = self.site.columns(at);
        columns.pick(|column| Self::is_whole(self.scope, *column))
    }

    /// Gives each new wall the blocks of the nearest one that was there before.
    fn continue_walls(
        &self,
        at: ChunkPos,
        columns: &Columns,
        old: &dyn OldWorld,
        new: &mut [SectionContent],
    ) {
        let blank = self.ground.blank();
        let first = at.section(0).bounds().min();
        let is_old = |column: &Column| column.was == Cover::Wall && column.now == Cover::Wall;
        for block in BlockIndex::all().take(16 * 16) {
            let place = at.section(0).block(block);
            let column = columns.of(place);
            if column.now != Cover::Wall || column.was == Cover::Wall || !column.is_beside {
                continue;
            }
            debug_assert_eq!(place.y, first.y);
            let steps = (1..=self.beside).flat_map(|by| [[by, 0], [-by, 0], [0, by], [0, -by]]);
            let mut places = steps.map(|[x, z]| place.offset([x, 0, z]));
            let Some(from) = places.find(|from| is_old(&self.site.column(from.x, from.z))) else {
                continue;
            };
            for section in &mut *new {
                let to = at.section(section.y);
                let from = BlockPos::new(from.x, to.bounds().min().y, from.z);
                let Some(old) = old.section(from.section()) else {
                    continue;
                };
                let mut wall = layers(to, blank.levels().lowest, blank.levels().wall + 1);
                wall.intersect(&single(|at| at == block.get()));
                for block in wall.iter() {
                    let y = to.block(block).y;
                    let state = old.blocks.get(BlockPos::new(from.x, y, from.z).index());
                    if state != StateId::KEEP {
                        section.blocks.set(block, state);
                    }
                }
            }
        }
    }
}

impl ColumnOperation for Repaint {
    fn bounds(&self) -> BlockBox {
        self.within
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let chunks = self.chunks.as_ref()?.iter();
        Some(chunks.map(|&[x, z]| ChunkPos::new(x, z)).collect())
    }

    fn reach(&self) -> Reach {
        Reach {
            biomes: self.scope != Scope::Signs,
            ..Reach::blocks(self.beside.unsigned_abs())
        }
    }

    fn failure(&self) -> Option<&Failure> {
        self.ground.failure()
    }

    fn compute(&self, at: ChunkPos, old: &dyn OldWorld, new: &mut [SectionContent]) {
        let columns = self.site.columns(at);
        let is_whole = |column: &Column| Self::is_whole(self.scope, *column);
        let covers = Cover::ALL.map(|cover| {
            let set = columns.pick(|column| is_whole(column) && column.now == cover);
            (cover, set)
        });
        // The body and top of the walls that are built, and the tops of those that stay.
        let walls = [false, true].map(|is_claimed| {
            let wall = |column: &Column| {
                let has_wall = self.ground.has_roads();
                let is_ours = column.is_beside || (column.is_in_area && self.scope == Scope::Area);
                column.now == Cover::Wall && has_wall && is_ours && column.is_claimed == is_claimed
            };
            let is_built = |column: &Column| match self.scope {
                Scope::Whole | Scope::Area => true,
                Scope::Changed => column.was != Cover::Wall,
                Scope::Walls | Scope::Signs => false,
            };
            let built = columns.pick(|column| wall(column) && is_built(column));
            let topped =
                columns.pick(|column| self.is_renewed && wall(column) && !is_built(column));
            (is_claimed, built, topped)
        });
        self.ground.lay(at, &covers, new);
        let blank = self.ground.blank();
        for section in &mut *new {
            let place = at.section(section.y);
            for (is_claimed, built, topped) in &walls {
                blank.fill_wall(*is_claimed, place, built, section);
                blank.fill_top(*is_claimed, place, topped, section);
            }
        }
        if self.beside > 0 {
            self.continue_walls(at, &columns, old, new);
        }
        self.signs.put(at, &columns, blank, old, new);
    }
}

/// The whole area, for a work on all of it.
pub(super) fn area_box(site: &Site, scope: Scope) -> Option<BlockBox> {
    let extent = site.extent().filter(|_| scope == Scope::Area)?;
    Some(extent.between(HEIGHTS[0], HEIGHTS[1]))
}

/// The columns of a whole section, for operations that change nothing else.
pub(super) fn inside(columns: &Columns) -> BlockSet {
    columns.pick(|column| column.is_inside && column.now == Cover::Plot)
}
