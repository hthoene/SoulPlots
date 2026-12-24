//! What plots cost in memory, and that a question takes none. Alone in its program, because the
//! allocator counts for all threads.

mod landscape;

use alloc_counter::measure;
use landscape::{KEY, places, plots, view};
use soulkit::pos::BlockPos;
use soulkit_protect::{Action, Case, State, Subject, What, ask};
use soulplots_core::decide::Protection;
use soulplots_core::set::Plots;

#[global_allocator]
static ALLOC: alloc_counter::Counting = alloc_counter::Counting;

const PLOTS: u64 = 100_000;

/// More than any area of this test takes.
const PLENTY: usize = 1 << 30;

/// Bytes the plots hold: taking a lot after giving them back raises the peak by so much less.
fn held(plots: Plots) -> usize {
    let (_, usage) = measure(|| {
        drop(plots);
        Vec::<u8>::with_capacity(PLENTY)
    });
    PLENTY - usage.peak_bytes
}

#[test]
fn plots_stay_small_and_questions_take_nothing() {
    let (few, many) = (held(plots(10)), held(plots(PLOTS)));
    let each = many / usize::try_from(PLOTS).unwrap();
    println!("{few} bytes for 10 plots, {many} for {PLOTS}: {each} each");
    assert!(few <= 100_000, "{few} bytes for 10 plots");
    assert!(many <= 25_000_000, "{many} bytes for {PLOTS} plots");

    let state = State::new(view(1000).0);
    let places = places(1000, 1000, false);
    let ask = |from: BlockPos| {
        let view = state.read();
        let ground = Protection::new(&view, KEY, &|_| false).unwrap();
        let two = [from.offset([1, 0, 0]), from.offset([0, 9, 9])];
        for subject in [Subject::Player(1), Subject::Place(from), Subject::Unknown] {
            let mut case = Case::new(Action::Place, What::Nothing).from(from);
            let all = ask::all(&ground, &mut case, &two, || subject);
            let each = ask::each(&ground, &mut case, &two, || subject, |_| {});
            assert!(all.is_ok() <= each.is_ok());
        }
    };
    // The first question of a thread prepares reading the state.
    ask(places[0]);
    let ((), usage) = measure(|| places.iter().copied().for_each(ask));
    assert_eq!(usage.allocations, 0);
}
