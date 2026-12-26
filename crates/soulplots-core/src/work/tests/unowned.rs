//! The ground nobody owns becomes new, and nothing of a plot changes.

use super::super::unowned::owned;
use super::*;

#[test]
fn ground_nobody_owns_is_made_anew_beside_plots_that_stay() {
    let grounds = [0, 1, 2, 3, 6, 7].map(|road| (road, 5));
    side_by_side((300..).zip(grounds), |(seed, (road, size))| {
        let mut random = Rng::new(seed);
        let mut ground = Ground::new(size, road);
        let area = ground.area;
        for x in 0..2 {
            let plots = &mut ground.view.area_mut(area).unwrap().plots;
            plots.insert(Plot::new(id(x, 1), 7, 0)).unwrap();
            let work = ground.view.frame(area, &[id(x, 1)], None).unwrap();
            ground.finish_any(work, &mut random);
        }
        let joins = [(id(0, 1), Side::East)];
        let work = ground.view.merge(area, &joins, true, None).unwrap();
        ground.finish(work, &mut random);

        let grid = *ground.blank.grid();
        let stays = [id(0, 1), id(1, 1)].map(|id| owned(&grid, id));
        let is_owned = |x: i32, z: i32| {
            stays.iter().any(|Plan { min, max }| {
                (min[0]..=max[0]).contains(&x) && (min[1]..=max[1]).contains(&z)
            })
        };
        // All kinds of ground are built on, those of the plot, its roads and walls included.
        let mut wanted = ground.content();
        let andesite = ground.state("andesite");
        for (at, state, ..) in &mut wanted {
            if random.below(5) == 0 {
                ground.world.set_state(*at, andesite);
                if is_owned(at.x, at.z) {
                    *state = andesite;
                }
            }
        }
        let [low, high] = edges(&grid);
        let being = |uuid: u128, x: i32, z: i32| Entity {
            uuid,
            pos: [f64::from(x) + 0.5, 11.0, f64::from(z) + 0.5],
            data: EncodedCompound::new(&Compound::new()).unwrap(),
        };
        let plot = grid.plot(id(1, 1)).min;
        *ground.world.all_entities() = vec![
            being(1, plot[0], plot[1]),
            being(2, high, high),
            being(3, low, high),
        ];
        // Signs of the plots have texts, which the world of the test loses with a set block.
        for (at, state, _, data) in &mut wanted {
            if *state == andesite {
                *data = None;
            } else if is_owned(at.x, at.z) {
                data.clone_from(&sign_at(&ground, *at));
            }
        }

        // The regions around the middle.
        for at in [[-1, -1], [-1, 0], [0, -1], [0, 0]] {
            let work = ground.view.renew_unowned(area, at, None).unwrap().unwrap();
            let written = ground.view.works().get(work).unwrap().write().unwrap();
            let read = Work::read(&written).unwrap();
            assert_eq!(read.order, ground.view.works().get(work).unwrap().order);
            // Stopped in the middle and done again.
            ground.go(work, 1, &mut random);
            ground.finish_any(work, &mut random);
        }
        let found = ground.content();
        for (found, wanted) in found.iter().zip(&wanted) {
            assert_eq!(found, wanted, "a road of {road}");
        }
        let left: Vec<_> = ground.world.all_entities().iter().map(|e| e.uuid).collect();
        assert_eq!(left, [1]);
    });
}

fn sign_at(ground: &Ground, at: BlockPos) -> Option<EncodedCompound> {
    let old = souledit_core::world::OldWorld::section(&ground.world, at.section()).unwrap();
    let data = old.block_entities.iter().find(|e| e.block == at.index());
    data.map(|e| e.data.clone())
}

#[test]
fn whoever_claims_free_ground_before_it_is_on_the_disk_does_not_get_the_old_one() {
    let mut random = Rng::new(385);
    let mut ground = Ground::new(40, 7);
    let area = ground.area;
    let claim = |ground: &mut Ground, id| {
        let plots = &mut ground.view.area_mut(area).unwrap().plots;
        plots.insert(Plot::new(id, 7, 0)).unwrap();
    };
    let [before, since] = [id(1, 1), id(2, 1)];
    claim(&mut ground, before);
    let andesite = ground.state("andesite");
    let places = [before, since].map(|id| {
        let [x, z] = ground.blank.grid().plot(id).min;
        BlockPos::new(x + 1, 15, z + 1)
    });
    for at in places {
        ground.world.set_state(at, andesite);
    }
    let old = ground.world.clone();
    let work = ground.view.renew_unowned(area, [0, 0], None).unwrap();
    let work = work.unwrap();
    assert!(ground.go(work, usize::MAX, &mut random));
    assert_eq!(places.map(|at| ground.name(at)), ["andesite", "air"]);
    let left = places.map(|at| [at.x >> 4, at.z >> 4]);
    let left = [left.into_iter().collect(), Chunks::new()];
    ground.view.settle_work(work, left);
    claim(&mut ground, since);

    let text = ground.view.works().get(work).unwrap().write().unwrap();
    ground.world = old;
    ground.view.end_work(work);
    let work_again = Work::read(&text).unwrap();
    ground.view.restore_work(work, work_again).unwrap();
    let locks = &ground.view.area(area).unwrap().locks;
    assert_eq!([before, since].map(|id| locks.by(id)), [None, Some(work)]);
    assert!(ground.go(work, usize::MAX, &mut random));
    assert_eq!(places.map(|at| ground.name(at)), ["andesite", "air"]);
}
