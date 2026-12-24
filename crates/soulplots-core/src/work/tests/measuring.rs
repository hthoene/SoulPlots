//! How much work is in a plot.

use super::*;

#[test]
fn the_work_in_a_plot_is_measured_from_its_blocks() {
    let mut ground = Ground::new(5, 3);
    let area = ground.area;
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    plots.insert(Plot::new(id(0, 0), 7, 0)).unwrap();
    let measure = |ground: &Ground| {
        let place = ground.view.area(area).unwrap();
        let plot = place.plots.at(id(0, 0)).unwrap();
        let plot = place.plots.get(plot).unwrap();
        let blank = Arc::clone(&ground.blank);
        let (measuring, measured) = Measuring::new(place, plot, blank, &ground.tables);
        for chunk in measuring.chunks().unwrap() {
            let mut new: Vec<_> = SECTIONS.map(with_biomes).collect();
            measuring.compute(chunk, &ground.world, &mut new);
        }
        measured.values()
    };
    let untouched = measure(&ground);
    // Its floor is open to the sky; the world ends below it.
    assert_eq!((untouched.means[0], untouched.means[1]), (0, 100));
    assert_eq!(untouched.spreads, [0; 5]);
    // A block that stands free in the middle, another one on the road beside.
    let Plan { min, .. } = ground.plots().grid().plot(id(0, 0));
    let andesite = ground.state("andesite");
    let at = |x: i32, y: i32| BlockPos::new(min[0] + x, y, min[1] + 2);
    ground.world.set_state(at(2, FLOOR + 3), andesite);
    ground.world.set_state(at(-2, FLOOR + 3), andesite);
    let built = measure(&ground);
    // One change, six faces and one kind of block more in one of 25 columns.
    let more = |metric: usize| built.means[metric] - untouched.means[metric];
    assert_eq!([0, 1, 2, 3, 4].map(more), [4, 24, 4, -4, 4]);
    assert_eq!(built.spreads[0], 19);
}
