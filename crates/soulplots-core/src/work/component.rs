//! Changing one component of a plot, and its biome.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use souledit_core::common::biome::BiomeId;
use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::op::{ColumnOperation, Reach};
use souledit_core::pattern::Pattern;
use souledit_core::world::OldWorld;
use soulkit::pos::{BlockBox, ChunkPos, SectionPos};

use super::repaint::{HEIGHTS, inside};
use super::site::{Columns, Scope, Site, around};
use crate::blank::{Cover, Levels, columns as single, layers};

/// A part of a plot that can be given other blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Component {
    /// Below the floor, without the bedrock.
    Main,
    /// The floor.
    Floor,
    /// Everything above the floor.
    Air,
    /// Everything but the bedrock.
    All,
    /// One block of the floor.
    Middle,
    /// The outermost blocks from the floor up, and the highest layer.
    Outline,
    /// The wall without its top.
    Wall,
    /// The top of the wall.
    Border,
}

impl Component {
    /// All of them, in the order in which they are listed.
    pub const ALL: [Self; 8] = [
        Self::Main,
        Self::Floor,
        Self::Air,
        Self::All,
        Self::Border,
        Self::Wall,
        Self::Outline,
        Self::Middle,
    ];

    /// How players and permissions call it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Floor => "floor",
            Self::Air => "air",
            Self::All => "all",
            Self::Middle => "middle",
            Self::Outline => "outline",
            Self::Wall => "wall",
            Self::Border => "border",
        }
    }

    /// The one with this name, in any case.
    pub fn named(name: &str) -> Option<Self> {
        let mut all = Self::ALL.into_iter();
        all.find(|one| one.name().eq_ignore_ascii_case(name))
    }

    /// Its lowest and its highest layer.
    pub(super) const fn heights(self, levels: &Levels) -> [i32; 2] {
        let above = levels.wall + 1;
        match self {
            Self::Main => [levels.lowest, levels.floor - 1],
            Self::Floor | Self::Middle => [levels.floor, levels.floor],
            Self::Air => [levels.floor + 1, HEIGHTS[1]],
            Self::All => [levels.lowest, HEIGHTS[1]],
            Self::Outline => [levels.floor, levels.highest],
            Self::Wall => [levels.lowest, levels.wall],
            Self::Border => [above, above],
        }
    }

    pub(super) const fn scope(self) -> Scope {
        match self {
            Self::Wall | Self::Border => Scope::Walls,
            _ => Scope::Whole,
        }
    }
}

impl fmt::Display for Component {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Puts blocks on a component. They depend only on the place.
#[derive(Debug)]
pub(super) struct SetComponent {
    pub site: Arc<Site>,
    pub component: Component,
    pub levels: Levels,
    pub blocks: Box<dyn Pattern>,
    /// The middle in x and z.
    pub middle: [i32; 2],
}

/// Gives a plot another biome.
#[derive(Debug)]
pub(super) struct SetBiome {
    pub site: Arc<Site>,
    pub biome: BiomeId,
}

impl SetComponent {
    /// Its blocks in a section.
    fn blocks_in(&self, at: SectionPos, columns: &Columns) -> BlockSet {
        let [low, high] = self.component.heights(&self.levels);
        let mut set = layers(at, low, high);
        if set.is_empty() {
            return set;
        }
        match self.component {
            Component::Wall | Component::Border => {
                set.intersect(
                    &columns.pick(|column| column.now == Cover::Wall && column.is_beside),
                );
            }
            Component::Middle => {
                let [x, z] = self.middle;
                let place = soulkit::pos::BlockPos::new(x, low, z);
                if place.section() != at {
                    return BlockSet::EMPTY;
                }
                set.intersect(&single(|at| at == place.index().get() % 256));
            }
            Component::Outline => {
                let mut edge = columns.pick(|column| column.is_inside && column.is_edge);
                edge.unite(&layers(at, high, high));
                set.intersect(&edge);
                set.intersect(&inside(columns));
            }
            _ => set.intersect(&inside(columns)),
        }
        set
    }

    fn chunk_list(&self) -> BTreeSet<[i32; 2]> {
        if self.component == Component::Middle {
            return BTreeSet::from([self.middle.map(|at| at >> 4)]);
        }
        self.site.chunks(self.component.scope())
    }
}

impl ColumnOperation for SetComponent {
    fn bounds(&self) -> BlockBox {
        let [low, high] = self.component.heights(&self.levels);
        around(&self.chunk_list(), low, high)
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let chunks = self.chunk_list().into_iter();
        Some(chunks.map(|[x, z]| ChunkPos::new(x, z)).collect())
    }

    fn reach(&self) -> Reach {
        self.blocks.reach()
    }

    fn compute(&self, at: ChunkPos, old: &dyn OldWorld, new: &mut [SectionContent]) {
        let columns = self.site.columns(at);
        for section in new {
            let place = at.section(section.y);
            let set = self.blocks_in(place, &columns);
            if !set.is_empty() {
                self.blocks.fill(place, old, &set, section);
            }
        }
    }
}

impl ColumnOperation for SetBiome {
    fn bounds(&self) -> BlockBox {
        around(&self.site.chunks(Scope::Whole), HEIGHTS[0], HEIGHTS[1])
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let chunks = self.site.chunks(Scope::Whole).into_iter();
        Some(chunks.map(|[x, z]| ChunkPos::new(x, z)).collect())
    }

    fn reach(&self) -> Reach {
        Reach {
            biomes: true,
            ..Reach::NONE
        }
    }

    fn compute(&self, at: ChunkPos, _: &dyn OldWorld, new: &mut [SectionContent]) {
        let set = inside(&self.site.columns(at));
        if set.is_empty() {
            return;
        }
        for section in new {
            section.biomes_mut().fill_set(&set, self.biome);
        }
    }
}
