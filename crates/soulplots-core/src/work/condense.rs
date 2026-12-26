//! Condensing an area: plots far out go to free places near its middle, a few at a time.
//!
//! The order stands among the works until nothing is left to move, so it goes on after a crash.
//! What moves next is worked out from the plots as they are then; nothing else is written down.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use super::begin::WorkError;
use super::transfer::Asked;
use super::{Left, Order, Place, Stage, Work};
use crate::grid::{Limits, PlotId, number};
use crate::plot::{Lot, Plot};
use crate::set::PlotNo;
use crate::view::{Area, AreaNo, View, WorkNo};

/// So many plots of an area move at once.
const MOVES: usize = 4;
/// So many chunks can wait for being saved until the next plot moves. All of them are noted.
const MOST_UNSAVED: usize = 1 << 15;

/// What lies outside of a radius around 0;0. A plot is outside if one of its ids is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outside {
    /// The plots that could move.
    pub plots: usize,
    /// Those that stay, as they lie in a cluster.
    pub in_clusters: usize,
    /// The smallest radius with places for all plots that could move.
    pub least: u32,
}

/// How far an area is condensed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Condensed {
    /// The radius that is wanted.
    pub radius: u32,
    /// How many plots have moved.
    pub moved: u32,
    /// How many are still outside.
    pub outside: Outside,
}

/// What to do for an area that is condensed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// Nothing until other works are done.
    Wait,
    /// These plots go to these ids.
    Move(Vec<(PlotNo, PlotId)>),
    /// Nothing more. What is still outside has no place inside.
    Over,
}

/// In which ring around 0;0 an id lies.
fn ring(id: PlotId) -> u32 {
    id.x.unsigned_abs().max(id.z.unsigned_abs())
}

fn square(radius: u32) -> Limits {
    let far = i32::try_from(radius).unwrap_or(i32::MAX);
    Limits::between(PlotId::new(-far, -far), PlotId::new(far, far))
}

impl Area {
    /// The plots with an id outside of a radius.
    fn far(&self, radius: u32) -> impl Iterator<Item = (PlotNo, &Plot)> {
        let is_far = move |plot: &Plot| plot.lots().iter().any(|lot| ring(lot.id()) > radius);
        self.plots.iter().filter(move |(_, plot)| is_far(plot))
    }

    fn is_in_cluster(&self, plot: &Plot) -> bool {
        let mut lots = plot.lots().iter();
        !self.clusters.is_empty() && lots.any(|lot| self.cluster_of(lot.id()).is_some())
    }

    /// How many ids within a radius no cluster has.
    fn places(&self, radius: u32) -> u64 {
        let count = |limits: Option<Limits>| limits.as_ref().map_or(0, Limits::count);
        let Some(within) = square(radius).common(self.plots.grid().limits()) else {
            return 0;
        };
        let clusters = self.clusters.iter();
        let clusters = clusters.map(|cluster| count(within.common(&cluster.limits)));
        within.count().saturating_sub(clusters.sum())
    }

    /// Looks at all plots.
    pub fn outside(&self, radius: u32) -> Outside {
        let (mut lots, mut most) = (0, 0);
        for (_, plot) in self.plots.iter() {
            if !self.is_in_cluster(plot) {
                lots += plot.lots().len() as u64;
                most = plot
                    .lots()
                    .iter()
                    .fold(most, |most, lot| most.max(ring(lot.id())));
            }
        }
        // All of them lie within `most`, so there is one at the latest.
        let least = (0..most).find(|&radius| self.places(radius) >= lots);
        let mut outside = Outside {
            least: least.unwrap_or(most),
            ..Outside::default()
        };
        for (_, plot) in self.far(radius) {
            if self.is_in_cluster(plot) {
                outside.in_clusters += 1;
            } else {
                outside.plots += 1;
            }
        }
        outside
    }

    /// Finds free places for the next plots, at most `most`: the largest first, as these find a
    /// place only while there is much room, then those nearest to the middle.
    /// `just_joined` are ids that wait.
    fn next(&self, radius: u32, most: usize, just_joined: &HashSet<PlotId>) -> Next {
        let mut far: Vec<_> = self
            .far(radius)
            .filter(|(_, plot)| !self.is_in_cluster(plot))
            .collect();
        if far.is_empty() {
            return Next::Over;
        }
        let Some(within) = square(radius).common(self.plots.grid().limits()) else {
            return Next::Over;
        };
        far.sort_unstable_by_key(|(_, plot)| (Reverse(plot.lots().len()), number(plot.id())));
        let is_locked = |id| self.locks.by(id).is_some();
        let mut taken: HashSet<PlotId> = HashSet::new();
        // Shapes nothing was found for, relative to their id.
        let mut without_place: HashSet<Vec<[i32; 2]>> = HashSet::new();
        let mut moves = Vec::new();
        let mut waits = false;
        for (plot, found) in far {
            if moves.len() >= most {
                break;
            }
            let waits_for = |lot: &Lot| is_locked(lot.id()) || just_joined.contains(&lot.id());
            if found.lots().iter().any(waits_for) {
                waits = true;
                continue;
            }
            let from = found.id();
            let shape = found.lots().iter().map(Lot::id);
            let shape: Vec<_> = shape.map(|id| [id.x - from.x, id.z - from.z]).collect();
            if without_place.contains(&shape) {
                continue;
            }
            let ids = |to: PlotId| {
                shape
                    .iter()
                    .map(move |by| PlotId::new(to.x + by[0], to.z + by[1]))
            };
            let mut is_free = |to: &PlotId| {
                let fits = ids(*to).all(|id| {
                    within.has(id)
                        && self.plots.at(id).is_none()
                        && !taken.contains(&id)
                        && self.cluster_of(id).is_none()
                });
                // The ground of a plot that was given up is still being put back.
                let is_busy = fits && ids(*to).any(is_locked);
                waits |= is_busy;
                fits && !is_busy
            };
            let place = self.plots.free_within(within).find(|to| is_free(to));
            if let Some(to) = place {
                taken.extend(ids(to));
                moves.push((plot, to));
            } else {
                without_place.insert(shape);
            }
        }
        match (moves.is_empty(), waits) {
            (false, _) => Next::Move(moves),
            (true, true) => Next::Wait,
            (true, false) => Next::Over,
        }
    }
}

impl View {
    /// Notes that the plots of an area are to be brought within a radius.
    pub fn condense(
        &mut self,
        area: AreaNo,
        radius: u32,
        by: Option<u128>,
    ) -> Result<WorkNo, WorkError> {
        self.leave_condensing(area);
        let place = self.open(area)?;
        if place.keeps_ground() {
            return Err(WorkError::Wild);
        }
        if place.is_unsure {
            return Err(WorkError::Unsure);
        }
        let at = Place {
            area: Arc::clone(&place.name),
            lots: Vec::new(),
            signs: Vec::new(),
            left: Left::default(),
        };
        let order = Order::Condense { radius, moved: 0 };
        Ok(self.add_work(Work::new(order, at, None, by)))
    }

    /// How far an area is, if it is being condensed.
    pub fn condensing(&self, area: AreaNo) -> Option<(WorkNo, Condensed)> {
        let area = self.area(area)?;
        let mut works = self.works().iter();
        works.find_map(|(number, work)| match work.order {
            Order::Condense { radius, moved } if work.at.area == area.name => {
                let outside = area.outside(radius);
                Some((
                    number,
                    Condensed {
                        radius,
                        moved,
                        outside,
                    },
                ))
            }
            _ => None,
        })
    }

    /// No further plot of an area moves; those that are on their way arrive. `None` if it is not
    /// being condensed.
    pub fn leave_condensing(&mut self, area: AreaNo) -> Option<Condensed> {
        let (number, condensed) = self.condensing(area)?;
        self.end_work(number);
        Some(condensed)
    }

    /// What to do now for a work that condenses an area.
    pub fn next_moves(&self, number: WorkNo) -> Next {
        let work = self.works().get(number);
        let Some((radius, area)) = work.and_then(|work| match work.order {
            Order::Condense { radius, .. } => Some((radius, self.find(&work.at.area)?.1)),
            _ => None,
        }) else {
            return Next::Wait;
        };
        // A crash would bring back the road between plots whose chunks are not saved since they were
        // joined. It is only made again where they lie, so they stay there until then.
        let mut just_joined = HashSet::new();
        let (mut running, mut unsaved) = (0, 0);
        for (_, work) in self.works().iter() {
            unsaved += work
                .places()
                .map(|place| place.left.unsaved.len())
                .sum::<usize>();
            if work.order == Order::Merge && work.at.area == area.name {
                just_joined.extend(work.at.lots.iter().map(|lot| lot.0));
            }
            // Those whose ground is done only wait for the disk.
            let is_going = matches!(work.order, Order::Move { .. }) && work.stage == Stage::Begun;
            running += usize::from(is_going && work.at.area == area.name);
        }
        if !area.is_open || area.is_unsure || running >= MOVES || unsaved >= MOST_UNSAVED {
            return Next::Wait;
        }
        match area.next(radius, MOVES - running, &just_joined) {
            Next::Over if running > 0 => Next::Wait,
            next => next,
        }
    }

    /// Lets the next plots move. Answers once nothing is left to do; then the work is over.
    pub fn condense_on(
        &mut self,
        number: WorkNo,
        now_ms: i64,
    ) -> Result<Option<Condensed>, WorkError> {
        let area = self
            .works()
            .get(number)
            .map(|work| Arc::clone(&work.at.area));
        let Some(area) = area.and_then(|name| Some(self.find(&name)?.0)) else {
            return Ok(None);
        };
        match self.next_moves(number) {
            Next::Wait => Ok(None),
            Next::Over => Ok(self.leave_condensing(area)),
            Next::Move(moves) => {
                let count = u32::try_from(moves.len()).unwrap_or(u32::MAX);
                for (plot, to) in moves {
                    // Its owners are told nothing, and whoever wanted all of them not of each.
                    let asked = Asked { by: None, now_ms };
                    self.bring_plot((area, plot), (area, to), asked)?;
                }
                self.count_moved(number, count);
                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Grid, Side};
    use crate::set::Plots;
    use crate::view::Cluster;

    /// Plots with these ids. Each belongs to the player whose number is its place in the list.
    fn view(ids: &[(i32, i32)]) -> (View, AreaNo) {
        let mut plots = Plots::new(Grid::new(10, 4, None).unwrap());
        for (owner, &(x, z)) in (1..).zip(ids) {
            plots
                .insert(Plot::new(PlotId::new(x, z), owner, 0))
                .unwrap();
        }
        let mut view = View::default();
        let area = view.insert(Area::new("w", "w", plots)).unwrap();
        (view, area)
    }

    fn ids(view: &View, area: AreaNo) -> Vec<(i32, i32)> {
        let plots = view.area(area).unwrap().plots.iter();
        let mut ids: Vec<_> = plots
            .flat_map(|(_, plot)| plot.lots().iter().map(|lot| (lot.id().x, lot.id().z)))
            .collect();
        ids.sort_unstable();
        ids
    }

    /// Goes on until it is over, each plot arriving at once. Answers how often plots have moved.
    fn finish(view: &mut View, number: WorkNo) -> (usize, Condensed) {
        for round in 0..100 {
            if let Some(done) = view.condense_on(number, 1).unwrap() {
                return (round, done);
            }
            let moves = view.works().iter().filter(|(other, _)| *other != number);
            let moves: Vec<_> = moves.map(|(number, _)| number).collect();
            assert!((1..=MOVES).contains(&moves.len()));
            assert_eq!(view.next_moves(number), Next::Wait);
            for work in moves {
                view.end_work(work).unwrap();
            }
        }
        panic!("it never ends");
    }

    #[test]
    fn plots_outside_come_to_the_first_free_places() {
        let (mut view, area) = view(&[(0, 0), (9, 0), (0, 1), (5, 5), (-20, 3), (7, 7), (8, 8)]);
        let outside = view.area(area).unwrap().outside(1);
        // One place in the middle is not enough for seven.
        assert_eq!((outside.plots, outside.least), (5, 1));
        let work = view.condense(area, 1, Some(4)).unwrap();
        let (rounds, done) = finish(&mut view, work);
        assert_eq!((rounds, done.moved, done.outside.plots), (2, 5, 0));
        let place = view.area(area).unwrap();
        let owner = |x, z| {
            let plot = place.plots.at(PlotId::new(x, z)).unwrap();
            place.plots.get(plot).unwrap().owners().next().unwrap()
        };
        // In the order of /plot auto, the nearest first.
        let owners = [(-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)].map(|(x, z)| owner(x, z));
        assert_eq!(owners, [4, 6, 7, 2, 5]);
        assert_eq!(view.works().iter().count(), 0);
    }

    #[test]
    fn joined_plots_keep_their_shape_and_stay_without_a_place() {
        let (mut view, area) = view(&[(0, 0), (6, 6), (6, 7), (9, 0), (9, 1), (9, 2)]);
        let plots = &mut view.area_mut(area).unwrap().plots;
        plots.join(PlotId::new(6, 6), Side::South).unwrap();
        for z in 0..2 {
            plots.join(PlotId::new(9, z), Side::South).unwrap();
        }
        let work = view.condense(area, 1, None).unwrap();
        let (_, done) = finish(&mut view, work);
        assert_eq!((done.moved, done.outside.plots), (2, 0));
        let all = ids(&view, area);
        // The large one has the first place where it fits.
        assert!((-1..=1).all(|z| all.contains(&(-1, z))), "{all:?}");
        assert!(
            all.len() == 6 && all.iter().all(|&(x, z)| x.abs() <= 1 && z.abs() <= 1),
            "{all:?}"
        );

        // Three in a row have no place between these.
        let (mut view, area) =
            self::view(&[(0, 0), (5, 0), (5, 1), (5, 2), (-1, 0), (1, 0), (4, 4)]);
        let plots = &mut view.area_mut(area).unwrap().plots;
        for z in 0..2 {
            plots.join(PlotId::new(5, z), Side::South).unwrap();
        }
        let work = view.condense(area, 1, None).unwrap();
        let (_, done) = finish(&mut view, work);
        assert_eq!((done.moved, done.outside.plots), (1, 1));
        assert!(ids(&view, area).contains(&(5, 1)));
    }

    #[test]
    fn joined_plots_wait_until_their_road_is_saved() {
        let (mut view, area) = view(&[(5, 5), (5, 6)]);
        let joins = [(PlotId::new(5, 5), Side::South)];
        let merge = view.merge(area, &joins, true, None).unwrap();
        let changed = Left {
            unsaved: [[1, 1]].into(),
            ..Left::default()
        };
        view.settle_work(merge, [changed, Left::default()]);
        let work = view.condense(area, 1, None).unwrap();
        assert_eq!(view.next_moves(work), Next::Wait);
        view.chunks_saved("w", &[[1, 1]].into(), |_| true);
        assert!(matches!(view.next_moves(work), Next::Move(_)));
    }

    #[test]
    fn clusters_are_left_alone() {
        let (mut view, area) = view(&[(5, 5), (8, 8)]);
        let at = |x, z| PlotId::new(x, z);
        let place = view.area_mut(area).unwrap();
        for (name, limits) in [
            ("far", Limits::between(at(8, 8), at(9, 9))),
            ("near", Limits::between(at(-1, 0), at(0, 1))),
        ] {
            place.add_cluster(Cluster::new(name, 1, limits)).unwrap();
        }
        let outside = place.outside(1);
        // The place in the middle belongs to a cluster.
        let expected = Outside {
            plots: 1,
            in_clusters: 1,
            least: 1,
        };
        assert_eq!(outside, expected);
        let work = view.condense(area, 1, None).unwrap();
        let (_, done) = finish(&mut view, work);
        assert_eq!((done.moved, done.outside.plots), (1, 0));
        assert_eq!(ids(&view, area), [(-1, -1), (8, 8)]);
    }

    #[test]
    fn it_waits_for_other_works_and_can_be_left() {
        let (mut view, area) = view(&[(5, 5)]);
        let work = view.condense(area, 0, None).unwrap();
        let place = view.area_mut(area).unwrap();
        place.locks.lock([PlotId::new(0, 0)], WorkNo(77)).unwrap();
        assert_eq!(view.next_moves(work), Next::Wait);
        assert_eq!(view.condense_on(work, 1), Ok(None));
        view.area_mut(area).unwrap().locks.unlock(WorkNo(77));
        assert!(matches!(view.next_moves(work), Next::Move(moves) if moves.len() == 1));
        // Another radius takes its place.
        let other = view.condense(area, 2, None).unwrap();
        assert_eq!(view.works().iter().count(), 1);
        assert_eq!(view.condense_on(other, 1), Ok(None));
        let left = view.leave_condensing(area).unwrap();
        assert_eq!((left.radius, left.moved), (2, 1));
        assert_eq!(view.leave_condensing(area), None);
        assert_eq!(view.next_moves(other), Next::Wait);
        // The plot that is on its way arrives.
        assert_eq!(view.works().iter().count(), 1);

        view.area_mut(area).unwrap().is_unsure = true;
        assert_eq!(view.condense(area, 2, None), Err(WorkError::Unsure));
    }
}
