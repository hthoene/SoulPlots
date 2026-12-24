//! A place somebody comes to, with the flags that hold there.

use soulkit::pos::BlockPos;

use crate::flag::{Flag, Flags, Value};
use crate::plot::{Plot, Standing};
use crate::set::{Place, PlotNo};
use crate::view::{Area, Here, View, WorldKey};

/// A block of a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    /// The world.
    pub world: WorldKey,
    /// The block somebody's feet are in, or what they ride.
    pub block: BlockPos,
}

/// The plot or road around a block.
#[derive(Clone, Copy)]
pub(super) struct Ground<'a> {
    pub(super) here: Here,
    pub(super) area: &'a Area,
    /// `None` on roads and on plots without an owner.
    pub(super) plot: Option<(PlotNo, &'a Plot)>,
}

impl At {
    /// Whether both are in the same plot, on roads of the same area, or in no area. Asked for each
    /// player who reaches another block.
    #[inline]
    pub fn is_alike(&self, other: &Self, view: &View) -> bool {
        self.world == other.world && view.is_same_place(self.world, self.block, other.block)
    }
}

impl<'a> Ground<'a> {
    /// `None` outside of all areas.
    #[inline]
    pub(super) fn of(view: &'a View, at: &At) -> Option<Self> {
        let here = view.here(at.world, at.block)?;
        let area = view.area(here.area)?;
        let plot = match here.place {
            Place::Plot(number) => area.plots.get(number).map(|plot| (number, plot)),
            _ => None,
        };
        Some(Self { here, area, plot })
    }

    /// What is set here, and what holds where it says nothing.
    fn flags(&self) -> (&'a Flags, &'a crate::flag::Defaults) {
        let rules = &self.area.rules;
        match (self.here.place, self.plot) {
            (Place::Road, _) => (rules.roads.flags(), &rules.roads),
            (_, Some((_, plot))) => (&plot.flags, &rules.flags),
            _ => (rules.flags.flags(), &rules.flags),
        }
    }

    #[inline]
    pub(super) fn is_on(&self, flag: Flag) -> bool {
        let (own, defaults) = self.flags();
        defaults.is_on(own, flag)
    }

    #[inline]
    pub(super) fn value(&self, flag: Flag) -> Option<&'a Value> {
        let (own, defaults) = self.flags();
        defaults.value(own, flag)
    }

    pub(super) fn choice(&self, flag: Flag) -> Option<&'static str> {
        match self.value(flag) {
            Some(Value::Choice(name)) => Some(name),
            _ => None,
        }
    }

    pub(super) fn text(&self, flag: Flag) -> Option<&'a str> {
        match self.value(flag) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// How a player belongs to the plot; nobody belongs to roads and plots without an owner.
    pub(super) fn standing(&self, player: u128) -> Standing {
        self.plot
            .map_or(Standing::Guest, |(_, plot)| plot.standing(player))
    }
}
