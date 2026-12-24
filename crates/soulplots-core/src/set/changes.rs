//! Changing plots. Every change goes through here and keeps all tables in step. An error changes
//! nothing.

use super::cells::MOST;
use super::{PlotNo, Plots, index};
use crate::flag::ForeignFlags;
use crate::grid::{PlotId, Side, number};
use crate::plot::{Lot, Plot};

/// Why something cannot be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeError {
    /// There is no such plot, or no longer.
    Gone,
    /// The area has no such id.
    Outside(PlotId),
    /// This id has an owner already.
    Taken(PlotId),
    /// This id has no owner.
    Unowned(PlotId),
    /// Another plot has this name.
    NameTaken(PlotNo),
    /// The two are joined there already.
    Joined,
    /// Together they have more members than a plot can have.
    TooManyMembers,
    /// The ids or joins of a plot were exchanged. They change only by joining and unlinking.
    Shape,
    /// No numbers are left until the server starts again: 16 million plots were claimed.
    Full,
}

/// Two plots became one, or one got another join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Joined {
    /// The plot that has both now.
    pub plot: PlotNo,
    /// The one that is gone; `None` if both belonged to the same one before.
    pub gone: Option<PlotNo>,
}

impl Plots {
    /// Puts in a plot: a claimed one, or one from a file. All of its ids have to be free.
    pub fn insert(&mut self, plot: Plot) -> Result<PlotNo, ChangeError> {
        for lot in plot.lots() {
            if !self.grid().limits().has(lot.id()) {
                return Err(ChangeError::Outside(lot.id()));
            }
            if self.at(lot.id()).is_some() {
                return Err(ChangeError::Taken(lot.id()));
            }
        }
        self.check_name(&plot, None)?;
        self.add(plot)
    }

    /// Changes members, flags, owner, name and the like. The result is that of `edit`.
    pub fn change<R>(
        &mut self,
        plot: PlotNo,
        edit: impl FnOnce(&mut Plot) -> R,
    ) -> Result<R, ChangeError> {
        let old = self.get(plot).ok_or(ChangeError::Gone)?;
        let mut new = old.clone();
        let result = edit(&mut new);
        let shape = |plot: &Plot| {
            let lots = plot.lots().iter();
            lots.map(|lot| (lot.id(), lot.joins())).collect::<Vec<_>>()
        };
        if (old.is_merged() || new.is_merged() || old.id() != new.id()) && shape(old) != shape(&new)
        {
            return Err(ChangeError::Shape);
        }
        self.check_name(&new, Some(plot))?;
        self.replace(plot, Some(new));
        Ok(result)
    }

    /// Takes out a whole plot: its ids are free then.
    pub fn remove(&mut self, plot: PlotNo) -> Result<Plot, ChangeError> {
        self.replace(plot, None).ok_or(ChangeError::Gone)
    }

    /// Joins the plot with this id with its neighbour at a side. Both have to have an owner; whose
    /// they are does not matter here.
    pub fn join(&mut self, id: PlotId, side: Side) -> Result<Joined, ChangeError> {
        self.join_with(id, side, &ForeignFlags::default())
    }

    /// The same where other plugins have described flags, whose lists become one.
    pub fn join_with(
        &mut self,
        id: PlotId,
        side: Side,
        flags: &ForeignFlags,
    ) -> Result<Joined, ChangeError> {
        let number = |id| self.at(id).ok_or(ChangeError::Unowned(id));
        let (one, two) = (number(id)?, number(id.next(side))?);
        let get = |number| self.get(number).ok_or(ChangeError::Gone);
        let (first, second) = (get(one)?, get(two)?);
        if first.lot(id).is_some_and(|lot| lot.joins().has(side)) {
            return Err(ChangeError::Joined);
        }
        let other = (one != two).then_some(second);
        let plot = first
            .joined(id, side, other, self.grid(), flags)
            .map_err(|_| ChangeError::TooManyMembers)?;
        let is_second = other.is_some_and(|other| other.id() == plot.id());
        let (kept, gone) = if is_second { (two, one) } else { (one, two) };
        let gone = other.map(|_| gone);
        if let Some(gone) = gone {
            self.replace(gone, None);
        }
        self.replace(kept, Some(plot));
        Ok(Joined { plot: kept, gone })
    }

    /// Makes each lot of a merged plot a plot of its own again. The first one keeps the number,
    /// the name and the home.
    pub fn unlink(&mut self, plot: PlotNo) -> Result<Vec<PlotNo>, ChangeError> {
        let old = self.get(plot).ok_or(ChangeError::Gone)?;
        if !old.is_merged() {
            return Ok(vec![plot]);
        }
        let mut alone = old.unlinked();
        let first = alone.remove(0);
        if alone.len() > (MOST - self.next) as usize {
            return Err(ChangeError::Full);
        }
        self.replace(plot, Some(first));
        let mut numbers = vec![plot];
        for plot in alone {
            numbers.push(self.add(plot)?);
        }
        Ok(numbers)
    }

    fn add(&mut self, plot: Plot) -> Result<PlotNo, ChangeError> {
        if self.next == MOST {
            return Err(ChangeError::Full);
        }
        let number = PlotNo(self.next);
        self.next += 1;
        self.replace(number, Some(plot));
        Ok(number)
    }

    /// Whether no other plot has this one's name.
    fn check_name(&self, plot: &Plot, own: Option<PlotNo>) -> Result<(), ChangeError> {
        let other = plot.alias().and_then(|alias| self.named(alias));
        match other {
            Some(other) if Some(other) != own => Err(ChangeError::NameTaken(other)),
            _ => Ok(()),
        }
    }

    /// Puts a plot in the place of another one, and changes in each table only what differs.
    fn replace(&mut self, plot: PlotNo, new: Option<Plot>) -> Option<Plot> {
        let entry = plot.0 as usize;
        let old = self.all.entry(entry).take();
        let is_gone = new.is_none();
        self.counts.change(old.as_ref(), new.as_ref());

        let owners =
            |plot: &Option<Plot>| -> Vec<u128> { plot.iter().flat_map(Plot::owners).collect() };
        let (before, after) = (owners(&old), owners(&new));
        for (these, others, is_in) in [(&before, &after, false), (&after, &before, true)] {
            for owner in these.iter().filter(|owner| !others.contains(owner)) {
                self.owners.put(index::owner(*owner), plot.0, is_in);
            }
        }

        let name = |plot: &Option<Plot>| plot.as_ref()?.alias().map(index::name);
        let (before, after) = (name(&old), name(&new));
        if before != after {
            for (name, is_in) in [(before, false), (after, true)] {
                if let Some(name) = name {
                    self.names.put(name, plot.0, is_in);
                }
            }
        }

        let lots = |plot: &Option<Plot>| plot.as_ref().map_or(0, |plot| plot.lots().len());
        self.lots = self.lots - lots(&old) + lots(&new);
        self.len = self.len - usize::from(old.is_some()) + usize::from(new.is_some());
        let parts = |plot: &Plot, lot: &Lot| (lot.id(), plot.joins(lot));
        for lot in old.iter().flat_map(Plot::lots) {
            if new.as_ref().is_none_or(|new| new.lot(lot.id()).is_none()) {
                self.cells.put(lot.id(), None);
                self.taken.put(number(lot.id()), false);
            }
        }
        if let Some(new) = &new {
            for lot in new.lots() {
                let known = old.as_ref().and_then(|old| {
                    let lot = old.lot(lot.id())?;
                    Some(parts(old, lot))
                });
                let (id, joins) = parts(new, lot);
                if known != Some((id, joins)) {
                    self.cells.put(id, Some((plot.0, joins)));
                    self.taken.put(number(id), true);
                    self.reach = self.reach.max(self.grid().reach(id));
                }
            }
        }

        *self.all.entry(entry) = new;
        if is_gone {
            self.all.tidy(entry, Option::is_none);
        }
        old
    }
}
