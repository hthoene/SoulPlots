//! A single plot, whose ground was there before it.

use super::*;

#[test]
fn a_single_plot_gets_the_ground_back_that_was_there() {
    let mut random = Rng::new(132);
    for sides in [[11, 19], [16, 16], [1, 3]] {
        let mut ground = Ground::single(sides, &mut random);
        let area = ground.area;
        let one = id(1, 1);
        let all = ground.content();
        let was = Ground::plain(ground.look(&[one]));
        assert_eq!(was.1.len(), 4);
        let plots = &mut ground.view.area_mut(area).unwrap().plots;
        let plot = plots.insert(Plot::new(one, 7, 0)).unwrap();
        let clear = ground.view.clone().clear(area, plot, None);
        assert_eq!(clear, Err(WorkError::Unsure));
        let regen = ground.view.clone().make_ground(area, None);
        assert_eq!(regen, Err(WorkError::Unsure));

        assert_eq!(ground.view.note_ground(area, None), Ok(()));
        assert_eq!(ground.view.note_ground(area, None), Ok(()));
        let works: Vec<_> = ground.view.works().iter().map(|(work, _)| work).collect();
        let [note] = works[..] else {
            panic!("{works:?}");
        };
        let clear = ground.view.clone().clear(area, plot, None);
        assert_eq!(clear, Err(WorkError::Busy(note)));
        ground.prepare(note);
        assert!(ground.jobs(note).is_empty() && ground.content() == all);
        let file = Keeper::path(&ground.kept(Which::Here));
        ground.originals().put("W:a", &file).unwrap();
        ground.view.end_work(note);
        let place = ground.view.area_mut(area).unwrap();
        place.is_unsure = false;
        let kept = Kept::open(&ground.originals().path("w:a"), &ground.tables).unwrap();
        assert!(kept.is_of(ground.view.area(area).unwrap()));

        for order in 0..3 {
            ground.furnish(one, &mut random);
            let work = match order {
                0 => ground.view.clear(area, plot, None),
                1 => ground.view.make_ground(area, None),
                _ => ground.view.delete(area, plot, None),
            };
            let work = work.unwrap();
            ground.crash_often(work, &mut random);
            ground.view.end_work(work);
            assert!(ground.content() == all, "{sides:?}, order {order}");
            let now = Ground::plain(ground.look(&[one]));
            assert_same(&now, &was, "the ground from before");
        }

        // One that goes elsewhere takes its own beings along.
        let grid = *ground.blank.grid();
        let other = Area::new("w:b", "w", Plots::new(grid));
        let other = ground.view.insert(other).unwrap();
        let plots = &mut ground.view.area_mut(area).unwrap().plots;
        let plot = plots.insert(Plot::new(one, 7, 0)).unwrap();
        ground.furnish(one, &mut random);
        let work = ground.view.move_plot((area, plot), (other, one), ASKED);
        let work = work.unwrap();
        ground.prepare(work);
        let mut here = ground.jobs(work).swap_remove(0);
        ground.go_job(&mut here, usize::MAX, &mut random).unwrap();
        assert!(ground.content() == all, "{sides:?}, moved");
        let now = Ground::plain(ground.look(&[one]));
        assert_same(&now, &was, "the ground from before");
    }
}
