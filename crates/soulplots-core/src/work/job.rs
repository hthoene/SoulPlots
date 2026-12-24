//! From a work to what the engine does.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use souledit_core::common::section::SectionContent;
use souledit_core::common::shared::Failure;
use souledit_core::common::tables::Tables;
use souledit_core::engine::RecordError;
use souledit_core::history::HistoryError;
use souledit_core::op::{ColumnOperation, EntityOperation, Reach};
use souledit_core::world::OldWorld;
use soulkit::pos::{BlockBox, ChunkPos};

use super::beings::Leaving;
use super::blocks::{UnusableBlocks, parse_blocks};
use super::component::{SetBiome, SetComponent};
use super::kept::{self, Keeper, Kept};
use super::laying::{Arriving, Beings, Laying};
use super::repaint::{HEIGHTS, Repaint};
use super::saving::{Saving, Staying};
use super::sign::Signs;
use super::site::{Scope, Site, around};
use super::{Order, Place, SignText, Work};
use crate::blank::{Blank, Cover};
use crate::plot::Plot;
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

/// Which place of a work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// [`Work::at`].
    Here,
    /// [`Work::goal`].
    Goal,
}

/// Opens the ground that was written down at a place.
pub type OpenKept<'a> = &'a dyn Fn(Which) -> Result<Arc<Kept>, HistoryError>;

/// Why nothing can be done for a work.
#[derive(Debug)]
pub enum JobError {
    /// Its blocks are none, or not any more.
    Blocks(UnusableBlocks),
    /// The ground cannot be read from its file.
    Kept(HistoryError),
}

impl fmt::Display for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blocks(UnusableBlocks(text)) => write!(f, "unusable blocks: {text}"),
            Self::Kept(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for JobError {}

impl From<UnusableBlocks> for JobError {
    fn from(error: UnusableBlocks) -> Self {
        Self::Blocks(error)
    }
}

impl From<HistoryError> for JobError {
    fn from(error: HistoryError) -> Self {
        Self::Kept(error)
    }
}

impl From<RecordError> for JobError {
    fn from(error: RecordError) -> Self {
        Self::Kept(HistoryError::Io(std::io::Error::other(error.to_string())))
    }
}

/// What the engine has to do for a work.
#[derive(Debug)]
pub struct Job {
    /// The blocks and biomes.
    pub blocks: Box<dyn ColumnOperation>,
    /// The beings that go and come.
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
        let mut chunks = self.blocks.chunks()?;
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
    /// The place with this name.
    pub const fn place(&self, which: Which) -> Option<&Place> {
        match which {
            Which::Here => Some(&self.at),
            Which::Goal => self.goal.as_ref(),
        }
    }

    /// Writes the ground of a place down, before anything changes. `None` if nobody needs it.
    pub fn saving(
        &self,
        which: Which,
        area: &Area,
        with: &Materials<'_>,
        keeper: impl FnOnce(BlockBox) -> Result<Keeper, HistoryError>,
    ) -> Result<Option<Job>, HistoryError> {
        let goes_on = match (&self.order, which) {
            (Order::Copy { .. } | Order::Move { .. }, Which::Here) | (Order::Swap { .. }, _) => {
                true
            }
            (_, Which::Here) => false,
            (_, Which::Goal) => return Ok(None),
        };
        let place = self.place(which).filter(|_| goes_on || self.has_backup);
        let Some(place) = place else {
            return Ok(None);
        };
        let site = Arc::new(Site::new(&area.plots, &place.lots));
        let keeper = keeper(site.ground())?;
        let staying = Staying {
            site: Arc::clone(&site),
            keeper: keeper.clone(),
            found: Vec::new(),
        };
        Ok(Some(Job {
            size: site.count(Scope::Whole) * height(with.blank, HEIGHTS),
            blocks: Box::new(Saving::new(site, Arc::clone(with.blank), !goes_on, keeper)),
            beings: Some(Box::new(staying)),
        }))
    }

    /// What to do for this work at one of its places, whose area is as it is now. `None` if there is
    /// nothing.
    pub fn job(
        &self,
        which: Which,
        area: &Area,
        with: &Materials<'_>,
        open: OpenKept<'_>,
    ) -> Result<Option<Job>, JobError> {
        let Some(place) = self.place(which) else {
            return Ok(None);
        };
        let chunks = self.is_settled.then(|| place.left.all());
        if chunks.as_ref().is_some_and(BTreeSet::is_empty) {
            return Ok(None);
        }
        let job = match (&self.order, which) {
            (Order::Save, _) | (Order::Copy { .. }, Which::Here) => return Ok(None),
            (
                &(Order::Copy { seed }
                | Order::Move { seed }
                | Order::Swap { seed }
                | Order::Load { seed, .. }),
                _,
            ) => self.brings(which, place, seed, area, with, open)?,
            _ => Some(self.whole_job(area, with)?),
        };
        Ok(job.map(|mut job| {
            if let Some(chunks) = chunks {
                let blocks = job.blocks;
                job.blocks = Box::new(Only { blocks, chunks });
            }
            job
        }))
    }

    /// The job for ground that goes elsewhere or comes from there.
    fn brings(
        &self,
        which: Which,
        place: &Place,
        seed: u64,
        area: &Area,
        with: &Materials<'_>,
        open: OpenKept<'_>,
    ) -> Result<Option<Job>, JobError> {
        let site = Arc::new(Site::new(&area.plots, &place.lots));
        let blank = Arc::clone(with.blank);
        let signs = sign_texts(place, area, with);
        let mut who = Arriving::default();
        let (from, scopes) = match (&self.order, which) {
            (Order::Move { .. }, Which::Here) => (None, [Scope::Whole, Scope::Signs]),
            (Order::Swap { .. }, Which::Here) => (Some(Which::Goal), [Scope::Signs; 2]),
            (Order::Swap { .. } | Order::Load { .. }, _) => (Some(Which::Here), [Scope::Signs; 2]),
            _ => (Some(Which::Here), [Scope::Changed, Scope::Walls]),
        };
        let mut leaves = |kept: &Kept| -> Result<(), RecordError> {
            for being in kept.beings()? {
                who.leaving.extend(kept::ids(&being)?);
            }
            Ok(())
        };
        match self.order {
            Order::Move { .. } if which == Which::Here => leaves(&*open(Which::Here)?)?,
            Order::Swap { .. } => {
                leaves(&*open(Which::Here)?)?;
                leaves(&*open(Which::Goal)?)?;
            }
            _ => who.is_emptied = true,
        }
        let around = Repaint::new(Arc::clone(&site), Arc::clone(&blank), scopes, false, signs);
        let size = site.count(Scope::Whole) * height(with.blank, HEIGHTS);
        let blocks: Box<dyn ColumnOperation> = match from {
            None => Box::new(around),
            Some(from) => {
                let kept = open(from)?;
                let (from, to) = (kept.corner(), site.ground().min());
                let by = [to.x - from.x, to.z - from.z];
                who.coming = kept::shifted(kept.beings()?, by, kept.ground(), seed)?;
                Box::new(Laying::new(around, Arc::clone(&site), blank, kept, by))
            }
        };
        let chunks = self.is_settled.then(|| place.left.all());
        Ok(Some(Job {
            blocks,
            beings: Some(Box::new(Beings::new(site, who, chunks))),
            size,
        }))
    }

    fn whole_job(&self, area: &Area, with: &Materials<'_>) -> Result<Job, UnusableBlocks> {
        let plots = &area.plots;
        let [scope, tops] = match self.order {
            Order::Clear | Order::Delete => [Scope::Whole, Scope::Signs],
            Order::Merge | Order::Unlink => [Scope::Changed, Scope::Signs],
            Order::Release => [Scope::Changed, Scope::Walls],
            Order::Frame => [Scope::Signs, Scope::Walls],
            _ => [Scope::Signs; 2],
        };
        let lots = self.at.lots.iter().map(|&(id, was)| match self.order {
            // Nothing keeps these plots as they were when it began.
            Order::Frame | Order::Signs => (id, plots.joins(id).unwrap_or_default()),
            _ => (id, was),
        });
        let site = Arc::new(Site::new(plots, &lots.collect::<Vec<_>>()));
        let levels = with.blank.levels();
        let height = |heights| height(with.blank, heights);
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
                    Order::Clear | Order::Delete | Order::Unlink | Order::Release
                );
                let leaving = || {
                    let within = around(&site.chunks(scope), HEIGHTS[0], HEIGHTS[1]);
                    let site = Arc::clone(&site);
                    let chunks = self.is_settled.then(|| self.at.left.all());
                    Leaving::new(site, scope, within, chunks)
                };
                let beings = clears.then(|| Box::new(leaving()) as Box<dyn EntityOperation>);
                let signs = sign_texts(&self.at, area, with);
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

    /// The middle block of the plots: of all together, or of the first if that is no part of them.
    fn middle(&self, site: &Site) -> [i32; 2] {
        let grid = site.grid();
        let plans = self.at.lots.iter().map(|lot| grid.plot(lot.0));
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
        let first = self.at.lots.first().map(|lot| grid.middle(lot.0));
        middle.filter(own).or(first).unwrap_or_default()
    }
}

/// How many layers of these can have blocks, about.
fn height(blank: &Blank, [low, high]: [i32; 2]) -> u64 {
    let levels = blank.levels();
    u64::from(high.min(levels.highest).abs_diff(low.max(levels.lowest))) + 1
}

fn sign_texts(place: &Place, area: &Area, with: &Materials<'_>) -> Signs {
    let mut signs = Signs::default();
    for &id in &place.signs {
        let plot = area.plots.at(id).and_then(|plot| area.plots.get(plot));
        let own = plot.filter(|plot| plot.id() == id);
        signs.put_at(with.blank.sign_place(id), own.map(with.sign));
    }
    signs
}
