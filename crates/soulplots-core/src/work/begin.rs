//! Beginning works. Each method changes the plots and notes what has to follow on the ground. After
//! an error the view may be half changed; whoever changes a copy of it throws that away then.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use super::transfer::Asked;
use super::{Chunks, Component, Order, Place, Work};
use crate::flag;
use crate::grid::{Joins, Plan, PlotId, Side};
use crate::plot::Plot;
use crate::set::{ChangeError, PlotNo, Plots};
use crate::view::{Area, AreaNo, View, WorkNo};

/// Why a work cannot begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkError {
    /// The area is gone, or something is wrong with its settings or plots.
    Closed,
    /// Another work is not done with one of the plots.
    Busy(WorkNo),
    /// The plots cannot be changed like that.
    Change(ChangeError),
    /// Nobody knows what the ground was like: it is the world's own.
    Wild,
    /// Several plots that are joined cannot go elsewhere.
    Merged,
    /// The ground of one area does not fit into the other.
    Unlike,
    /// The area is only a part of its world, whose other ground is not ours.
    Inside,
    /// Nobody knows whether the ground this work restores is the one the area has.
    Unsure,
}

impl From<ChangeError> for WorkError {
    fn from(error: ChangeError) -> Self {
        Self::Change(error)
    }
}

/// Blocks along each side of the part of an area whose roads are made at once.
const PART: i32 = 512;

pub(super) type Lots = Vec<(PlotId, Joins)>;

pub(super) fn lots(plot: &Plot) -> Lots {
    let lots = plot.lots().iter();
    lots.map(|lot| (lot.id(), plot.joins(lot))).collect()
}

pub(super) fn get(plots: &Plots, plot: PlotNo) -> Result<&Plot, ChangeError> {
    plots.get(plot).ok_or(ChangeError::Gone)
}

impl View {
    /// An area whose plots can be changed.
    pub(super) fn open(&mut self, area: AreaNo) -> Result<&mut Area, WorkError> {
        let area = self.area_mut(area).filter(|area| area.is_open);
        area.ok_or(WorkError::Closed)
    }

    /// The lots of a plot nobody works on.
    pub(super) fn idle(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
    ) -> Result<(&mut Area, Lots), WorkError> {
        let area = self.open(area)?;
        let lots = lots(get(&area.plots, plot)?);
        area.check_idle(&lots)?;
        Ok((area, lots))
    }

    pub(super) fn begin(
        &mut self,
        area: AreaNo,
        order: Order,
        lots: Lots,
        signs: Vec<PlotId>,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let place = self.open(area)?;
        let restores = order.restores_ground() || (place.is_single() && order == Order::Ground);
        if place.is_unsure && restores {
            return Err(WorkError::Unsure);
        }
        let at = Place {
            area: Arc::clone(&place.name),
            lots,
            signs,
            left: Chunks::new(),
        };
        Ok(self.add_work(Work::new(order, at, None, by)))
    }

    /// Puts the untouched ground back on a plot. It counts as unfinished again.
    pub fn clear(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let (place, lots) = self.idle(area, plot)?;
        if place.keeps_ground() {
            return Err(WorkError::Wild);
        }
        place
            .plots
            .change(plot, |plot| plot.flags.remove(flag::DONE))?;
        let base = get(&place.plots, plot)?.id();
        self.begin(area, Order::Clear, lots, vec![base], by)
    }

    /// Makes the ground of a whole area, which has to have an end. Its plots keep their owners and
    /// stay joined.
    pub fn make_ground(&mut self, area: AreaNo, by: Option<u128>) -> Result<WorkNo, WorkError> {
        let place = self.open(area)?;
        if place.keeps_ground() {
            return Err(WorkError::Wild);
        }
        if let Some(work) = place.locks.any() {
            return Err(WorkError::Busy(work));
        }
        let plots = place.plots.iter();
        let done = plots.filter(|(_, plot)| plot.flags.get(flag::DONE).is_some());
        for number in done.map(|(number, _)| number).collect::<Vec<_>>() {
            place
                .plots
                .change(number, |plot| plot.flags.remove(flag::DONE))?;
        }
        self.begin(area, Order::Ground, Vec::new(), Vec::new(), by)
    }

    /// Writes down the ground of a single plot, which nobody can change until that is done. Nothing
    /// happens if that has begun already.
    pub fn note_ground(&mut self, area: AreaNo, by: Option<u128>) -> Result<(), WorkError> {
        let place = self.open(area)?;
        let id = place.plots.grid().limits().min;
        let lots = vec![(id, place.plots.joins(id).unwrap_or_default())];
        if let Err(why) = place.check_idle(&lots) {
            let WorkError::Busy(work) = why else {
                return Err(why);
            };
            let work = self.works().get(work);
            let is_it = work.is_some_and(|work| work.order == Order::Note);
            return if is_it { Ok(()) } else { Err(why) };
        }
        self.begin(area, Order::Note, lots, Vec::new(), by)
            .map(drop)
    }

    /// Gives up a plot and puts its untouched ground back.
    pub fn delete(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let (place, lots) = self.idle(area, plot)?;
        let gone = place.plots.remove(plot)?;
        self.begin(area, Order::Delete, lots, vec![gone.id()], by)
    }

    /// Gives up a plot and leaves what is built on it; only the roads between joined ones return.
    pub fn release(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let (place, lots) = self.idle(area, plot)?;
        let gone = place.plots.remove(plot)?;
        self.begin(area, Order::Release, lots, vec![gone.id()], by)
    }

    /// Gives a plot, with all of its lots, another owner.
    pub fn give(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        owner: u128,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let (place, lots) = self.idle(area, plot)?;
        place.plots.change(plot, |plot| plot.set_owner(owner))?;
        let base = get(&place.plots, plot)?.id();
        self.begin(area, Order::Signs, lots, vec![base], by)
    }

    /// Joins plots with their neighbours at these sides. With `has_ground` the roads between them
    /// go. Whose they are does not matter here.
    pub fn merge(
        &mut self,
        area: AreaNo,
        joins: &[(PlotId, Side)],
        has_ground: bool,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        self.merge_after(area, joins, has_ground, by, None)
    }

    /// The same where another work may still be under way. The roads go when that is done, and until
    /// then its plots stay locked by it.
    pub fn merge_after(
        &mut self,
        area: AreaNo,
        joins: &[(PlotId, Side)],
        has_ground: bool,
        by: Option<u128>,
        before: Option<WorkNo>,
    ) -> Result<WorkNo, WorkError> {
        let flags = Arc::clone(&self.foreign);
        let place = self.open(area)?;
        let mut bases = BTreeMap::new();
        for id in joins.iter().flat_map(|&(id, side)| [id, id.next(side)]) {
            let plot = place.plots.at(id).ok_or(ChangeError::Unowned(id))?;
            let plot = get(&place.plots, plot)?;
            bases.entry(plot.id()).or_insert_with(|| lots(plot));
        }
        let signs = bases.keys().copied().collect();
        let mut lots: Lots = bases.into_values().flatten().collect();
        lots.sort_unstable_by_key(|lot| lot.0);
        place.check_idle_but(&lots, before)?;
        for &(id, side) in joins {
            place.plots.join_with(id, side, &flags)?;
        }
        let order = if has_ground {
            Order::Merge
        } else {
            Order::Signs
        };
        self.begin(area, order, lots, signs, by)
    }

    /// Makes each lot of a merged plot a plot of its own. With `has_ground` the roads between
    /// them return.
    pub fn unlink(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        has_ground: bool,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let (place, lots) = self.idle(area, plot)?;
        place.plots.unlink(plot)?;
        let signs = lots.iter().map(|lot| lot.0).collect();
        let order = if has_ground {
            Order::Unlink
        } else {
            Order::Signs
        };
        self.begin(area, order, lots, signs, by)
    }

    /// Gives a component of a plot other blocks. That the text can be read is up to the caller,
    /// with [`parse_blocks`](super::parse_blocks).
    pub fn set_component(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        component: Component,
        (blocks, seed): (&str, u64),
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let (_, lots) = self.idle(area, plot)?;
        let blocks = blocks.into();
        let order = Order::Set {
            component,
            blocks,
            seed,
        };
        self.begin(area, order, lots, Vec::new(), by)
    }

    /// Gives a plot another biome.
    pub fn set_biome(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        biome: &str,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let (_, lots) = self.idle(area, plot)?;
        self.begin(area, Order::Biome(biome.into()), lots, Vec::new(), by)
    }

    /// Puts a schematic on a plot, given by the name of its file.
    pub fn paste(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        file: &str,
        asked: Asked,
    ) -> Result<WorkNo, WorkError> {
        let (_, lots) = self.idle(area, plot)?;
        let (file, seed) = (file.into(), self.seed(asked));
        let order = Order::Paste { file, seed };
        self.begin(area, order, lots, Vec::new(), asked.by)
    }

    /// Makes the roads in these parts of an area anew, with so many layers of air above them. Those
    /// for which that is noted already are passed over.
    pub fn make_roads(
        &mut self,
        area: AreaNo,
        parts: &[Plan],
        height: u32,
        by: Option<u128>,
    ) -> Result<usize, WorkError> {
        let place = self.open(area)?;
        if place.is_wild() {
            return Err(WorkError::Wild);
        }
        let name = Arc::clone(&place.name);
        let works = self
            .works()
            .iter()
            .filter_map(|(_, work)| match work.order {
                Order::Roads { part, .. } if !work.is_settled() && work.at.area == name => {
                    Some((part.min, part.max))
                }
                _ => None,
            });
        let waiting: HashSet<_> = works.collect();
        let is_new = |part: &&Plan| !waiting.contains(&(part.min, part.max));
        let parts: Vec<_> = parts.iter().filter(is_new).collect();
        for &&part in &parts {
            let order = Order::Roads { part, height };
            self.begin(area, order, Vec::new(), Vec::new(), by)?;
        }
        Ok(parts.len())
    }

    /// Lays the roads and walls of an area that has an end into the landscape. What is on its plots
    /// stays.
    pub fn lay_roads(&mut self, area: AreaNo, by: Option<u128>) -> Result<usize, WorkError> {
        let extent = self.open(area)?.plots.grid().extent();
        let extent = extent.ok_or(WorkError::Inside)?;
        let [low, high] = [extent.min, extent.max].map(|at| at.map(|at| at.div_euclid(PART)));
        let parts = (low[0]..=high[0]).flat_map(|x| {
            (low[1]..=high[1]).map(move |z| [x, z].map(|at| at.saturating_mul(PART)))
        });
        let parts = parts.map(|corner| Plan {
            min: [0, 1].map(|axis| corner[axis].max(extent.min[axis])),
            max: [0, 1].map(|axis| corner[axis].saturating_add(PART - 1).min(extent.max[axis])),
        });
        self.make_roads(area, &parts.collect::<Vec<_>>(), 0, by)
    }

    /// Forgets all roads of an area that still have to be made, but those that are being made now.
    pub fn leave_roads(&mut self, area: AreaNo, is_begun: impl Fn(WorkNo) -> bool) -> usize {
        let Some(name) = self.area(area).map(|area| Arc::clone(&area.name)) else {
            return 0;
        };
        let works = self.works().iter().filter(|(number, work)| {
            let is_road = matches!(work.order, Order::Roads { .. });
            is_road && !work.is_settled() && work.at.area == name && !is_begun(*number)
        });
        let waiting: Vec<_> = works.map(|(number, _)| number).collect();
        for &number in &waiting {
            self.end_work(number);
        }
        waiting.len()
    }

    /// Puts wall tops and signs around ids that were claimed just now.
    pub fn frame(
        &mut self,
        area: AreaNo,
        ids: &[PlotId],
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let place = self.open(area)?;
        let joins = |&id: &PlotId| (id, place.plots.joins(id).unwrap_or_default());
        let lots: Lots = ids.iter().map(joins).collect();
        place.check_idle(&lots)?;
        self.begin(area, Order::Frame, lots, ids.to_vec(), by)
    }
}

impl Area {
    pub(super) fn check_idle(&self, lots: &[(PlotId, Joins)]) -> Result<(), WorkError> {
        self.check_idle_but(lots, None)
    }

    /// The same if one work does not count.
    fn check_idle_but(
        &self,
        lots: &[(PlotId, Joins)],
        but: Option<WorkNo>,
    ) -> Result<(), WorkError> {
        let mut busy = lots.iter().filter_map(|lot| self.locks.by(lot.0));
        busy.find(|work| Some(*work) != but)
            .map_or(Ok(()), |work| Err(WorkError::Busy(work)))
    }
}
