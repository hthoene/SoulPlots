//! What a crash has taken of ground that came to a plot.

use super::*;

#[test]
fn what_a_crash_has_taken_of_a_copied_plot_is_counted_and_comes_back() {
    let mut random = Rng::new(9);
    let mut ground = Ground::new(40, 7);
    let area = ground.area;
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    let plot = plots.insert(Plot::new(id(0, 0), 7, 0)).unwrap();
    ground.furnish(id(0, 0), &mut random);
    let before = ground.world.clone();
    let work = ground.view.copy_plot((area, plot), (area, id(1, 1)), ASKED);
    let work = work.unwrap();
    assert!(ground.go(work, usize::MAX, &mut random));
    let seed = ground.view.end_work(work).unwrap().order.seed().unwrap();
    let compare = |ground: &mut Ground| {
        let path = Keeper::path(&ground.kept(Which::Here));
        let kept = Arc::new(Kept::open(&path, &ground.tables).unwrap());
        let place = ground.view.area(area).unwrap();
        let blank = Arc::clone(&ground.blank);
        let compared = place.compare_arrival(id(1, 1), (kept, seed), blank);
        let (mut job, comparison) = compared.unwrap().unwrap();
        let was = (ground.content(), ground.world.all_entities().clone());
        ground.go_job(&mut job, usize::MAX, &mut Rng::new(1));
        let now = (ground.content(), ground.world.all_entities().clone());
        let is_same = now == was;
        assert!(is_same);
        comparison.missing()
    };
    let complete = compare(&mut ground);
    assert_eq!((complete.chunks, complete.beings), (0, 0));

    // A chunk of the goal is as before, and all beings of the goal are gone.
    let plan = ground.blank.grid().plot(id(1, 1));
    let lost = ChunkPos::new((plan.min[0] + 20) >> 4, (plan.min[1] + 20) >> 4);
    let mut content: Vec<_> = SECTIONS.map(with_biomes).collect();
    before.clone().read(lost, &mut content).unwrap();
    ground.world.write(lost, &content).unwrap();
    let all = ground.world.all_entities().clone();
    let is_there = |being: &Entity| {
        let at = being.block();
        (plan.min[0]..=plan.max[0]).contains(&at.x) && (plan.min[1]..=plan.max[1]).contains(&at.z)
    };
    ground.world.all_entities().retain(|being| !is_there(being));
    let missing = compare(&mut ground);
    assert_eq!((missing.chunks, missing.of), (1, complete.of));
    assert!(missing.beings == missing.of && missing.of > 0);

    // What is there does not come twice, and the blocks stay as they are.
    for _ in 0..2 {
        let blocks = ground.content();
        let load = ground
            .view
            .load_plot(area, id(1, 1), "x", Some(seed), ASKED);
        let load = load.unwrap();
        ground.view.prepared_work(load);
        assert!(ground.go(load, usize::MAX, &mut random));
        ground.view.end_work(load);
        let is_same = ground.content() == blocks;
        assert!(is_same);
        let ids = |all: &[Entity]| -> std::collections::BTreeSet<_> {
            all.iter().map(|being| being.uuid).collect()
        };
        let now = ground.world.all_entities().clone();
        assert_eq!((now.len(), ids(&now)), (all.len(), ids(&all)));
    }
}
