//! Plots that went elsewhere, until their ground is on the disk.

use super::*;

#[test]
fn a_plot_that_went_elsewhere_stays_locked_until_it_is_on_the_disk() {
    let mut random = Rng::new(195);
    let mut ground = Ground::new(5, 7);
    let area = ground.area;
    let [from, to] = [id(0, 0), id(1, 1)];
    let plots = &mut ground.view.area_mut(area).unwrap().plots;
    let plot = plots.insert(Plot::new(from, 7, 0)).unwrap();
    let place = |ground: &Ground, id| {
        let [x, z] = ground.blank.grid().plot(id).min;
        [f64::from(x) + 1.5, 11.0, f64::from(z) + 1.5]
    };
    let being = |uuid, pos, tags: &[&str]| {
        let tags = tags.iter().map(|tag| Tag::String((*tag).to_owned()));
        let data = Compound::from_iter([(Box::from("Tags"), Tag::List(tags.collect()))]);
        Entity {
            uuid,
            pos,
            data: EncodedCompound::new(&data).unwrap(),
        }
    };
    let [old, new] = [from, to].map(|id| place(&ground, id));
    *ground.world.all_entities() = vec![being(1, old, &[]), being(2, new, &[])];
    let work = (ground.view.move_plot((area, plot), (area, to), ASKED)).unwrap();
    ground.prepare(work);
    assert!(ground.go(work, usize::MAX, &mut random));
    let ids = |ground: &mut Ground| -> Vec<_> {
        let all = ground.world.all_entities().iter();
        let mut ids: Vec<_> = all.map(|being| being.uuid).collect();
        ids.sort_unstable();
        ids
    };
    let [came] = ids(&mut ground)[..] else {
        panic!("{:?}", ids(&mut ground));
    };
    assert!(came > 2);

    ground
        .view
        .land_work(work, [[[0, 0]].into(), [[1, 1]].into()]);
    let locks = |ground: &Ground| {
        let locks = &ground.view.area(area).unwrap().locks;
        [from, to].map(|id| locks.by(id))
    };
    assert_eq!(locks(&ground), [Some(work); 2]);
    let is_done = |ground: &Ground| ground.view.area(area).unwrap().locks.has_landed(work);
    assert!(is_done(&ground));

    // What it has brought has gone over the wall, somebody else's has come, and the server crashes.
    let mut beside = new;
    beside[0] += 8.0;
    let design = being(4, new, &["soulplots_design"]);
    *ground.world.all_entities() = vec![being(came, beside, &[]), being(3, new, &[]), design];
    let text = ground.view.works().get(work).unwrap().write().unwrap();
    ground.view.end_work(work);
    assert_eq!(locks(&ground), [None; 2]);
    let again = Work::read(&text).unwrap();
    assert_eq!(again.stage, Stage::Landed);
    ground.view.restore_work(work, again).unwrap();
    assert_eq!(locks(&ground), [Some(work); 2]);
    // It writes again.
    assert!(!is_done(&ground));
    assert!(ground.go(work, usize::MAX, &mut random));
    assert_eq!(ids(&mut ground), [3, came]);
}
