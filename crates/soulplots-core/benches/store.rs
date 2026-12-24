//! T12 and T13: reading and saving 100,000 plots.

#[path = "../tests/landscape/mod.rs"]
#[allow(dead_code, reason = "the other benchmarks need the rest of it")]
mod landscape;

use std::hint::black_box;
use std::path::PathBuf;
use std::sync::Arc;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use landscape::view;
use soulkit::testing::folder;
use soulkit_protect::State;
use soulplots_core::flag::Reading;
use soulplots_core::grid::{Grid, nth};
use soulplots_core::plot::Plot;
use soulplots_core::store::{Closed, Plan, Planned, Store};
use soulplots_core::view::{AreaNo, Rules, View};

const PLOTS: u64 = 100_000;

#[allow(clippy::panic, reason = "a benchmark may stop")]
fn open(folder: PathBuf) -> Store {
    let store = Store::new(Arc::new(State::new(View::default())), folder, |problem| {
        panic!("{problem:?}")
    });
    let area = Planned {
        name: "plots".into(),
        world: "plots".into(),
        grid: Grid::new(42, 7, None).ok(),
        rules: Arc::new(Rules::default()),
        is_sound: true,
    };
    let plan = Plan {
        areas: &[area],
        is_whole: true,
    };
    let problems = store.load(&(), plan, &Reading::default());
    assert_eq!(problems, []);
    store
}

#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn storing(c: &mut Criterion) {
    let mut group = c.benchmark_group("store");
    group.sample_size(10);
    let folder = folder("bench-store");
    let store = open(folder.clone());
    let (landscape, number) = view(PLOTS);
    let filled: Result<(), Closed> = store.change(&(), |view| {
        let plots = &landscape.area(number).ok_or(Closed)?.plots;
        area(view).plots = plots.clone();
        Ok(())
    });
    filled.expect("an open area");
    while store.save(0).expect("a disk") {}
    let len = std::fs::metadata(folder.join("plots.log")).map_or(0, |file| file.len());
    println!("{len} bytes for {PLOTS} plots");

    group.bench_function("read_100000", |b| {
        b.iter_batched(|| folder.clone(), open, BatchSize::PerIteration);
    });
    // What a claim costs in the tick, and what the background has to do for it.
    let mut place = PLOTS;
    let mut claim = || {
        place += 1;
        let plot = Plot::new(nth(place), u128::from(place), 0);
        let claimed = store.change(&(), |view| {
            area(view).plots.insert(plot).map_err(|_| Closed)
        });
        black_box(claimed.expect("a free place"));
    };
    group.bench_function("claim_100000", |b| b.iter(&mut claim));
    while store.save(0).expect("a disk") {}
    group.bench_function("save_one_of_100000", |b| {
        b.iter_batched(
            &mut claim,
            |()| store.save(0).expect("a disk"),
            BatchSize::PerIteration,
        );
    });
    group.finish();
}

/// The only area.
#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn area(view: &mut View) -> &mut soulplots_core::view::Area {
    let first: Option<AreaNo> = view.areas().map(|(number, _)| number).next();
    view.area_mut(first.expect("an area")).expect("an area")
}

criterion_group!(benches, storing);
criterion_main!(benches);
