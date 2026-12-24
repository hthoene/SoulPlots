//! The tables of all plots against a slow list that is obviously right.

use std::collections::{BTreeMap, BTreeSet};

use soulkit::testing::Rng;
use soulplots_core::flag::{self, Value};
use soulplots_core::grid::{Grid, Limits, PlotId, Side, nth, number};
use soulplots_core::plot::{Plot, Role};
use soulplots_core::set::{ChangeError, Place, PlotNo, Plots};

const EDGE: i32 = 4;

#[allow(clippy::unwrap_used, reason = "a failure ends the test")]
fn new() -> Plots {
    let limits = Limits {
        min: PlotId::new(-EDGE, -EDGE),
        max: PlotId::new(EDGE, EDGE),
    };
    Plots::new(Grid::new(3, 2, Some(limits)).unwrap())
}

/// Each claimed id with its owner and the sides it is joined at.
type Lots = BTreeMap<PlotId, (u128, BTreeSet<u8>)>;

/// All ids that are joined with this one.
fn whole(lots: &Lots, id: PlotId) -> BTreeSet<PlotId> {
    let mut all = BTreeSet::from([id]);
    let mut open = vec![id];
    while let Some(id) = open.pop() {
        for side in Side::ALL {
            if lots[&id].1.contains(&(side as u8)) && all.insert(id.next(side)) {
                open.push(id.next(side));
            }
        }
    }
    all
}

/// To which ids a block belongs, by looking at each plot, road and crossing.
fn owner_of(lots: &Lots, grid: &Grid, x: i32, z: i32) -> Option<PlotId> {
    lots.keys().copied().find(|&id| {
        let has = |id: PlotId, side: Side| {
            lots.get(&id)
                .is_some_and(|lot| lot.1.contains(&(side as u8)))
        };
        let [east, south] = [Side::East, Side::South].map(|side| has(id, side));
        let is_ring = east
            && south
            && has(id.next(Side::East), Side::South)
            && has(id.next(Side::South), Side::East);
        let (own, next) = (
            grid.plot(id),
            grid.plot(id.next(Side::East).next(Side::South)),
        );
        // From the plot's own first block up to the next plot's one.
        let part = |axis: usize, at: i32| match at {
            at if own.min[axis] <= at && at <= own.max[axis] => Some(false),
            at if own.max[axis] < at && at < next.min[axis] => Some(true),
            _ => None,
        };
        match (part(0, x), part(1, z)) {
            (Some(false), Some(false)) => true,
            (Some(true), Some(false)) => east,
            (Some(false), Some(true)) => south,
            (Some(true), Some(true)) => is_ring,
            _ => false,
        }
    })
}

fn check(plots: &Plots, lots: &Lots) {
    assert_eq!(plots.lots(), lots.len());
    let grid = plots.grid();
    let edge = (EDGE + 2) * grid.cell()[0];
    for x in -edge..edge {
        for z in -edge..edge {
            let place = plots.place(x, z);
            let wanted = owner_of(lots, grid, x, z);
            let is_right = match place {
                Place::Plot(plot) => wanted.and_then(|id| plots.at(id)) == Some(plot),
                Place::Unowned(id) => wanted.is_none() && !lots.contains_key(&id),
                Place::Road | Place::Outside => wanted.is_none(),
            };
            assert!(is_right, "{x}, {z}: {place:?}, not {wanted:?}");
        }
    }
    let mut seen = 0;
    for (number, plot) in plots.iter() {
        seen += 1;
        let ids: BTreeSet<_> = plot
            .lots()
            .iter()
            .map(soulplots_core::plot::Lot::id)
            .collect();
        assert_eq!(ids, whole(lots, plot.id()));
        assert_eq!(ids.first(), Some(&plot.id()));
        for owner in plot.owners() {
            assert!(plots.of(owner).any(|(found, _)| found == number));
        }
    }
    assert_eq!(seen, plots.len());
    for owner in 0..5 {
        let wanted: BTreeSet<_> = lots
            .iter()
            .filter(|(_, lot)| lot.0 == owner)
            .filter_map(|(&id, _)| plots.at(id))
            .collect();
        let found: Vec<PlotNo> = plots.of(owner).map(|(number, _)| number).collect();
        assert_eq!(found, wanted.into_iter().collect::<Vec<_>>());
    }
    let free = (0..81).map(nth).filter(|id| !lots.contains_key(id));
    assert!(plots.free().eq(free));
}

#[test]
fn all_tables_stay_in_step() {
    for seed in 0..12 {
        let mut random = Rng::new(seed);
        let (mut plots, mut lots) = (new(), Lots::new());
        let old = plots.clone();
        for step in 0..300 {
            let wide = u32::try_from(2 * EDGE + 1).unwrap();
            let [x, z] = [0; 2].map(|_: i32| random.below(wide).cast_signed() - EDGE);
            let id = PlotId::new(x, z);
            let owner = u128::from(random.below(5));
            let known = plots.at(id);
            match random.below(10) {
                0..4 => {
                    let added = plots.insert(Plot::new(id, owner, 0));
                    if known.is_some() {
                        assert_eq!(added, Err(ChangeError::Taken(id)));
                    } else {
                        assert!(added.is_ok());
                        lots.insert(id, (owner, BTreeSet::new()));
                    }
                }
                4..8 => {
                    let side = Side::ALL[random.below(4) as usize];
                    let next = id.next(side);
                    let joined = plots.join(id, side);
                    if lots.contains_key(&id) && lots.contains_key(&next) {
                        let is_new = !lots[&id].1.contains(&(side as u8));
                        assert_eq!(joined.is_ok(), is_new);
                        for (id, side) in [(id, side), (next, side.opposite())] {
                            lots.get_mut(&id).unwrap().1.insert(side as u8);
                        }
                    } else {
                        assert!(matches!(joined, Err(ChangeError::Unowned(_))));
                    }
                }
                8 => {
                    let Some(plot) = known else { continue };
                    let ids = whole(&lots, id);
                    assert_eq!(plots.unlink(plot).unwrap().len(), ids.len());
                    for id in ids {
                        lots.get_mut(&id).unwrap().1.clear();
                    }
                }
                _ => {
                    let Some(plot) = known else { continue };
                    if random.below(2) == 0 {
                        plots.change(plot, |plot| plot.set_owner(owner)).unwrap();
                        for id in whole(&lots, id) {
                            lots.get_mut(&id).unwrap().0 = owner;
                        }
                    } else {
                        plots.remove(plot).unwrap();
                        assert!(plots.get(plot).is_none());
                        for id in whole(&lots, id) {
                            lots.remove(&id);
                        }
                    }
                }
            }
            if step % 20 == 0 {
                check(&plots, &lots);
            }
        }
        check(&plots, &lots);
        check(&old, &Lots::new());
    }
}

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

#[test]
fn the_lower_plot_wins_when_two_are_joined() {
    let mut plots = new();
    let (low, high) = (PlotId::new(1, 1), PlotId::new(2, 1));
    let mut one = Plot::new(low, 1, 10);
    assert!(one.flags.set(flag::GREETING, text("one")));
    one.members.put(3, Role::Trusted).unwrap();
    let mut two = Plot::new(high, 2, 5);
    assert!(two.flags.set(flag::GREETING, text("two")));
    assert!(two.flags.set(flag::FAREWELL, text("bye")));
    two.members.put(1, Role::Denied).unwrap();
    two.members.put(3, Role::Denied).unwrap();
    two.set_alias(Some("castle")).unwrap();
    // The number and everything else is that of the lower one, from whichever the command came.
    let (two, one) = (plots.insert(two).unwrap(), plots.insert(one).unwrap());
    let joined = plots.join(high, Side::West).unwrap();
    assert_eq!((joined.plot, joined.gone), (one, Some(two)));
    let plot = plots.get(one).unwrap();
    assert_eq!((plot.id(), plot.claimed_ms), (low, 10));
    assert_eq!(plot.flags.get(flag::GREETING), Some(text("one")));
    assert_eq!(plot.flags.get(flag::FAREWELL), Some(text("bye")));
    assert_eq!(plot.members.named(3), Some(Role::Denied));
    // An owner stands in no list.
    assert_eq!(plot.members.named(1), None);
    assert_eq!(plots.named("Castle"), Some(one));

    // Each gets back its owner and keeps what the whole had.
    let alone = plots.unlink(one).unwrap();
    let second = plots.get(alone[1]).unwrap();
    assert!(second.is_owner(2) && !second.is_owner(1) && second.id() == high);
    assert_eq!(second.flags.get(flag::GREETING), Some(text("one")));
    assert_eq!(second.members.named(3), Some(Role::Denied));
    assert_eq!((second.alias(), plots.named("castle")), (None, Some(one)));
}

#[test]
fn what_does_not_fit_changes_nothing() {
    let mut plots = new();
    let id = PlotId::new(0, 0);
    let named = |id, name| {
        let mut plot = Plot::new(id, 1, 0);
        plot.set_alias(Some(name)).unwrap();
        plot
    };
    let one = plots.insert(named(id, "home")).unwrap();
    let far = PlotId::new(EDGE + 1, 0);
    let outside = plots.insert(Plot::new(far, 1, 0));
    assert_eq!(outside, Err(ChangeError::Outside(far)));
    let next = PlotId::new(1, 0);
    let taken = Err(ChangeError::NameTaken(one));
    assert_eq!(plots.insert(named(next, "HOME")), taken);
    let two = plots.insert(Plot::new(next, 1, 0)).unwrap();
    let rename = plots.change(two, |plot| plot.set_alias(Some("Home")).unwrap());
    assert_eq!(rename, Err(ChangeError::NameTaken(one)));
    // Its own name in other letters is fine.
    let own = plots.change(one, |plot| plot.set_alias(Some("HOME")).unwrap());
    assert_eq!(own, Ok(()));
    let swapped = plots.change(two, |plot| *plot = Plot::new(far, 1, 0));
    assert_eq!(swapped, Err(ChangeError::Shape));
    assert_eq!(plots.get(two).map(Plot::id), Some(next));
}

#[test]
fn flags_are_known_as_long_as_a_plot_has_them() {
    let mut plots = new();
    let ids = [PlotId::new(0, 0), PlotId::new(1, 0)];
    let numbers = ids.map(|id| {
        let mut plot = Plot::new(id, 1, 0);
        assert!(plot.flags.set(flag::PVP, Value::Switch(false)));
        plots.insert(plot).unwrap()
    });
    plots.remove(numbers[0]).unwrap();
    assert!(plots.used().has(flag::PVP) && !plots.has_denied());
    let edit = |plot: &mut Plot| {
        plot.flags.remove(flag::PVP);
        plot.members.set_everybody(Some(Role::Denied));
    };
    plots.change(numbers[1], edit).unwrap();
    assert!(plots.used().is_empty() && plots.has_denied());
    plots.remove(numbers[1]).unwrap();
    assert!(plots.is_empty() && !plots.has_denied());
}

#[test]
fn a_free_plot_is_found_far_from_the_middle() {
    let limits = Limits {
        min: PlotId::new(900, 900),
        max: PlotId::new(901, 901),
    };
    let mut plots = Plots::new(Grid::new(42, 7, Some(limits)).unwrap());
    let mut order = Vec::new();
    let next = |plots: &Plots| plots.free().next();
    while let Some(id) = next(&plots) {
        order.push(number(id));
        plots.insert(Plot::new(id, 1, 0)).unwrap();
    }
    assert!(order.len() == 4 && order.is_sorted());
}
