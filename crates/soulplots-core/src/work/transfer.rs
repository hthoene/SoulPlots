//! Bringing plots elsewhere, and backups of them: the works for which ground lies in files.

use std::sync::Arc;

use super::begin::{WorkError, get, lots};
use super::{Left, Order, Place, Work};
use crate::flag;
use crate::grid::PlotId;
use crate::plot::{More, Plot};
use crate::set::{ChangeError, PlotNo};
use crate::view::{Area, AreaNo, View, WorkNo};

/// Who wants a work, and when.
#[derive(Clone, Copy, Debug)]
pub struct Asked {
    /// The player; `None` for the console.
    pub by: Option<u128>,
    /// In milliseconds since 1970.
    pub now_ms: i64,
}

/// A plot nobody works on.
struct Source {
    area: Arc<str>,
    plot: Plot,
}

impl Source {
    fn place(&self) -> Place {
        place(&self.area, &self.plot)
    }

    /// The plot with its base at another id.
    fn at(&self, id: PlotId) -> Plot {
        let from = self.plot.id();
        let by = [id.x.saturating_sub(from.x), id.z.saturating_sub(from.z)];
        self.plot.shifted(by)
    }
}

fn place(area: &Arc<str>, plot: &Plot) -> Place {
    Place {
        area: Arc::clone(area),
        lots: lots(plot),
        signs: vec![plot.id()],
        left: Left::default(),
    }
}

/// The [shape](Place::shape) of the plot at an id, or of that id alone if nobody owns it.
pub fn shape_at(area: &Area, id: PlotId) -> u64 {
    let plot = area.plots.at(id).and_then(|plot| area.plots.get(plot));
    let plot = plot.map(|plot| place(&area.name, plot));
    let alone = || Place {
        area: Arc::clone(&area.name),
        lots: vec![(id, <_>::default())],
        signs: Vec::new(),
        left: Left::default(),
    };
    plot.unwrap_or_else(alone).shape()
}

impl View {
    /// What the ids of beings are made of. No two works have the same.
    pub(super) fn seed(&self, asked: Asked) -> u64 {
        asked.now_ms.cast_unsigned() ^ u64::from(self.next_work().0).rotate_right(20)
    }

    fn source(&mut self, (area, plot): (AreaNo, PlotNo)) -> Result<Source, WorkError> {
        let (area, _) = self.idle(area, plot)?;
        Ok(Source {
            area: Arc::clone(&area.name),
            plot: get(&area.plots, plot)?.clone(),
        })
    }

    /// Whether the ground of plots fits into another area.
    fn check_alike(&self, one: AreaNo, two: AreaNo) -> Result<(), WorkError> {
        let grid = |area| self.area(area).map(|area| *area.plots.grid());
        let sizes = |area| grid(area).map(|grid| (grid.size(), grid.road()));
        if one == two || sizes(one) == sizes(two) {
            Ok(())
        } else {
            Err(WorkError::Unlike)
        }
    }

    /// Puts a plot where nobody owns anything yet.
    fn settle(&mut self, area: AreaNo, plot: Plot) -> Result<Place, WorkError> {
        let area: &mut Area = self.open(area)?;
        let free = plot.lots().iter().map(|lot| (lot.id(), <_>::default()));
        let free: Vec<_> = free.collect();
        area.check_idle(&free)?;
        let mut goal = place(&area.name, &plot);
        area.plots.insert(plot)?;
        // The roads between them were nobody's.
        goal.lots = free;
        Ok(goal)
    }

    /// Copies a plot to unowned ids, the first of which is `to`. Whoever asks owns the copy; for the
    /// console the owners are the same. Name, home, ratings and comments stay behind.
    pub fn copy_plot(
        &mut self,
        from: (AreaNo, PlotNo),
        to: (AreaNo, PlotId),
        asked: Asked,
    ) -> Result<WorkNo, WorkError> {
        self.check_alike(from.0, to.0)?;
        let source = self.source(from)?;
        let mut copy = source.at(to.1);
        copy.edit_more(More::keep_flags);
        copy.claimed_ms = asked.now_ms;
        if let Some(player) = asked.by {
            copy.set_owner(player);
            copy.flags.remove(flag::SERVER_PLOT);
        }
        let goal = self.settle(to.0, copy)?;
        let mut at = source.place();
        at.signs.clear();
        let seed = self.seed(asked);
        let order = Order::Copy { seed };
        Ok(self.add_work(Work::new(order, at, Some(goal), asked.by)))
    }

    /// Brings a plot that is not merged to an unowned id, with everything that belongs to it.
    pub fn move_plot(
        &mut self,
        from: (AreaNo, PlotNo),
        to: (AreaNo, PlotId),
        asked: Asked,
    ) -> Result<WorkNo, WorkError> {
        let place = self.open(from.0)?;
        if !place.keeps_ground() && get(&place.plots, from.1)?.is_merged() {
            return Err(WorkError::Merged);
        }
        self.bring_plot(from, to, asked)
    }

    /// The same for any plot. A merged one needs all ids of its shape there.
    pub(super) fn bring_plot(
        &mut self,
        from: (AreaNo, PlotNo),
        to: (AreaNo, PlotId),
        asked: Asked,
    ) -> Result<WorkNo, WorkError> {
        self.check_alike(from.0, to.0)?;
        if self.open(from.0)?.keeps_ground() {
            return Err(WorkError::Wild);
        }
        let source = self.source(from)?;
        if (from.0, source.plot.id()) == to {
            return Err(ChangeError::Taken(to.1).into());
        }
        let order = Order::Move {
            seed: self.seed(asked),
        };
        let place = self.open(from.0)?;
        if place.is_unsure && order.restores_ground() {
            return Err(WorkError::Unsure);
        }
        place.plots.remove(from.1)?;
        let goal = self.settle(to.0, source.at(to.1))?;
        Ok(self.add_work(Work::new(order, source.place(), Some(goal), asked.by)))
    }

    /// Exchanges two plots that are not merged, with everything that belongs to them.
    pub fn swap_plots(
        &mut self,
        one: (AreaNo, PlotNo),
        two: (AreaNo, PlotNo),
        asked: Asked,
    ) -> Result<WorkNo, WorkError> {
        self.check_alike(one.0, two.0)?;
        let sources = [self.source(one)?, self.source(two)?];
        if sources.iter().any(|source| source.plot.is_merged()) {
            return Err(WorkError::Merged);
        }
        if one == two {
            return Err(ChangeError::Taken(sources[0].plot.id()).into());
        }
        for (area, plot) in [one, two] {
            self.open(area)?.plots.remove(plot)?;
        }
        let [first, second] = &sources;
        self.settle(one.0, second.at(first.plot.id()))?;
        self.settle(two.0, first.at(second.plot.id()))?;
        let seed = self.seed(asked);
        let order = Order::Swap { seed };
        let goal = Some(second.place());
        Ok(self.add_work(Work::new(order, first.place(), goal, asked.by)))
    }

    /// Makes a backup of a plot.
    pub fn save_plot(
        &mut self,
        area: AreaNo,
        plot: PlotNo,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        let (_, lots) = self.idle(area, plot)?;
        let work = self.begin(area, Order::Save, lots, Vec::new(), by)?;
        self.keep_backup(work);
        Ok(work)
    }

    /// Brings back the ground of a backup, given by the name of its file. `lots` are the ids of a plot,
    /// or one that nobody owns. That their shape is that of the backup is up to the caller. With the
    /// [seed](crate::backup::Backup::seed) of ground that came here, only beings that are `missing` come.
    pub fn load_plot(
        &mut self,
        area: AreaNo,
        id: PlotId,
        file: &str,
        missing: Option<u64>,
        asked: Asked,
    ) -> Result<WorkNo, WorkError> {
        let place = self.open(area)?;
        let plot = place.plots.at(id).and_then(|plot| place.plots.get(plot));
        let lots = plot.map_or_else(|| vec![(id, <_>::default())], lots);
        place.check_idle(&lots)?;
        let order = Order::Load {
            file: file.into(),
            seed: missing.unwrap_or_else(|| self.seed(asked)),
            only_missing: missing.is_some(),
        };
        self.begin(area, order, lots, Vec::new(), asked.by)
    }
}
