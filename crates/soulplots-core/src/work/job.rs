//! From a work to what the engine does.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use souledit_core::common::section::SectionContent;
use souledit_core::common::shared::Failure;
use souledit_core::common::tables::Tables;
use souledit_core::op::{ColumnOperation, EntityOperation, Reach};
use souledit_core::world::OldWorld;
use soulkit::pos::{BlockBox, ChunkPos};

use super::beings::Leaving;
use super::blocks::{UnusableBlocks, parse_blocks};
use super::component::{SetBiome, SetComponent};
use super::repaint::{HEIGHTS, Repaint, area_box};
use super::sign::Signs;
use super::site::{Scope, Site, around};
use super::{Order, SignText, Work};
use crate::blank::{Blank, Cover};
use crate::plot::{Lot, Plot};
use crate::view::Area;

/// What works are made with.
pub struct Materials<'a> {
    /// The untouched ground of the area.
    pub blank: &'a Arc<Blank>,
    /// The blocks and biomes of the server.
    pub tables: &'a Tables,
    /// Whether the new walls of joined plots look like those beside them, not as in the settings.
    pub continues_walls: bool,
    /// What stands on the sign of a plot.
    pub sign: &'a dyn Fn(&Plot) -> SignText,
}

/// What the engine has to do for a work.
#[derive(Debug)]
pub struct Job {
    /// The blocks and biomes.
    pub blocks: Box<dyn ColumnOperation>,
    /// The beings that go.
    pub beings: Option<Box<dyn EntityOperation>>,
    /// How many blocks it looks at, about.
    pub size: u64,
}

impl fmt::Debug for Materials<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Materials")
            .field("continues_walls", &self.continues_walls)
            .finish_non_exhaustive()
    }
}

/// The same operation in some of its chunks.
#[derive(Debug)]
struct Only {
    blocks: Box<dyn ColumnOperation>,
    chunks: BTreeSet<[i32; 2]>,
}

impl ColumnOperation for Only {
    fn bounds(&self) -> BlockBox {
        self.blocks.bounds()
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        let chunks = self.blocks.chunks();
        let own = || self.chunks.iter().map(|&[x, z]| ChunkPos::new(x, z));
        let mut chunks = chunks.unwrap_or_else(|| own().collect());
        chunks.retain(|chunk| self.chunks.contains(&[chunk.x, chunk.z]));
        Some(chunks)
    }

    fn reach(&self) -> Reach {
        self.blocks.reach()
    }

    fn failure(&self) -> Option<&Failure> {
        self.blocks.failure()
    }

    fn compute(&self, at: ChunkPos, old: &dyn OldWorld, new: &mut [SectionContent]) {
        self.blocks.compute(at, old, new);
    }
}

impl Work {
    /// What to do for this work in its area as it is now.
    pub fn job(&self, area: &Area, with: &Materials<'_>) -> Result<Job, UnusableBlocks> {
        let mut job = self.whole_job(area, with)?;
        if let Some(chunks) = self.unsaved.clone() {
            let blocks = job.blocks;
            job.blocks = Box::new(Only { blocks, chunks });
        }
        Ok(job)
    }

    fn whole_job(&self, area: &Area, with: &Materials<'_>) -> Result<Job, UnusableBlocks> {
        let plots = &area.plots;
        // Its plots are only borders. What a player asks for with their own blocks is done.
        let is_wild = area.is_wild();
        let [scope, tops] = match self.order {
            _ if is_wild => [Scope::Signs; 2],
            Order::Ground => [Scope::Area, Scope::Signs],
            Order::Clear | Order::Delete => [Scope::Whole, Scope::Signs],
            Order::Merge | Order::Unlink => [Scope::Changed, Scope::Signs],
            Order::Release => [Scope::Changed, Scope::Walls],
            Order::Frame => [Scope::Signs, Scope::Walls],
            _ => [Scope::Signs; 2],
        };
        let lots: Vec<_> = if self.order == Order::Ground {
            let all = plots.iter().flat_map(|(_, plot)| plot.lots());
            let ids = all.map(Lot::id);
            ids.map(|id| (id, plots.joins(id).unwrap_or_default()))
                .collect()
        } else {
            let lots = self.lots.iter().map(|&(id, was)| match self.order {
                // Nothing keeps these plots as they were when it began.
                Order::Frame | Order::Signs => (id, plots.joins(id).unwrap_or_default()),
                _ => (id, was),
            });
            lots.collect()
        };
        let site = Arc::new(Site::new(plots, &lots));
        let levels = with.blank.levels();
        let height = |[low, high]: [i32; 2]| {
            u64::from(high.min(levels.highest).abs_diff(low.max(levels.lowest))) + 1
        };
        match &self.order {
            &Order::Set {
                component,
                ref blocks,
                seed,
            } => Ok(Job {
                size: site.count(component.scope()) * height(component.heights(&levels)),
                blocks: Box::new(SetComponent {
                    blocks: parse_blocks(blocks, seed, with.tables, None)?,
                    middle: self.middle(&site),
                    site,
                    component,
                    levels,
                }),
                beings: None,
            }),
            Order::Biome(name) => {
                let biome = with.tables.biomes.find(name);
                let biome = biome.ok_or_else(|| UnusableBlocks(name.to_string()))?;
                Ok(Job {
                    size: site.count(Scope::Whole) * height(HEIGHTS),
                    blocks: Box::new(SetBiome { site, biome }),
                    beings: None,
                })
            }
            order => {
                let size = site.count(scope) * height(HEIGHTS) + site.count(tops);
                let clears = matches!(
                    order,
                    Order::Clear | Order::Delete | Order::Unlink | Order::Release | Order::Ground
                ) && !is_wild;
                let leaving = || {
                    let within = area_box(&site, scope)
                        .unwrap_or_else(|| around(&site.chunks(scope), HEIGHTS[0], HEIGHTS[1]));
                    let site = Arc::clone(&site);
                    Leaving::new(site, scope, within, self.unsaved.clone())
                };
                let beings = clears.then(|| Box::new(leaving()) as Box<dyn EntityOperation>);
                let signs = self.sign_texts(area, with);
                let blank = Arc::clone(with.blank);
                let scopes = [scope, tops];
                let continues = with.continues_walls && *order == Order::Merge;
                let blocks = Box::new(Repaint::new(site, blank, scopes, continues, signs));
                Ok(Job {
                    blocks,
                    beings,
                    size,
                })
            }
        }
    }

    fn sign_texts(&self, area: &Area, with: &Materials<'_>) -> Signs {
        let mut signs = Signs::default();
        if area.is_wild() {
            return signs;
        }
        let bases = area.plots.iter().map(|(_, plot)| plot.id());
        let bases = bases.filter(|_| self.order == Order::Ground);
        for id in self.signs.iter().copied().chain(bases) {
            let plot = area.plots.at(id).and_then(|plot| area.plots.get(plot));
            let own = plot.filter(|plot| plot.id() == id);
            signs.put_at(with.blank.sign_place(id), own.map(with.sign));
        }
        signs
    }

    /// The middle block of the plots: of all together, or of the first if that is no part of them.
    fn middle(&self, site: &Site) -> [i32; 2] {
        let grid = site.grid();
        let plans = self.lots.iter().map(|lot| grid.plot(lot.0));
        let whole = plans.reduce(|mut all, plan| {
            for axis in [0, 1] {
                all.min[axis] = all.min[axis].min(plan.min[axis]);
                all.max[axis] = all.max[axis].max(plan.max[axis]);
            }
            all
        });
        let middle =
            whole.map(|plan| [0, 1].map(|axis| i32::midpoint(plan.min[axis], plan.max[axis])));
        let own = |[x, z]: &[i32; 2]| {
            let column = site.column(*x, *z);
            column.is_inside && column.now == Cover::Plot
        };
        let first = self.lots.first().map(|lot| grid.middle(lot.0));
        middle.filter(own).or(first).unwrap_or_default()
    }
}
