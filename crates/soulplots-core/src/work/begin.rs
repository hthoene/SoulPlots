//! Beginning works. Each method changes the plots and notes what has to follow on the ground. After
//! an error the view may be half changed; whoever changes a copy of it throws that away then.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{Component, Order, Work};
use crate::flag;
use crate::grid::{Joins, PlotId, Side};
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
}

impl From<ChangeError> for WorkError {
    fn from(error: ChangeError) -> Self {
        Self::Change(error)
    }
}

type Lots = Vec<(PlotId, Joins)>;

fn lots(plot: &Plot) -> Lots {
    let lots = plot.lots().iter();
    lots.map(|lot| (lot.id(), plot.joins(lot))).collect()
}

fn get(plots: &Plots, plot: PlotNo) -> Result<&Plot, ChangeError> {
    plots.get(plot).ok_or(ChangeError::Gone)
}

impl View {
    /// An area whose plots can be changed.
    fn open(&mut self, area: AreaNo) -> Result<&mut Area, WorkError> {
        let area = self.area_mut(area).filter(|area| area.is_open);
        area.ok_or(WorkError::Closed)
    }

    /// The lots of a plot nobody works on.
    fn idle(&mut self, area: AreaNo, plot: PlotNo) -> Result<(&mut Area, Lots), WorkError> {
        let area = self.open(area)?;
        let lots = lots(get(&area.plots, plot)?);
        area.check_idle(&lots)?;
        Ok((area, lots))
    }

    fn begin(
        &mut self,
        area: AreaNo,
        order: Order,
        lots: Lots,
        signs: Vec<PlotId>,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let area = Arc::clone(&self.open(area)?.name);
        Ok(self.add_work(Work {
            area,
            order,
            lots,
            signs,
            by,
            unsaved: None,
        }))
    }

    /// Puts the untouched ground back on a plot. It counts as unfinished again.
    pub fn clear(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let (place, lots) = self.idle(area, plot)?;
        if place.is_wild() {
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
        if place.is_wild() {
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
        let order = if gone.is_merged() {
            Order::Release
        } else {
            Order::Frame
        };
        self.begin(area, order, lots, vec![gone.id()], by)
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
        place.check_idle(&lots)?;
        for &(id, side) in joins {
            place.plots.join(id, side)?;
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
    fn check_idle(&self, lots: &[(PlotId, Joins)]) -> Result<(), WorkError> {
        let mut busy = lots.iter().filter_map(|lot| self.locks.by(lot.0));
        busy.next()
            .map_or(Ok(()), |work| Err(WorkError::Busy(work)))
    }
}
