//! What is missing of the ground a plot has got from a file, because the server crashed before it was
//! on the disk.
//!
//! Nobody can tell a being that was lost from one somebody has taken away since. So this only counts;
//! whether anything is brought back is up to a person.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use souledit_core::common::section::SectionContent;
use souledit_core::common::shared::Failure;
use souledit_core::engine::RecordError;
use souledit_core::op::{ColumnOperation, EntityOperation, Reach, Within};
use souledit_core::world::{Entity, OldWorld};
use soulkit::pos::{BlockBox, ChunkPos};

use super::begin::lots;
use super::job::{Job, JobError, height};
use super::kept::{self, Kept};
use super::laying::{Laying, far_around};
use super::natural::Ground;
use super::repaint::{HEIGHTS, Repaint, inside};
use super::sign::Signs;
use super::site::{Scope, Site};
use crate::blank::{Blank, Cover};
use crate::grid::PlotId;
use crate::view::Area;

/// What is not there of the ground a plot has got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    /// Chunks that look as if nothing had come, although something did.
    pub chunks: usize,
    /// Beings, without those that go by themselves, such as items that lie around.
    pub beings: usize,
    /// How many of these there were.
    pub of: usize,
}

/// What a comparison has found, once it is over.
#[derive(Clone, Debug, Default)]
pub struct Comparison(Arc<Counts>);

#[derive(Debug, Default)]
struct Counts {
    chunks: AtomicUsize,
    beings: Mutex<(usize, usize)>,
}

impl Comparison {
    /// What is missing.
    pub fn missing(&self) -> Missing {
        let beings = self.0.beings.lock().unwrap_or_else(PoisonError::into_inner);
        Missing {
            chunks: self.0.chunks.load(Ordering::Relaxed),
            beings: beings.0,
            of: beings.1,
        }
    }
}

/// Compares plots with the ground they have got from a file, by a work with this seed. Blocks stay
/// as they are. The beings that are not there come back if `brings` says so.
pub(super) fn compare(
    site: Arc<Site>,
    (kept, seed): (Arc<Kept>, u64),
    blank: Arc<Blank>,
    is_wild: bool,
    brings: bool,
) -> Result<(Job, Comparison), JobError> {
    let comparison = Comparison::default();
    let (from, to) = (kept.corner(), site.ground().min());
    let by = [to.x - from.x, to.z - from.z];
    let mut coming = kept::shifted(kept.beings()?, by, kept.ground(), seed)?;
    let mut wrong = None;
    coming.retain(|being| {
        kept::stays(being).unwrap_or_else(|error| {
            wrong = Some(error);
            false
        })
    });
    if let Some(error) = wrong {
        return Err(error.into());
    }
    let size = site.count(Scope::Whole) * height(&blank, HEIGHTS);
    let nothing = [Scope::Signs; 2];
    let around = Repaint::new(
        Arc::clone(&site),
        Ground::plain(&blank),
        nothing,
        false,
        Signs::default(),
    );
    let laying = Laying::new(around, Arc::clone(&site), Arc::clone(&blank), kept, by);
    let job = Job {
        blocks: Box::new(Comparing {
            laying,
            site: Arc::clone(&site),
            blank,
            is_wild,
            found: comparison.clone(),
        }),
        beings: Some(Box::new(Returning {
            site,
            coming,
            brings,
            there: Vec::new(),
            found: comparison.clone(),
        })),
        size,
        wanted: Vec::new(),
    };
    Ok((job, comparison))
}

impl Area {
    /// Compares a plot as it is now with the ground it has got from a file, by a work with this seed.
    /// Changes nothing. `None` if there is no plot. That its shape is that of the ground is up to the
    /// caller.
    pub fn compare_arrival(
        &self,
        id: PlotId,
        kept: (Arc<Kept>, u64),
        blank: Arc<Blank>,
    ) -> Result<Option<(Job, Comparison)>, JobError> {
        let plot = self.plots.at(id).and_then(|plot| self.plots.get(plot));
        let Some(plot) = plot else {
            return Ok(None);
        };
        let site = Arc::new(Site::new(&self.plots, &lots(plot)));
        let is_wild = self.is_wild() || self.is_single() || self.is_natural();
        compare(site, kept, blank, is_wild, false).map(Some)
    }
}

/// Counts the chunks in which nothing is but untouched ground, although the file has something there.
#[derive(Debug)]
struct Comparing {
    laying: Laying,
    site: Arc<Site>,
    blank: Arc<Blank>,
    /// How its untouched ground looks is not in the settings.
    is_wild: bool,
    found: Comparison,
}

impl ColumnOperation for Comparing {
    fn bounds(&self) -> BlockBox {
        self.laying.bounds()
    }

    fn chunks(&self) -> Option<Vec<ChunkPos>> {
        self.laying.chunks()
    }

    fn reach(&self) -> Reach {
        self.laying.reach()
    }

    fn failure(&self) -> Option<&Failure> {
        self.laying.failure()
    }

    fn compute(&self, at: ChunkPos, old: &dyn OldWorld, new: &mut [SectionContent]) {
        let set = inside(&self.site.columns(at));
        if set.is_empty() || self.is_wild {
            return;
        }
        let heights = new.iter().map(|section| section.y);
        let mut came: Vec<_> = heights.map(SectionContent::keep).collect();
        self.laying.compute(at, old, &mut came);
        let mut has_come = false;
        for came in &came {
            let place = at.section(came.y);
            let Some(old) = old.section(place) else {
                continue;
            };
            let mut blank = SectionContent::keep(came.y);
            self.blank.fill_as(Cover::Plot, place, &set, &mut blank);
            let mut blocks = set.iter();
            if blocks.any(|block| old.blocks.get(block) != blank.blocks.get(block)) {
                return;
            }
            let mut blocks = set.iter();
            has_come |= blocks.any(|block| came.blocks.get(block) != blank.blocks.get(block));
        }
        self.found
            .0
            .chunks
            .fetch_add(has_come.into(), Ordering::Relaxed);
    }
}

/// Counts the beings that are not there, and brings them if it shall.
#[derive(Debug)]
struct Returning {
    site: Arc<Site>,
    coming: Vec<Entity>,
    brings: bool,
    there: Vec<Entity>,
    found: Comparison,
}

impl EntityOperation for Returning {
    fn within(&self) -> Within {
        Within::Blocks(far_around(&self.site))
    }

    fn found(&mut self, entities: Vec<Entity>) {
        self.there = entities;
    }

    fn removed(&mut self) -> Result<Vec<Entity>, RecordError> {
        let mut there = HashSet::new();
        for being in std::mem::take(&mut self.there) {
            there.extend(kept::ids(&being)?);
        }
        let of = self.coming.len();
        let mut missing = Vec::new();
        for being in std::mem::take(&mut self.coming) {
            // One that rode has got off if only the mount is gone.
            if !kept::ids(&being)?.iter().any(|id| there.contains(id)) {
                missing.push(being);
            }
        }
        let counts = &self.found.0.beings;
        *counts.lock().unwrap_or_else(PoisonError::into_inner) = (missing.len(), of);
        self.coming = missing;
        Ok(Vec::new())
    }

    fn added(&mut self) -> Result<Vec<Entity>, RecordError> {
        let coming = std::mem::take(&mut self.coming);
        Ok(if self.brings { coming } else { Vec::new() })
    }
}
