//! From a work to what the engine does.

use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::sync::Arc;

use souledit_core::clipboard::Clipboard;
use souledit_core::common::section::SectionContent;
use souledit_core::common::shared::Failure;
use souledit_core::common::tables::Tables;
use souledit_core::engine::RecordError;
use souledit_core::history::HistoryError;
use souledit_core::op::{ColumnOperation, EntityOperation, Reach};
use souledit_core::world::{Entity, OldWorld};
use soulkit::pos::{BlockBox, BlockPos, ChunkPos};

use super::arrival;
use super::beings::Leaving;
use super::blocks::{UnusableBlocks, parse_blocks};
use super::component::{SetBiome, SetComponent};
use super::kept::{self, Keeper, Kept};
use super::laying::{Arriving, Beings, Laying, Others};
use super::natural::{Ground, Wanted};
use super::pasting::Pasting;
use super::repaint::{HEIGHTS, Repaint};
use super::roads::{self, RoadBeings, Roads};
use super::saving::{Saving, Staying};
use super::sign::Signs;
use super::site::{Scope, Site};
use super::unowned::{Unowned, UnownedBeings};
use super::{Order, Place, SignText, Stage, Work};
use crate::blank::{Base, Blank, Cover};
use crate::grid::{Plan, PlotId};
use crate::plot::{Lot, Plot};
use crate::view::{Area, Terrain};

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
    /// What [`Order::Paste`] puts on the plots, and where it begins.
    pub schematic: Option<(Arc<Clipboard>, Base)>,
    /// The lowest and the highest layer of the world, if its generator can be asked. Areas that have
    /// something of the landscape need it.
    pub heights: Option<[i32; 2]>,
    /// The ground a single plot had before, if the work [puts it back](Work::restores_original), and
    /// what new ids of its beings are made of.
    pub original: Option<(Arc<Kept>, u64)>,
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
    /// The schematic is not there any more.
    Schematic,
    /// Nobody knows the ground a single plot had before.
    Original,
}

impl fmt::Display for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blocks(UnusableBlocks(text)) => write!(f, "unusable blocks: {text}"),
            Self::Kept(error) => error.fmt(f),
            Self::Schematic => f.write_str("the schematic is gone"),
            Self::Original => f.write_str("the ground from before is not known"),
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
    /// What the generator of the world has to make first.
    pub wanted: Vec<Wanted>,
}

/// A part of a [`Job`] that is done in one go. They follow each other in any order but for the beings,
/// which go and come with the last one.
#[derive(Debug)]
pub struct Part {
    /// The blocks and biomes.
    pub blocks: Box<dyn ColumnOperation>,
    /// The beings that go and come.
    pub beings: Option<Box<dyn EntityOperation>>,
    /// How many blocks it looks at, about.
    pub size: u64,
    /// What has to be generated before.
    pub wanted: Option<Wanted>,
}

impl Job {
    /// Its parts: one for all of it, or for each square of generated ground one, so that only few of
    /// these are in memory.
    pub fn into_parts(self) -> Vec<Part> {
        let Self {
            blocks,
            mut beings,
            size,
            wanted,
        } = self;
        if wanted.is_empty() {
            return vec![Part {
                blocks,
                beings,
                size,
                wanted: None,
            }];
        }
        let blocks: Arc<dyn ColumnOperation> = Arc::from(blocks);
        let mut rest: BTreeSet<_> = blocks
            .chunks()
            .into_iter()
            .flatten()
            .map(place_of)
            .collect();
        let count = wanted.len() as u64;
        let mut parts = Vec::with_capacity(wanted.len() + 1);
        for wanted in wanted {
            let chunks: BTreeSet<_> = wanted.chunks.iter().copied().map(place_of).collect();
            rest = &rest - &chunks;
            parts.push(Part {
                blocks: Box::new(Only {
                    blocks: Arc::clone(&blocks),
                    chunks,
                }),
                beings: None,
                size: size / count,
                wanted: Some(wanted),
            });
        }
        if !rest.is_empty() {
            parts.push(Part {
                blocks: Box::new(Only {
                    blocks,
                    chunks: rest,
                }),
                beings: None,
                size: 0,
                wanted: None,
            });
        }
        if let Some(last) = parts.last_mut() {
            last.beings = beings.take();
        }
        parts
    }
}

const fn place_of(chunk: ChunkPos) -> [i32; 2] {
    [chunk.x, chunk.z]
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
    blocks: Arc<dyn ColumnOperation>,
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
    /// The place with this name.
    pub const fn place(&self, which: Which) -> Option<&Place> {
        match which {
            Which::Here => Some(&self.at),
            Which::Goal => self.goal.as_ref(),
        }
    }

    /// Whether it brings back the ground a single plot had before, at one of its places.
    pub fn restores_original(&self, which: Which, area: &Area) -> bool {
        let restores = matches!(
            (&self.order, which),
            (Order::Clear | Order::Delete | Order::Ground, _) | (Order::Move { .. }, Which::Here)
        );
        restores && area.is_single()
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
            (Order::Copy { .. } | Order::Move { .. } | Order::Note, Which::Here)
            | (Order::Swap { .. }, _) => true,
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
            wanted: Vec::new(),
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
        let chunks = self.is_settled().then(|| place.left.clone());
        if chunks.as_ref().is_some_and(BTreeSet::is_empty) {
            return Ok(None);
        }
        let job = match (&self.order, which) {
            (Order::Save | Order::Note, _) | (Order::Copy { .. }, Which::Here) => return Ok(None),
            _ if self.restores_original(which, area) => {
                Some(self.returns(which, place, area, with, open)?)
            }
            (&(Order::Paste { seed, .. } | Order::Load { seed, .. }), _)
                if self.order.lays_schematic() =>
            {
                return self.pastes(area, with, seed, chunks).map(Some);
            }
            (&Order::Roads { part, height }, _) => {
                return Ok(Some(self.roads(area, with, part, height, chunks)));
            }
            (&Order::Unowned { part }, _) => {
                let whole = Ground::new(area, with);
                let stays = |id| self.keeps(&area.plots, id);
                let ground = Unowned::new(&area.plots, Arc::clone(&whole), part, &stays, chunks);
                let all = ground.chunks().unwrap_or_default();
                return Ok(Some(Job {
                    wanted: whole.plan(all, |chunk| ground.free(chunk)),
                    size: ground.size(),
                    beings: Some(Box::new(UnownedBeings {
                        ground: ground.clone(),
                        found: Vec::new(),
                    })),
                    blocks: Box::new(ground),
                }));
            }
            (
                &Order::Load {
                    seed,
                    only_missing: true,
                    ..
                },
                _,
            ) => {
                let site = Arc::new(Site::new(&area.plots, &place.lots));
                let kept = (open(Which::Here)?, seed);
                let blank = Arc::clone(with.blank);
                let compared = arrival::compare(site, kept, blank, true, true)?;
                return Ok(Some(compared.0));
            }
            (
                &(Order::Copy { seed }
                | Order::Move { seed }
                | Order::Swap { seed }
                | Order::Load { seed, .. }),
                _,
            ) => self.brings(which, place, seed, (area, with), open, chunks.as_ref())?,
            _ => Some(self.whole_job(area, with, chunks.as_ref())?),
        };
        Ok(job.map(|mut job| {
            if let Some(chunks) = chunks {
                let blocks = Arc::from(job.blocks);
                job.blocks = Box::new(Only { blocks, chunks });
            }
            job
        }))
    }

    fn pastes(
        &self,
        area: &Area,
        with: &Materials<'_>,
        seed: u64,
        chunks: Option<BTreeSet<[i32; 2]>>,
    ) -> Result<Job, JobError> {
        let site = Arc::new(Site::new(&area.plots, &self.at.lots));
        let (clip, base) = with.schematic.clone().ok_or(JobError::Schematic)?;
        let pasting = Pasting::new(Arc::clone(&site), with.blank, clip, base, with.tables);
        let is_inside = |being: &Entity| {
            let at = being.block();
            let column = site.column(at.x, at.z);
            column.is_inside && column.now == Cover::Plot
        };
        let mut coming = pasting.beings(seed)?;
        coming.retain(is_inside);
        let beings = (!coming.is_empty()).then(|| {
            let who = Arriving {
                coming,
                ..Arriving::default()
            };
            let beings = Beings::new(Arc::clone(&site), who, chunks.clone());
            Box::new(beings) as Box<dyn EntityOperation>
        });
        let size = pasting.size();
        let blocks: Box<dyn ColumnOperation> = Box::new(pasting);
        Ok(Job {
            blocks: match chunks {
                Some(chunks) => Box::new(Only {
                    blocks: Arc::from(blocks),
                    chunks,
                }),
                None => blocks,
            },
            beings,
            size,
            wanted: Vec::new(),
        })
    }

    fn roads(
        &self,
        area: &Area,
        with: &Materials<'_>,
        part: Plan,
        height: u32,
        chunks: Option<BTreeSet<[i32; 2]>>,
    ) -> Job {
        let lots = roads::lots_near(&area.plots, &part);
        let is_here = |at: BlockPos| {
            (part.min[0]..=part.max[0]).contains(&at.x)
                && (part.min[1]..=part.max[1]).contains(&at.z)
        };
        // One that hangs where none has to be goes together with the road.
        let mut place = self.at.clone();
        let near = lots.iter().map(|lot| lot.0);
        let has_sign = |id: &PlotId| {
            area.plots
                .at(*id)
                .and_then(|plot| area.plots.get(plot))
                .is_some_and(|plot| plot.id() == *id)
        };
        place.signs = near
            .filter(|&id| has_sign(&id) && is_here(with.blank.sign_place(id)))
            .collect();
        let signs = sign_texts(&place, area, with);
        let site = Arc::new(Site::new(&area.plots, &lots));
        // Hills stand over them.
        let height = (area.rules.terrain != Terrain::Road).then_some(height);
        let roads = Roads::new(site, Arc::clone(with.blank), part, height, signs, chunks);
        let beings = roads.has_beings().then(|| RoadBeings {
            roads: roads.clone(),
            found: Vec::new(),
        });
        Job {
            wanted: Vec::new(),
            size: roads.size(),
            blocks: Box::new(roads),
            beings: beings.map(|beings| Box::new(beings) as _),
        }
    }

    /// The job that brings back the ground a single plot had before.
    fn returns(
        &self,
        which: Which,
        place: &Place,
        area: &Area,
        with: &Materials<'_>,
        open: OpenKept<'_>,
    ) -> Result<Job, JobError> {
        let (kept, seed) = with.original.as_ref().ok_or(JobError::Original)?;
        let id = area.plots.grid().limits().min;
        let only = [(id, area.plots.joins(id).unwrap_or_default())];
        // A work on the whole area has no plots of its own.
        let lots = if place.lots.is_empty() {
            &only[..]
        } else {
            &place.lots
        };
        let site = Arc::new(Site::new(&area.plots, lots));
        let mut who = Arriving {
            coming: kept::shifted(kept.beings()?, [0, 0], kept.ground(), *seed)?,
            others: self.others(),
            ..Arriving::default()
        };
        if matches!(self.order, Order::Move { .. }) {
            // They are elsewhere now.
            who.leaving = known(&*open(which)?)?;
        }
        let blank = Arc::clone(with.blank);
        let nothing = [Scope::Signs; 2];
        let signs = Signs::default();
        let around = Repaint::new(
            Arc::clone(&site),
            Ground::plain(&blank),
            nothing,
            false,
            signs,
        );
        let laying = Laying::new(around, Arc::clone(&site), blank, Arc::clone(kept), [0, 0]);
        let chunks = self.is_settled().then(|| place.left.clone());
        Ok(Job {
            wanted: Vec::new(),
            size: site.count(Scope::Whole) * height(with.blank, HEIGHTS),
            blocks: Box::new(laying),
            beings: Some(Box::new(Beings::new(site, who, chunks))),
        })
    }

    /// What becomes of beings on ground that is replaced.
    fn others(&self) -> Others {
        if self.stage == Stage::Landed {
            Others::DesignGoes
        } else {
            Others::Go
        }
    }

    /// The job for ground that goes elsewhere or comes from there.
    fn brings(
        &self,
        which: Which,
        place: &Place,
        seed: u64,
        (area, with): (&Area, &Materials<'_>),
        open: OpenKept<'_>,
        only: Option<&BTreeSet<[i32; 2]>>,
    ) -> Result<Option<Job>, JobError> {
        let site = Arc::new(Site::new(&area.plots, &place.lots));
        let blank = Arc::clone(with.blank);
        let signs = sign_texts(place, area, with);
        let mut who = Arriving::default();
        let (from, scopes) = match (&self.order, which) {
            (Order::Move { .. }, Which::Here) => (None, [Scope::Whole, Scope::Signs]),
            (Order::Swap { .. }, Which::Here) => (Some(Which::Goal), [Scope::Signs; 2]),
            (Order::Swap { .. } | Order::Load { .. }, _) => (Some(Which::Here), [Scope::Signs; 2]),
            // There are no roads and walls that could change.
            _ if area.is_wild() || area.is_single() => (Some(Which::Here), [Scope::Signs; 2]),
            _ => (Some(Which::Here), [Scope::Changed, Scope::Walls]),
        };
        match self.order {
            Order::Move { .. } if which == Which::Here => {
                who.leaving = known(&*open(Which::Here)?)?;
            }
            Order::Swap { .. } => {
                who.leaving = known(&*open(Which::Here)?)?;
                who.leaving.extend(known(&*open(Which::Goal)?)?);
            }
            _ => who.others = self.others(),
        }
        let ground = Ground::new(area, with);
        let around = Repaint::new(Arc::clone(&site), Arc::clone(&ground), scopes, false, signs);
        let wanted = generated(&ground, &around, only);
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
        let chunks = self.is_settled().then(|| place.left.clone());
        Ok(Some(Job {
            blocks,
            beings: Some(Box::new(Beings::new(site, who, chunks))),
            size,
            wanted,
        }))
    }

    fn whole_job(
        &self,
        area: &Area,
        with: &Materials<'_>,
        only: Option<&BTreeSet<[i32; 2]>>,
    ) -> Result<Job, UnusableBlocks> {
        let plots = &area.plots;
        // Its plots are only borders. What a player asks for with their own blocks is done.
        let returns = matches!(self.order, Order::Ground | Order::Clear | Order::Delete);
        let is_wild = area.is_wild() && (area.keeps_ground() || !returns);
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
            let lots = self.at.lots.iter().map(|&(id, was)| match self.order {
                // Nothing keeps these plots as they were when it began.
                Order::Frame | Order::Signs => (id, plots.joins(id).unwrap_or_default()),
                _ => (id, was),
            });
            lots.collect()
        };
        let site = Arc::new(Site::new(plots, &lots));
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
                wanted: Vec::new(),
            }),
            Order::Biome(name) => {
                let biome = with.tables.biomes.find(name);
                let biome = biome.ok_or_else(|| UnusableBlocks(name.to_string()))?;
                Ok(Job {
                    size: site.count(Scope::Whole) * height(HEIGHTS),
                    blocks: Box::new(SetBiome { site, biome }),
                    beings: None,
                    wanted: Vec::new(),
                })
            }
            order => {
                let size = site.count(scope) * height(HEIGHTS) + site.count(tops);
                let joins = *order == Order::Merge && with.blank.has_beings();
                let clears = joins
                    || matches!(
                        order,
                        Order::Clear
                            | Order::Delete
                            | Order::Unlink
                            | Order::Release
                            | Order::Ground
                    );
                let clears = clears && !is_wild;
                let leaving = || {
                    let site = Arc::clone(&site);
                    let chunks = self.is_settled().then(|| self.at.left.clone());
                    Leaving::new(site, with.blank, scope, chunks, joins)
                };
                let beings = clears.then(|| Box::new(leaving()) as Box<dyn EntityOperation>);
                let signs = if *order == Order::Ground {
                    let mut all = self.at.clone();
                    all.signs = plots.iter().map(|(_, plot)| plot.id()).collect();
                    sign_texts(&all, area, with)
                } else {
                    sign_texts(&self.at, area, with)
                };
                let ground = Ground::new(area, with);
                let scopes = [scope, tops];
                let continues = with.continues_walls && *order == Order::Merge;
                let around = Repaint::new(site, Arc::clone(&ground), scopes, continues, signs);
                Ok(Job {
                    wanted: generated(&ground, &around, only),
                    blocks: Box::new(around),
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

/// What has to be generated before roads and plots are made in some of their chunks, or in all.
fn generated(ground: &Ground, around: &Repaint, only: Option<&BTreeSet<[i32; 2]>>) -> Vec<Wanted> {
    if !ground.is_generated() {
        return Vec::new();
    }
    let chunks = around.chunks();
    let mut chunks = chunks.unwrap_or_else(|| around.bounds().chunks().collect());
    chunks.retain(|&chunk| only.is_none_or(|only| only.contains(&place_of(chunk))));
    ground.plan(chunks, |chunk| around.written(chunk))
}

/// The ids of all beings in a file.
fn known(kept: &Kept) -> Result<HashSet<u128>, RecordError> {
    let mut all = HashSet::new();
    for being in kept.beings()? {
        all.extend(kept::ids(&being)?);
    }
    Ok(all)
}

/// How many layers of these can have blocks, about.
pub(super) fn height(blank: &Blank, [low, high]: [i32; 2]) -> u64 {
    let levels = blank.levels();
    u64::from(high.min(levels.highest).abs_diff(low.max(levels.lowest))) + 1
}

fn sign_texts(place: &Place, area: &Area, with: &Materials<'_>) -> Signs {
    let mut signs = Signs::default();
    if area.is_wild() || area.is_single() {
        return signs;
    }
    for &id in &place.signs {
        let plot = area.plots.at(id).and_then(|plot| area.plots.get(plot));
        let own = plot.filter(|plot| plot.id() == id);
        signs.put_at(with.blank.sign_place(id), own.map(with.sign));
    }
    signs
}
