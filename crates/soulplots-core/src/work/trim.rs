//! Which chunks of a world no plot needs, and what keeps them free while they are being removed.

use super::roads::lots_near;
use super::{Order, WorkError};
use crate::grid::{Grid, Plan, PlotId};
use crate::set::Plots;
use crate::view::{Area, AreaNo, View, WorkNo, WorldKey};

/// The chunks of a region on each axis, and the blocks of a chunk.
const CHUNKS: usize = 32;
const BLOCKS: i32 = 16;

/// The chunks of a region that can go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spare {
    /// Keeps everybody from claiming plots there, until [`View::end_trim`]. It is in no file: after a
    /// crash the plots are free again, and so are the chunks that are still there.
    pub lock: WorkNo,
    /// x and z of each. Empty if there are none, and then nothing is locked.
    pub chunks: Vec<[i32; 2]>,
}

/// The blocks of a region.
fn region([x, z]: [i32; 2]) -> Plan {
    let side = CHUNKS.cast_signed_i32() * BLOCKS;
    let min = [x, z].map(|at| at.saturating_mul(side));
    Plan {
        min,
        max: min.map(|at| at.saturating_add(side - 1)),
    }
}

/// What has to stay around a cell: the walls and roads beside it, which may be part of a merged plot,
/// and which works on it change as well.
fn with_roads(grid: &Grid, cell: Plan) -> Plan {
    let more = grid.road().saturating_add(1);
    Plan {
        min: cell.min.map(|at| at.saturating_sub(more)),
        max: cell.max.map(|at| at.saturating_add(more)),
    }
}

/// The ids nobody owns whose cells touch a part of the world or lie next to it, in their order.
pub(super) fn unowned_near(plots: &Plots, part: &Plan) -> Vec<PlotId> {
    let Some(cells) = plots.grid().cells(&part.between(0, 0)) else {
        return Vec::new();
    };
    let limits = plots.grid().limits();
    let along = |low: i32, high: i32| low.saturating_sub(1)..=high.saturating_add(1);
    let ids = along(cells.min.x, cells.max.x)
        .flat_map(|x| along(cells.min.z, cells.max.z).map(move |z| PlotId::new(x, z)));
    ids.filter(|&id| limits.has(id) && plots.at(id).is_none())
        .collect()
}

impl View {
    /// Whether chunks of the world of an area can go because they are made the same way again.
    pub fn can_trim(&self, area: AreaNo) -> Result<&Area, WorkError> {
        let place = self.area(area).filter(|area| area.is_open);
        let place = place.ok_or(WorkError::Closed)?;
        let mut beside = self.areas();
        let is_beside = |(number, other): (AreaNo, &Area)| {
            number != area && other.world.eq_ignore_ascii_case(&place.world)
        };
        if place.is_single() || place.plots.grid().extent().is_some() || beside.any(is_beside) {
            return Err(WorkError::Inside);
        }
        if place.keeps_ground() {
            return Err(WorkError::Wild);
        }
        if place.is_unsure {
            return Err(WorkError::Unsure);
        }
        Ok(place)
    }

    /// What has to stay in a part of the world of an area: claimed plots and the ground of works, each
    /// with the roads around it.
    fn needed(&self, place: &Area, part: Plan) -> impl Iterator<Item = Plan> {
        let grid = place.plots.grid();
        let claimed = lots_near(&place.plots, &part).into_iter();
        let mut stays: Vec<_> = claimed.map(|(id, _)| grid.whole_cell(id)).collect();
        for (_, work) in self.works().iter() {
            let here = work.places().filter(|at| at.area == place.name);
            stays.extend(here.flat_map(|at| work.plans(at, grid)));
        }
        let stays = stays.into_iter().map(|plan| with_roads(grid, plan));
        stays.filter(move |plan| plan.meets(&part))
    }

    /// Whether a chunk of a world is one [`trim`](Self::trim) would remove, and `chunk-processor.auto-trim`
    /// is on: then it need not be saved as long as it is as it was made.
    pub fn is_spare(&self, world: WorldKey, [x, z]: [i32; 2]) -> bool {
        let areas = self.world(world).filter(|_| self.acting.skips_untouched);
        let Some(&area) = areas.and_then(|areas| areas.first()) else {
            return false;
        };
        let min = [x, z].map(|at| at.saturating_mul(BLOCKS));
        let part = Plan {
            min,
            max: min.map(|at| at.saturating_add(BLOCKS - 1)),
        };
        let place = self.can_trim(area);
        place.is_ok_and(|place| self.needed(place, part).next().is_none())
    }

    /// The chunks of a region that touch neither a claimed plot with the roads around it nor the
    /// ground of a work. Nobody can claim a plot in the region from now on.
    pub fn trim(&mut self, area: AreaNo, at: [i32; 2]) -> Result<Spare, WorkError> {
        let place = self.can_trim(area)?;
        let part = region(at);
        let mut is_free = [[true; CHUNKS]; CHUNKS];
        for plan in self.needed(place, part) {
            let along = |axis: usize| {
                let from = plan.min[axis].max(part.min[axis]) - part.min[axis];
                let to = plan.max[axis].min(part.max[axis]) - part.min[axis];
                [from, to].map(|at| usize::try_from(at / BLOCKS).unwrap_or(0))
            };
            let ([x, to_x], [z, to_z]) = (along(0), along(1));
            for row in &mut is_free[x..=to_x] {
                row[z..=to_z].fill(false);
            }
        }
        let corner = part.min.map(|at| at.div_euclid(BLOCKS));
        let all = (0..CHUNKS).flat_map(|x| (0..CHUNKS).map(move |z| [x, z]));
        let free = all.filter(|[x, z]| is_free[*x][*z]).map(|[x, z]| {
            [
                corner[0] + x.cast_signed_i32(),
                corner[1] + z.cast_signed_i32(),
            ]
        });
        let chunks: Vec<_> = free.collect();
        let lock = self.next_work();
        if chunks.is_empty() {
            return Ok(Spare { lock, chunks });
        }
        let place = self.open(area)?;
        let mut ids = unowned_near(&place.plots, &part);
        // Where a work runs, nobody claims anything either, and its ground stays.
        ids.retain(|&id| place.locks.by(id).is_none());
        let locked = place.locks.lock(ids, lock);
        locked.map_err(|other| WorkError::Busy(other.0))?;
        self.works.skip(lock);
        Ok(Spare { lock, chunks })
    }

    /// The chunks are gone, or stay: everybody can claim plots there again.
    pub fn end_trim(&mut self, area: AreaNo, lock: WorkNo) {
        if let Some(area) = self.area_mut(area) {
            area.locks.unlock(lock);
        }
    }

    /// Makes the ground anew that nobody owns, in the chunks a region still has. Nobody can claim a plot
    /// there until that is done. `None` if it is noted already.
    pub fn renew_unowned(
        &mut self,
        area: AreaNo,
        at: [i32; 2],
        by: Option<u128>,
    ) -> Result<Option<WorkNo>, WorkError> {
        let name = &self.can_trim(area)?.name;
        let order = Order::Unowned { part: region(at) };
        let is_same = |(_, work): (WorkNo, &std::sync::Arc<super::Work>)| {
            !work.is_settled() && work.order == order && work.at.area == *name
        };
        if self.works().iter().any(is_same) {
            return Ok(None);
        }
        self.begin(area, order, Vec::new(), Vec::new(), by)
            .map(Some)
    }
}

/// Chunks of a region are few.
trait Small {
    fn cast_signed_i32(self) -> i32;
}

impl Small for usize {
    fn cast_signed_i32(self) -> i32 {
        i32::try_from(self).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulkit::testing::Rng;

    use super::*;
    use crate::grid::{Limits, Side};
    use crate::plot::Plot;
    use crate::view::{Rules, Terrain};

    fn view(size: u32, road: u32) -> (View, AreaNo) {
        let mut view = View::default();
        let plots = Plots::new(Grid::new(size, road, None).unwrap());
        let area = view.insert(Area::new("a", "a", plots)).unwrap();
        (view, area)
    }

    fn claim(view: &mut View, area: AreaNo, x: i32, z: i32) {
        let plots = &mut view.area_mut(area).unwrap().plots;
        plots.insert(Plot::new(PlotId::new(x, z), 7, 0)).unwrap();
    }

    /// Whether a block belongs to a claimed plot or a road beside one, found the slow way.
    fn is_needed(plots: &Plots, x: i32, z: i32) -> bool {
        let far = plots.grid().road() + 1;
        let near = [-far, 0, far];
        let mut around = near
            .into_iter()
            .flat_map(|by| near.map(move |other| [by, other]));
        around.any(|[by, other]| {
            let found = plots.grid().find(x + by, z + other);
            found.is_some_and(|(id, _)| plots.at(id).is_some())
        })
    }

    #[test]
    fn only_chunks_without_anything_of_a_plot_go() {
        let mut random = Rng::new(135);
        for (size, road) in [(42, 7), (3, 0), (16, 0), (30, 2), (100, 33), (300, 12)] {
            let (mut view, area) = view(size, road);
            let far = 600 / (size + road).cast_signed() + 1;
            for _ in 0..6 {
                let wide = (2 * far).cast_unsigned();
                let [x, z] = [0; 2].map(|_: i32| random.below(wide).cast_signed() - far);
                if view
                    .area(area)
                    .unwrap()
                    .plots
                    .at(PlotId::new(x, z))
                    .is_none()
                {
                    claim(&mut view, area, x, z);
                }
            }
            let plots = view.area(area).unwrap().plots.clone();
            let key = WorldKey {
                index: 0,
                generation: 0,
            };
            view.load(key, "a");
            assert!(!view.is_spare(key, [1000, 1000]), "the setting is off");
            view.acting.skips_untouched = true;
            assert!(view.is_spare(key, [1000, 1000]));
            for at in [[0, 0], [-1, 0], [0, -1], [-1, -1]] {
                let spare = view.clone().trim(area, at).unwrap();
                let first = at.map(|at| at * 32);
                for [x, z] in (0..32).flat_map(|x| (0..32).map(move |z| [x, z])) {
                    let chunk = [first[0] + x, first[1] + z];
                    let mut blocks = (0..16).flat_map(|x| (0..16).map(move |z| [x, z]));
                    let needed = blocks
                        .any(|[x, z]| is_needed(&plots, chunk[0] * 16 + x, chunk[1] * 16 + z));
                    assert_eq!(
                        !needed,
                        spare.chunks.contains(&chunk),
                        "{size} {road} {chunk:?}"
                    );
                    assert_eq!(
                        view.is_spare(key, chunk),
                        !needed,
                        "{size} {road} {chunk:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn nobody_claims_a_plot_whose_chunks_are_being_removed() {
        let (mut view, area) = view(42, 7);
        claim(&mut view, area, 1, 1);
        let before = view.works().clone();
        let spare = view.trim(area, [0, 0]).unwrap();
        assert!(!spare.chunks.is_empty() && spare.chunks.len() < 1024);
        let locks = |view: &View| {
            let locks = &view.area(area).unwrap().locks;
            [(1, 1), (2, 1), (10, 10), (30, 30)].map(|(x, z)| locks.by(PlotId::new(x, z)))
        };
        assert_eq!(
            locks(&view),
            [None, Some(spare.lock), Some(spare.lock), None]
        );
        assert!(
            view.works().is_same(&before),
            "there is nothing to write down"
        );
        let next = view.trim(area, [1, 0]).unwrap();
        assert_ne!(next.lock, spare.lock);
        view.end_trim(area, spare.lock);
        view.end_trim(area, next.lock);
        assert!(view.area(area).unwrap().locks.is_empty());
    }

    #[test]
    fn the_ground_of_works_stays_until_it_is_saved() {
        let (mut view, area) = view(42, 7);
        claim(&mut view, area, 5, 5);
        claim(&mut view, area, 6, 5);
        let joins = [(PlotId::new(5, 5), Side::East)];
        view.merge(area, &joins, true, None).unwrap();
        let claimed = view.clone().trim(area, [0, 0]).unwrap().chunks;
        let plot = view.area(area).unwrap().plots.at(PlotId::new(5, 5));
        let (merge, _) = view.works().iter().next().unwrap();
        view.end_work(merge);
        let work = view.delete(area, plot.unwrap(), None).unwrap();
        assert_eq!(view.clone().trim(area, [0, 0]).unwrap().chunks, claimed);
        let left = super::super::Left {
            unsaved: [[15, 15]].into(),
            ..Default::default()
        };
        view.settle_work(work, [left, super::super::Left::default()]);
        assert_eq!(view.clone().trim(area, [0, 0]).unwrap().chunks, claimed);
        view.end_work(work);
        assert_eq!(view.trim(area, [0, 0]).unwrap().chunks.len(), 1024);
    }

    #[test]
    fn free_ground_that_stays_is_made_anew_once() {
        let (mut view, area) = view(42, 7);
        claim(&mut view, area, 1, 1);
        let work = view.renew_unowned(area, [0, 0], None).unwrap().unwrap();
        assert_eq!(view.renew_unowned(area, [0, 0], None), Ok(None));
        let locks = &view.area(area).unwrap().locks;
        assert_eq!(locks.by(PlotId::new(1, 1)), None);
        assert_eq!(locks.by(PlotId::new(2, 1)), Some(work));
        let trimmed = view.clone().trim(area, [0, 0]).unwrap();
        assert_eq!(trimmed.chunks, [[0; 2]; 0], "one after the other");
        view.end_work(work);
        assert!(view.area(area).unwrap().locks.is_empty());
    }

    #[test]
    fn only_worlds_that_are_all_ours_lose_chunks() {
        let (view, area) = view(42, 7);
        let with = |change: &dyn Fn(&mut Area)| {
            let mut view = view.clone();
            change(view.area_mut(area).unwrap());
            view.trim(area, [0, 0]).map(|_| ())
        };
        let terrain = |terrain| {
            move |area: &mut Area| {
                area.rules = Arc::new(Rules {
                    terrain,
                    ..Rules::default()
                });
            }
        };
        assert_eq!(with(&|_| ()), Ok(()));
        assert_eq!(with(&|area| area.is_open = false), Err(WorkError::Closed));
        assert_eq!(with(&|area| area.is_unsure = true), Err(WorkError::Unsure));
        assert_eq!(with(&terrain(Terrain::All)), Err(WorkError::Wild));
        assert_eq!(with(&terrain(Terrain::Kept)), Err(WorkError::Inside));
        let limits = Limits::between(PlotId::new(1, 1), PlotId::new(4, 4));
        let part = Plots::new(Grid::new(42, 7, Some(limits)).unwrap());
        let is_part = |area: &mut Area| area.plots = part.clone();
        assert_eq!(with(&is_part), Err(WorkError::Inside));
        let mut two = view.clone();
        two.insert(Area::new("a:b", "a", part)).unwrap();
        assert_eq!(two.trim(area, [0, 0]), Err(WorkError::Inside));
    }
}
