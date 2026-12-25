//! Speed of finding, deciding and changing with 10 and with 100,000 plots.

#[path = "../tests/landscape/mod.rs"]
mod landscape;

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use landscape::{KEY, owner, places, plot, plots, view};
use souledit_core::common::state::{DataVersion, StateId, StateInfo, StateTableBuilder};
use soulkit::pos::BlockPos;
use soulkit_protect::testing::Doors;
use soulkit_protect::{Action, Blast, BlockState, Case, Catalog, State, Subject, What, ask};
use soulplots_core::decide::Protection;
use soulplots_core::flag::{self, Flag, Flags, Kind, Reading, Value};
use soulplots_core::grid::nth;
use soulplots_core::plot::{Plot, Role};
use soulplots_core::view::{Area, View};
use soulplots_core::visit::At;

const PLOTS: u64 = 100_000;
const PLACES: usize = 1 << 16;
/// About as many states of blocks as the game has.
const STATES: u32 = 30_000;

/// The next place on each call.
fn next(places: &[BlockPos], at: &mut usize) -> BlockPos {
    *at = (*at + 1) % places.len();
    places[*at]
}

/// T3 and T5.
#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn finding(c: &mut Criterion) {
    let mut group = c.benchmark_group("find");
    for count in [10, PLOTS] {
        let (view, area) = view(count);
        let plots = &view.area(area).expect("the area").plots;
        for (name, near) in [("around_players", true), ("anywhere", false)] {
            let places = places(count, PLACES, near);
            let mut at = 0;
            group.bench_function(format!("{name}_{count}"), |b| {
                b.iter(|| {
                    let at = next(&places, &mut at);
                    plots.place(at.x, at.z)
                });
            });
        }
        // 100 players take turns; each has kept where it was last.
        let places = places(count, 100, true);
        let mut players: Vec<_> = places.iter().map(|&at| (at, view.here(KEY, at))).collect();
        let mut at = 0;
        group.bench_function(format!("step_{count}"), |b| {
            b.iter(|| {
                at += 1;
                let (from, last) = &mut players[at % 100];
                *from = from.offset([if at / 100 % 2 == 0 { 1 } else { -1 }, 0, 0]);
                let here = view.here(KEY, *from);
                let is_other = here != *last;
                *last = here;
                is_other
            });
        });
        // As the handler asks: both ends of the step are looked up.
        let mut places = places.clone();
        group.bench_function(format!("step_asked_{count}"), |b| {
            b.iter(|| {
                at += 1;
                let from = places[at % 100];
                let to = from.offset([if at / 100 % 2 == 0 { 1 } else { -1 }, 0, 0]);
                places[at % 100] = to;
                let at = |block| At { world: KEY, block };
                at(from).is_alike(&at(to), &view)
            });
        });
    }
    group.finish();
}

/// Plots with 100 members and each flag that can be set, whose lists name every second block.
#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn full(count: u64) -> View {
    let mut states = StateTableBuilder::new(DataVersion(1));
    for first in (0..STATES).step_by(30) {
        let name = format!("minecraft:block_{first}");
        let info = |state| StateInfo {
            text: format!("{name}[state={state}]"),
            ..StateInfo::default()
        };
        let id = StateId::new(first).expect("a small number");
        let added = states.add_block(&name, id, id, (0..30).map(info));
        added.expect("a new block");
    }
    let states = states.finish().expect("a table");
    let half: Vec<_> = (0..STATES)
        .step_by(60)
        .map(|first| format!("block_{first}"))
        .collect();
    let half = half.join(",");
    let reading = Reading {
        states: Some(&states),
        ..Reading::default()
    };
    let mut flags = Flags::default();
    for flag in Flag::all().filter(|&flag| !flag.is_internal() && flag != flag::SERVER_PLOT) {
        let text = match flag.kind() {
            Kind::Switch | Kind::Until => "true",
            Kind::Choice(all) => all[0][0],
            Kind::Blocks => &half,
            Kind::TwoTexts => r#""one" "two""#,
            _ => "5",
        };
        let value = Value::parse(flag.kind(), text, &reading).expect("its own text");
        assert!(flags.set(flag, value));
    }
    let mut all = plots(0);
    for place in 0..count {
        let mut plot = plot(place);
        for member in 0..100 {
            let member = u128::from(place * 1000 + member) << 64;
            plot.members.put(member, Role::Added).expect("room");
        }
        for (flag, value) in flags.iter() {
            assert!(plot.flags.set(flag, value));
        }
        all.insert(plot).expect("it is free");
    }
    let mut view = View::default();
    let area = Area::new("plots", "plots", all);
    view.insert(area).expect("the only one");
    view.load(KEY, "plots");
    view
}

/// T4: everything between an event and its answer.
fn deciding(c: &mut Criterion) {
    const FULL: u64 = 10_000;
    let state = State::new(view(PLOTS).0);
    let full = State::new(full(FULL));
    let catalog = State::new(Catalog::new(&Doors(STATES)).0);
    let nobody = |_: u128| false;
    let mut group = c.benchmark_group("decide");
    for (name, near, state, plots) in [
        ("around_players", true, &state, PLOTS),
        ("anywhere", false, &state, PLOTS),
        ("all_flags", true, &full, FULL),
        ("all_flags_anywhere", false, &full, FULL),
    ] {
        let places = places(plots, PLACES, near);
        let (mut at, mut number) = (0, 0);
        group.bench_function(format!("player_{name}"), |b| {
            b.iter(|| {
                number = (number + 7919) % STATES;
                let block = BlockState(number);
                let halves = catalog.read().halves(block, next(&places, &mut at));
                let view = state.read();
                let ground = Protection::new(&view, black_box(KEY), &nobody)?;
                let mut case = Case::new(Action::Break, What::Block(block));
                let who = || Subject::Player(1);
                Some(ask::all(&ground, &mut case, halves.as_slice(), who))
            });
        });
        group.bench_function(format!("piston_{name}"), |b| {
            b.iter(|| {
                let view = state.read();
                let ground = Protection::new(&view, black_box(KEY), &nobody)?;
                let from = next(&places, &mut at);
                let mut case = Case::new(Action::PushBlock, What::Nothing).from(from);
                let moved = [from.offset([1, 0, 0]), from.offset([2, 0, 0])];
                let who = || Subject::Place(from);
                Some(ask::all(&ground, &mut case, &moved, who))
            });
        });
    }
    let places = places(PLOTS, PLACES, true);
    let mut at = 0;
    group.bench_function("explosion_1000_blocks", |b| {
        b.iter(|| {
            let view = state.read();
            let ground = Protection::new(&view, black_box(KEY), &nobody)?;
            let from = next(&places, &mut at);
            let mut case = Case::new(Action::Explode(Blast::Other), What::Nothing).from(from);
            let blocks: [BlockPos; 1000] = std::array::from_fn(|i| {
                let i = i32::try_from(i).unwrap_or(0);
                from.offset([i % 10 - 5, i / 100 - 5, i / 10 % 10 - 5])
            });
            let mut stays = 0;
            let who = || Subject::Unknown;
            let answer = ask::each(&ground, &mut case, &blocks, who, |_| stays += 1);
            Some((answer, stays))
        });
    });
    group.finish();
}

/// Each time until the change counts, with everything the old state gives back.
#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn changing(c: &mut Criterion) {
    let (view, area) = view(PLOTS);
    let state = State::new(view);
    let edit = |change: &dyn Fn(&mut Area)| {
        let done = state.change(&(), |view| {
            let mut next = view.clone();
            change(next.area_mut(area).ok_or(())?);
            Ok::<_, ()>((next, ()))
        });
        done.expect("the area is there");
    };
    let mut group = c.benchmark_group("change");
    let mut at = 0;
    let mut place = || {
        at = (at + 7919) % PLOTS;
        at
    };
    group.bench_function("flag", |b| {
        b.iter(|| {
            let place = place();
            let text = Value::Text(place.to_string().into());
            edit(&|area| {
                let number = area.plots.at(nth(place)).expect("a plot");
                let set = |plot: &mut Plot| assert!(plot.flags.set(flag::GREETING, text.clone()));
                area.plots.change(number, set).expect("a plot");
            });
        });
    });
    group.bench_function("give_up_and_claim_again", |b| {
        b.iter(|| {
            // One that stands alone.
            let place = place() / 8 * 8 + 3;
            edit(&|area| {
                if let Some(number) = area.plots.at(nth(place)) {
                    area.plots.remove(number).expect("a plot");
                }
            });
            edit(&|area| {
                let id = area.plots.free().next().expect("a free plot");
                area.plots.insert(Plot::new(id, 7, 0)).expect("it is free");
            });
        });
    });
    // T12: only the search for the next free plot.
    group.bench_function("next_free", |b| {
        let view = state.get();
        let plots = &view.area(area).expect("the area").plots;
        b.iter(|| plots.free().next());
    });
    group.bench_function("plots_of_a_player", |b| {
        let view = state.get();
        b.iter(|| view.plots_of(owner(place())).count());
    });
    group.sample_size(10);
    // T13, without reading the file.
    group.bench_function("build_100000", |b| {
        b.iter_batched(
            || (0..PLOTS).map(plot).collect::<Vec<_>>(),
            |all| {
                let mut plots = plots(0);
                for plot in all {
                    plots.insert(plot).expect("it is free");
                }
                plots
            },
            BatchSize::LargeInput,
        );
    });
    group.finish();
}

criterion_group!(benches, finding, deciding, changing);
criterion_main!(benches);
