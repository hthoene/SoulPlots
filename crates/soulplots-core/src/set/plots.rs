//! Finding plots.

use super::cells::Cells;
use super::counts::Counts;
use super::free::{KNOWN, Taken};
use super::index::{self, Index};
use super::tree::Tree;
use crate::flag::FlagSet;
use crate::grid::{Grid, Joins, Limits, PlotId, nth, runs};
use crate::plot::Plot;

/// The number of a plot in its [`Plots`], until the server stops. It stays the same when the plot
/// changes and is never given to another one. Of two plots that are joined it is that of the one
/// with the lower base.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlotNo(pub(super) u32);

impl PlotNo {
    /// The number itself.
    pub const fn number(self) -> u32 {
        self.0
    }
}

/// What a block belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// No cell of this area.
    Outside,
    /// The road, walls included.
    Road,
    /// A plot without an owner.
    Unowned(PlotId),
    /// This plot, the former road inside a merged one included.
    Plot(PlotNo),
}

/// All plots of an area. See [the module](super).
#[derive(Clone, Debug)]
pub struct Plots {
    grid: Grid,
    pub(super) all: Tree<Option<Plot>>,
    pub(super) cells: Cells,
    pub(super) owners: Index,
    pub(super) names: Index,
    pub(super) taken: Taken,
    pub(super) counts: Counts,
    /// The number of the next new plot.
    pub(super) next: u32,
    pub(super) len: usize,
    pub(super) lots: usize,
    /// How far from the middle of the world plots have ever reached; it never shrinks.
    pub(super) reach: i32,
}

impl Plots {
    /// No plots yet.
    pub fn new(grid: Grid) -> Self {
        Self {
            grid,
            all: Tree::default(),
            cells: Cells::default(),
            owners: Index::default(),
            names: Index::default(),
            taken: Taken::default(),
            counts: Counts::default(),
            next: 0,
            len: 0,
            lots: 0,
            reach: 0,
        }
    }

    /// Where the plots lie.
    pub const fn grid(&self) -> &Grid {
        &self.grid
    }

    /// How many there are, a merged one counted once.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether nobody owns anything here.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// How many ids are claimed, each one of a merged plot counted.
    pub const fn lots(&self) -> usize {
        self.lots
    }

    /// How many blocks from the middle of the world the farthest cell lies that has had an owner
    /// since the start.
    pub const fn reach(&self) -> i32 {
        self.reach
    }

    /// What a block belongs to. Its height does not matter.
    #[inline]
    pub fn place(&self, x: i32, z: i32) -> Place {
        self.find(x, z).map_or(Place::Outside, |(_, place)| place)
    }

    /// The same with the cell it lies in; `None` outside.
    #[inline]
    pub fn find(&self, x: i32, z: i32) -> Option<(PlotId, Place)> {
        let (id, part) = self.grid.find(x, z)?;
        let place = match self.cells.get(id) {
            Some((plot, joins)) if joins.has(part) => Place::Plot(PlotNo(plot)),
            None if part == crate::grid::Part::Plot => Place::Unowned(id),
            _ => Place::Road,
        };
        Some((id, place))
    }

    /// The plot with this number; `None` if it was given up or joined with another one.
    #[inline]
    pub fn get(&self, plot: PlotNo) -> Option<&Plot> {
        self.all.get(plot.0 as usize)?.as_ref()
    }

    /// The plot that has this id.
    pub fn at(&self, id: PlotId) -> Option<PlotNo> {
        self.cells.get(id).map(|(plot, _)| PlotNo(plot))
    }

    /// Which parts of the road around it belong to an id; `None` if nobody owns it.
    pub(crate) fn joins(&self, id: PlotId) -> Option<Joins> {
        self.cells.get(id).map(|(_, joins)| joins)
    }

    /// All plots, the longest known first.
    pub fn iter(&self) -> impl Iterator<Item = (PlotNo, &Plot)> {
        self.iter_from(0)
    }

    /// The same from a [number](PlotNo::number) on, whether there still is a plot with it or not.
    pub fn iter_from(&self, number: u32) -> impl Iterator<Item = (PlotNo, &Plot)> {
        let all = self.all.iter_from(number as usize);
        all.filter_map(|(number, plot)| {
            let number = u32::try_from(number).ok()?;
            Some((PlotNo(number), plot.as_ref()?))
        })
    }

    /// The plots a player owns or owns a part of. Those of the server belong to nobody.
    pub fn of(&self, owner: u128) -> impl Iterator<Item = (PlotNo, &Plot)> {
        let numbers = self.owners.get(index::owner(owner)).map(PlotNo);
        numbers.filter_map(|number| Some((number, self.get(number)?)))
    }

    /// The plot with this name; upper and lower case do not matter.
    pub fn named(&self, alias: &str) -> Option<PlotNo> {
        let is_it = |number: &PlotNo| {
            let name = self.get(*number).and_then(Plot::alias);
            name.is_some_and(|name| name.to_lowercase() == alias.to_lowercase())
        };
        self.names.get(index::name(alias)).map(PlotNo).find(is_it)
    }

    /// The ids nobody owns, in the order of `/plot auto`. The first one is found quickly however
    /// many are taken; whether work still runs there, [`Locks`](crate::view::Locks) say.
    pub fn free(&self) -> impl Iterator<Item = PlotId> {
        self.free_within(*self.grid.limits())
    }

    /// The same for ids between others, which have to be some of the area's.
    pub fn free_within(&self, limits: Limits) -> impl Iterator<Item = PlotId> {
        let places = runs(limits).flat_map(move |run| {
            let (known, far) = (run.start..run.end.min(KNOWN), run.start.max(KNOWN)..run.end);
            let mut from = known.start;
            let known = std::iter::from_fn(move || {
                let place = self.taken.first(from..known.end)?;
                from = place + 1;
                Some(place)
            });
            known.chain(far.filter(|&place| self.cells.get(nth(place)).is_none()))
        });
        places.map(nth)
    }

    /// The flags that are set at one plot at least.
    pub fn used(&self) -> FlagSet {
        self.counts.flags()
    }

    /// Whether some plot denies somebody.
    pub fn has_denied(&self) -> bool {
        self.counts.has_denied()
    }
}
