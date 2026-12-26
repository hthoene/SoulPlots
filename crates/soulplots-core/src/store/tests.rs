//! The file through crashes, damage, full disks and other people's hands.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

use souledit_core::common::testing::side_by_side;
use soulkit::testing::{English, Rng, folder};
use soulkit_protect::State;

use super::*;
use crate::flag::Reading;
use crate::grid::{Grid, Limits, PlotId, Side};
use crate::plot::{Home, Plot};
use crate::set::PlotNo;
use crate::view::{Identified, Rules, View, WorkNo, WorldKey};
use crate::work::{Ended, Left, Ordered};

const DAY: i64 = 86_400_000;
/// Late enough for every pause to be over.
const LATER: i64 = 1_000_000;

fn area(name: &str) -> Planned {
    Planned {
        name: name.into(),
        world: name.into(),
        grid: Grid::new(42, 7, None).ok(),
        rules: Arc::new(Rules::default()),
        is_sound: true,
    }
}

/// A store with what it has said, in English.
struct Trial {
    store: Store,
    loaded: Vec<String>,
    said: Arc<Mutex<Vec<String>>>,
}

static ENGLISH: LazyLock<English> = LazyLock::new(|| {
    let lang = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang");
    English::read("soulplots", lang)
});

fn open_as(folder: &Path, areas: &[Planned], is_whole: bool) -> Trial {
    let said = Arc::new(Mutex::new(Vec::new()));
    let hears = Arc::clone(&said);
    let state = Arc::new(State::new(View::default()));
    let store = Store::new(state, folder.to_owned(), move |problem| {
        hears.lock().unwrap().push(ENGLISH.text(&problem.message()));
    });
    store.keep_copies(3);
    let plan = Plan { areas, is_whole };
    let loaded = store.load(&(), plan, &Reading::default());
    let loaded = loaded.iter().map(|one| ENGLISH.text(&one.message()));
    Trial {
        loaded: loaded.collect(),
        store,
        said,
    }
}

fn open(folder: &Path) -> Trial {
    open_as(folder, &[area("a"), area("b")], true)
}

impl Trial {
    fn edit<R>(
        &self,
        name: &str,
        edit: impl FnOnce(&mut crate::set::Plots) -> R,
    ) -> Result<R, Closed> {
        self.store.change(&(), |view| {
            let (number, _) = view.find(name).ok_or(Closed)?;
            Ok(edit(&mut view.area_mut(number).ok_or(Closed)?.plots))
        })
    }

    fn claim(&self, name: &str, id: PlotId, owner: u128) -> Result<PlotNo, Closed> {
        self.edit(name, |plots| plots.insert(Plot::new(id, owner, 0)).unwrap())
    }

    fn save(&self, now_ms: i64) {
        while self.store.save(now_ms).unwrap() {}
        assert!(self.store.is_saved());
    }

    fn said(&self) -> Vec<String> {
        std::mem::take(&mut *self.said.lock().unwrap())
    }
}

/// The plots of a moment.
type Saved = Vec<(String, Plot)>;

/// All plots with the names of their areas, whatever their numbers are.
fn plots(view: &View) -> Saved {
    let all = view.areas().flat_map(|(_, area)| {
        let plots = area.plots.iter();
        plots.map(|(_, plot)| (area.name.to_string(), plot.clone()))
    });
    let mut all: Vec<_> = all.collect();
    all.sort_by_cached_key(|(area, plot)| (area.clone(), plot.id()));
    all
}

fn file(folder: &Path) -> PathBuf {
    folder.join(FILE)
}

const fn id(x: i32, z: i32) -> PlotId {
    PlotId::new(x, z)
}

/// Any change of plots, some of them impossible.
fn some_change(random: &mut Rng, trial: &Trial) {
    let mut number = |below: u32| i32::try_from(random.below(below)).unwrap();
    let area = if number(4) == 0 { "b" } else { "a" };
    let (at, what) = (id(number(6), number(6)), number(5));
    let owner = u128::from(number(9).unsigned_abs());
    let done = trial.edit(area, |plots| {
        let plot = plots.at(at);
        match (what, plot) {
            (0, Some(plot)) => plots.remove(plot).is_ok(),
            (1, Some(plot)) => plots.unlink(plot).is_ok(),
            (2, Some(plot)) => plots.change(plot, |plot| plot.set_owner(owner)).is_ok(),
            (_, Some(_)) => plots.join(at, Side::East).is_ok(),
            (_, None) => plots.insert(Plot::new(at, owner, 0)).is_ok(),
        }
    });
    assert!(done.is_ok());
}

#[test]
fn plots_survive_whenever_the_server_stops() {
    let one = folder("store-cut");
    let trial = open(&one);
    assert_eq!(trial.loaded, Vec::<String>::new());
    let mut random = Rng::new(5);
    // How long the file was with these plots in it.
    let mut states = vec![(0, plots(&trial.store.get()))];
    for _ in 0..40 {
        for _ in 0..=random.below(3) {
            some_change(&mut random, &trial);
        }
        trial.save(0);
        let len = fs::metadata(file(&one)).map_or(0, |file| file.len());
        states.push((len, plots(&trial.store.get())));
    }
    let whole = fs::read(file(&one)).unwrap();
    // Every length, each thread with a folder of its own.
    side_by_side(0..CUTTERS, |first| {
        let folder = folder(&format!("store-cut-{first}"));
        for end in (first..=whole.len()).step_by(CUTTERS) {
            starts_with_what_was_saved(&folder, &whole, end, &states);
        }
    });
}

/// How many folders the lengths of a file are shared out to.
const CUTTERS: usize = 64;

/// Opens the file as it is when the server stops after `end` bytes. `states` are the plots by the
/// length the file had with them in it.
fn starts_with_what_was_saved(folder: &Path, whole: &[u8], end: usize, states: &[(u64, Saved)]) {
    fs::write(file(folder), &whole[..end]).unwrap();
    let again = open(folder);
    // A line without its end is whole, too.
    let is_line = end > 0 && end < whole.len() && whole[end] == b'\n';
    let end = (end + usize::from(is_line)) as u64;
    let saved = states.iter().rfind(|(len, _)| *len <= end).unwrap();
    assert_eq!(plots(&again.store.get()), saved.1, "{end}");
    let is_cut = end != saved.0 && !again.loaded.is_empty();
    assert_eq!(!again.loaded.is_empty(), is_cut, "{:?}", again.loaded);
    // And it goes on from there, which one in 37 has to show.
    if !end.is_multiple_of(37) {
        return;
    }
    again.claim("a", id(-9, -9), 1).unwrap();
    again.save(0);
    let last = open(folder);
    assert!(last.loaded.is_empty(), "{end} {:?}", last.loaded);
    assert_eq!(plots(&last.store.get()), plots(&again.store.get()));
}

#[test]
fn a_payment_stands_in_the_line_of_what_it_is_for() {
    let folder = folder("store-payments");
    let trial = open(&folder);
    trial.claim("b", id(1, 1), 7).unwrap();
    trial.save(0);
    let paid = trial.store.change(&(), |view| {
        let (number, _) = view.find("a").ok_or(Closed)?;
        let area = view.area_mut(number).ok_or(Closed)?;
        area.plots.insert(Plot::new(id(1, 1), 7, 0)).unwrap();
        view.note_payment(5);
        Ok::<_, Closed>(())
    });
    paid.unwrap();
    trial.save(0);
    let text = fs::read_to_string(file(&folder)).unwrap();
    let line = text.lines().last().unwrap();
    assert!(line.contains("a;1;1") && line.contains(r#""payments":{"5":true}"#));
    // A new file has it as well.
    fs::write(file(&folder), format!("{text}{line}\n")).unwrap();
    trial.claim("a", id(2, 1), 7).unwrap();
    trial.save(0);
    let trial = open(&folder);
    assert!(trial.store.get().paid().contains(&5));
    trial
        .store
        .change(&(), |view| {
            view.forget_payment(5);
            Ok::<_, Closed>(())
        })
        .unwrap();
    trial.save(0);
    assert!(open(&folder).store.get().paid().is_empty());
}

#[test]
fn a_damaged_file_closes_everything_and_stays_as_it_is() {
    let folder = folder("store-damaged");
    let trial = open(&folder);
    trial.claim("a", id(1, 1), 7).unwrap();
    trial.save(0);
    trial.claim("b", id(2, 1), 7).unwrap();
    trial.claim("a", id(2, 1), 8).unwrap();
    trial.save(DAY);
    let good = fs::read_to_string(file(&folder)).unwrap();
    for (from, to, expected) in [
        ("0007", "0008", "plots.log:2: this line was changed"),
        ("}\n", "\n", "plots.log:1: "),
        (
            "\"claimed\":0",
            "\"claimed\":0,\"alias\":\"a b\"",
            "this line was changed",
        ),
    ] {
        let bad = good.replacen(from, to, 1);
        fs::write(file(&folder), &bad).unwrap();
        let trial = open(&folder);
        assert!(trial.loaded[0].contains(expected), "{:?}", trial.loaded);
        let last = trial.loaded.last().unwrap();
        assert!(last.contains("copies/plots-1970-01-02.log"), "{last}");
        let view = trial.store.get();
        assert!(view.areas().count() == 2 && view.areas().all(|(_, area)| !area.is_open));
        assert_eq!(trial.claim("a", id(5, 5), 7), Err(Closed));
        trial.save(DAY);
        trial.store.finish(DAY).unwrap();
        assert_eq!(fs::read_to_string(file(&folder)).unwrap(), bad);
        // Mended, it is read without a restart.
        fs::write(file(&folder), &good).unwrap();
        let areas = [area("a"), area("b")];
        let plan = Plan {
            areas: &areas,
            is_whole: true,
        };
        assert_eq!(trial.store.load(&(), plan, &Reading::default()), []);
        assert!(trial.store.get().areas().all(|(_, area)| area.is_open));
        assert_eq!(plots(&trial.store.get()).len(), 3);
    }
    // Written by hand, so without a checksum.
    let owner = "00000000-0000-0000-0000-000000000007";
    for (line, place, expected) in [
        (
            r#""a;1;1":{"owner":"Kim"}"#.to_owned(),
            "plots.log:4: a;1;1: ",
            "\"Kim\" is no UUID",
        ),
        (
            format!(r#""a;01;1":{{"owner":"{owner}"}}"#),
            "plots.log:4: a;01;1: ",
            "no name of a plot",
        ),
        (
            format!(
                r#""a;1;1":{{"lots":{{"1;1":{{"owner":"{owner}","joins":"e"}},"2;1":{{"owner":"{owner}","joins":"w"}}}}}}"#
            ),
            "plots.log:3: a;2;1: ",
            "belongs to two plots",
        ),
    ] {
        fs::write(file(&folder), format!("{good}{{\"plots\":{{{line}}}}}\n")).unwrap();
        let trial = open(&folder);
        let said = &trial.loaded[0];
        assert!(said.starts_with(place) && said.contains(expected), "{said}");
        assert_eq!(trial.claim("b", id(5, 5), 7), Err(Closed));
    }
    fs::write(
        file(&folder),
        format!("{good}{{\"format\":{{\"version\":2}}}}"),
    )
    .unwrap();
    assert!(open(&folder).loaded[0].contains("later version"));
    fs::remove_file(file(&folder)).unwrap();
    let trial = open(&folder);
    assert!(trial.loaded[0].contains("is gone"), "{:?}", trial.loaded);
    assert_eq!(trial.claim("b", id(5, 5), 7), Err(Closed));
}

#[test]
fn what_this_version_does_not_know_stays() {
    let folder = folder("store-later");
    let owner = "00000000-0000-0000-0000-000000000007";
    // Three areas, of which the settings know one, and that one ends early.
    let text = format!(
        r#"{{"later":{{"1":[1,2]}},"plots":{{"a;1;1":{{"owner":"{owner}","color":"red"}},"a;9;9":{{"owner":"{owner}"}},"c;1;1":{{"owner":"{owner}","color":"blue"}}}}}}"#
    );
    fs::write(file(&folder), text).unwrap();
    let limits = Limits {
        min: id(0, 0),
        max: id(5, 5),
    };
    let small = Planned {
        grid: Grid::new(42, 7, Some(limits)).ok(),
        ..area("a")
    };
    let trial = open_as(&folder, &[small], true);
    let expected = [
        "plots.log: 1 plots of the area a lie outside its limits.",
        "plots.log: 1 plots belong to the area c, which is not in worlds.toml.",
    ];
    assert_eq!(trial.loaded.len(), 2, "{:?}", trial.loaded);
    for (said, expected) in trial.loaded.iter().zip(expected) {
        assert!(said.starts_with(expected), "{said}");
    }
    let changed = trial.edit("a", |plots| {
        let plot = plots.at(id(1, 1)).unwrap();
        plots.change(plot, |plot| plot.set_owner(8)).unwrap();
    });
    changed.unwrap();
    // Often enough for a new file.
    for round in 0..300 {
        let changed = trial.edit("a", |plots| {
            let plot = plots.at(id(1, 1)).unwrap();
            plots.change(plot, |plot| plot.claimed_ms = round).unwrap();
        });
        changed.unwrap();
        trial.save(0);
    }
    let text = fs::read_to_string(file(&folder)).unwrap();
    assert!(text.lines().count() < 90, "{}", text.lines().count());
    assert!(text.contains(r#""later":{"1":[1,2]}"#));
    let all = open_as(&folder, &[area("a"), area("c")], true);
    assert!(all.loaded.is_empty(), "{:?}", all.loaded);
    assert_eq!(plots(&all.store.get()).len(), 3);
    all.edit("c", |plots| {
        plots.remove(plots.at(id(1, 1)).unwrap()).unwrap()
    })
    .unwrap();
    all.edit("a", |plots| plots.join(id(1, 1), Side::East).is_err())
        .unwrap();
    all.save(0);
    let text = fs::read_to_string(file(&folder)).unwrap();
    assert!(text.lines().last().unwrap().contains(r#""c;1;1":null"#));
    let red = text.lines().rfind(|line| line.contains("a;1;1")).unwrap();
    assert!(red.contains(r#""color":"red""#), "{red}");
}

#[test]
fn an_area_whose_settings_are_wrong_is_closed_with_its_plots() {
    let folder = folder("store-closed");
    let trial = open(&folder);
    trial.claim("a", id(1, 1), 7).unwrap();
    trial.claim("b", id(1, 1), 7).unwrap();
    trial.save(0);
    let wrong = Planned {
        grid: None,
        is_sound: false,
        ..area("a")
    };
    let check = |trial: &Trial| {
        assert!(trial.loaded.is_empty(), "{:?}", trial.loaded);
        assert_eq!(trial.claim("a", id(2, 1), 7), Err(Closed));
        assert_eq!(plots(&trial.store.get()).len(), 2);
    };
    let trial = open_as(&folder, &[wrong, area("b")], true);
    check(&trial);
    assert!(trial.claim("b", id(2, 1), 7).is_ok());
    // The settings cannot be read at all. What was claimed above was never saved.
    check(&open_as(&folder, &[], false));
    let other = Planned {
        grid: Grid::new(30, 5, None).ok(),
        ..area("a")
    };
    let trial = open_as(&folder, &[other, area("b")], true);
    let said = "plots.log: the area a had plots of 42 blocks and roads of 7 when its plots were \
                claimed; now they are 30 and 5.";
    assert!(trial.loaded[0].starts_with(said), "{:?}", trial.loaded);
    assert!(trial.claim("a", id(2, 1), 7).is_ok());
}

#[test]
fn a_file_somebody_has_changed_meanwhile_is_kept_beside() {
    let folder = folder("store-foreign");
    let trial = open(&folder);
    trial.claim("a", id(1, 1), 7).unwrap();
    trial.save(0);
    fs::write(file(&folder), "mine").unwrap();
    trial.save(0);
    assert_eq!(trial.said(), [""; 0]);
    trial.claim("a", id(2, 1), 7).unwrap();
    trial.save(LATER);
    let said = trial.said();
    assert!(
        said.len() == 1 && said[0].contains("plots.log.changed-1"),
        "{said:?}"
    );
    let aside = folder.join("plots.log.changed-1");
    assert_eq!(fs::read_to_string(aside).unwrap(), "mine");
    assert_eq!(plots(&open(&folder).store.get()).len(), 2);
    fs::remove_file(file(&folder)).unwrap();
    trial.claim("a", id(3, 1), 7).unwrap();
    trial.save(LATER);
    assert!(trial.said()[0].contains("was deleted"));
    assert_eq!(plots(&open(&folder).store.get()).len(), 3);
}

#[test]
fn a_disk_that_fails_loses_nothing() {
    let folder = folder("store-fails");
    let trial = open(&folder);
    // No file can be made where a folder is.
    fs::create_dir(file(&folder)).unwrap();
    trial.claim("a", id(1, 1), 7).unwrap();
    assert!(trial.store.save(0).is_err() && !trial.store.is_saved());
    let reason = trial.store.written().problem.unwrap();
    assert!(!reason.contains("busy"), "{reason}");
    assert_eq!(plots(&trial.store.written().view).len(), 0);
    // Only the pause before the next attempt, which is no reason.
    assert!(trial.store.save(1).is_err());
    assert_eq!(trial.store.written().problem, Some(reason));
    fs::remove_dir(file(&folder)).unwrap();
    trial.claim("a", id(2, 1), 7).unwrap();
    assert!(
        !trial
            .store
            .get()
            .has_same_plots(&trial.store.written().view)
    );
    trial.save(LATER);
    let written = trial.store.written();
    assert!(written.problem.is_none() && trial.store.get().has_same_plots(&written.view));
    assert_eq!(plots(&open(&folder).store.get()).len(), 2);
    assert_eq!(trial.said().len(), 1);
    // Neither a new file nor a copy can be made; the line is written all the same.
    let blocked = folder.join("plots.log.part");
    fs::create_dir(&blocked).unwrap();
    fs::write(folder.join(COPIES), "").unwrap();
    for round in 0..150 {
        trial
            .edit("a", |plots| {
                let plot = plots.at(id(1, 1)).unwrap();
                plots.change(plot, |plot| plot.claimed_ms = round).unwrap();
            })
            .unwrap();
        trial.save(LATER);
    }
    let said = trial.said();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(plots(&open(&folder).store.get()), plots(&trial.store.get()));
    fs::remove_dir(&blocked).unwrap();
    fs::remove_file(folder.join(COPIES)).unwrap();
    trial.store.finish(LATER).unwrap();
    assert!(trial.store.is_saved());
    let lines = fs::read_to_string(file(&folder)).unwrap().lines().count();
    assert!(lines < 10, "{lines}");
}

#[test]
fn homes_come_back_to_the_last_digit() {
    let folder = folder("store-homes");
    let trial = open(&folder);
    let mut random = Rng::new(9);
    for x in 0..200 {
        let at = [(); 3].map(|()| f64::from(random.below(u32::MAX)) / 4_294_967.291);
        let turn = f32::from(u16::try_from(random.below(65_536)).unwrap()) / 364.1;
        let plot = trial.claim("a", id(x, 1), 7).unwrap();
        let home = Home {
            at,
            yaw: turn,
            pitch: -turn,
        };
        let edit = |plot: &mut Plot| plot.edit_more(|more| more.home = Some(home));
        trial
            .edit("a", |plots| plots.change(plot, edit).unwrap())
            .unwrap();
    }
    trial.save(0);
    assert_eq!(plots(&open(&folder).store.get()), plots(&trial.store.get()));
}

#[test]
fn each_day_has_a_copy_from_before_its_first_change() {
    let folder = folder("store-copies");
    let trial = open(&folder);
    for day in 0..6 {
        let x = i32::try_from(day).unwrap();
        trial.claim("a", id(x, 1), 7).unwrap();
        trial.save(day * DAY);
        trial.claim("a", id(x, 2), 7).unwrap();
        trial.save(day * DAY + 5);
    }
    let copies = fs::read_dir(folder.join(COPIES)).unwrap();
    let mut names: Vec<_> = copies.map(|one| one.unwrap().file_name()).collect();
    names.sort();
    assert_eq!(
        names,
        [4, 5, 6].map(|day| OsString::from(format!("plots-1970-01-0{day}.log")))
    );
    // As good as the file itself.
    fs::copy(folder.join(COPIES).join(&names[2]), file(&folder)).unwrap();
    let copy = open(&folder);
    assert!(copy.loaded.is_empty(), "{:?}", copy.loaded);
    assert_eq!(plots(&copy.store.get()).len(), 10);
    // A start on the same day makes none anew.
    copy.claim("a", id(0, 9), 7).unwrap();
    copy.save(5 * DAY + 9);
    let written = fs::read_to_string(folder.join(COPIES).join(&names[2])).unwrap();
    assert_eq!(written.matches("claimed").count(), 10);
}

#[test]
fn changes_during_a_new_file_are_in_it() {
    let folder = folder("store-tidy");
    let trial = open(&folder);
    let mut random = Rng::new(8);
    trial
        .edit("a", |plots| {
            for z in 10..40 {
                for x in 0..50 {
                    plots.insert(Plot::new(id(x, z), 1, 0)).unwrap();
                }
            }
        })
        .unwrap();
    let mut pieces = 0;
    for round in 0..200_i64 {
        some_change(&mut random, &trial);
        // Many at once, so that a new file is due soon.
        let done = trial.edit("a", |plots| {
            for x in 0..50 {
                let plot = plots.at(id(x, 10)).unwrap();
                plots.change(plot, |plot| plot.claimed_ms = round).unwrap();
            }
        });
        done.unwrap();
        pieces += u32::from(trial.store.save(0).unwrap());
        if random.below(12) == 0 {
            let again = open(&folder);
            assert!(again.loaded.is_empty(), "{:?}", again.loaded);
            assert_eq!(plots(&again.store.get()), plots(&trial.store.get()));
        }
    }
    assert!(pieces > 25, "{pieces}");
}

#[test]
fn works_are_saved_with_the_plots_they_follow() {
    let folder = folder("store-works");
    let trial = open(&folder);
    let works = |view: &View| -> Vec<_> {
        let works = view.works().iter();
        works
            .map(|(number, work)| (number, (**work).clone()))
            .collect()
    };
    let begun = |area: &str, at: PlotId| {
        let plot = trial.claim(area, at, 7).unwrap();
        trial.store.change(&(), |view| {
            let (number, _) = view.find(area).ok_or(Closed)?;
            view.delete(number, plot, Some(7)).map_err(|_| Closed)
        })
    };
    trial.claim("a", id(4, 4), 8).unwrap();
    let first = begun("a", id(1, 1)).unwrap();
    begun("a", id(5, 5)).unwrap();
    let elsewhere = begun("b", id(1, 1)).unwrap();
    trial.save(DAY);
    let all = works(&trial.store.get());
    let text = fs::read_to_string(file(&folder)).unwrap();
    assert_eq!(
        text.lines().count(),
        2,
        "one line for the plots and their works"
    );

    let again = open(&folder);
    assert_eq!(works(&again.store.get()), all);
    let view = again.store.get();
    let locks = view.find("a").unwrap().1.locks.by(id(1, 1));
    assert_eq!(locks, Some(first), "its plot is locked again");

    // Done, but not in all chunks; then in all.
    let change = |edit: &dyn Fn(&mut View)| {
        let done: Result<(), Closed> = again.store.change(&(), |view| {
            edit(view);
            Ok(())
        });
        assert_eq!(done, Ok(()));
        again.save(DAY);
        works(&open(&folder).store.get())
    };
    let unsaved = Left {
        unsaved: [[3, 4]].into(),
        ..Left::default()
    };
    let settled = [unsaved.clone(), Left::default()];
    let left = change(&|view| view.settle_work(first, settled.clone()));
    assert!(left[0].1.is_settled());
    assert_eq!(left[0].1.at.left, unsaved);
    let left = change(&|view| drop(view.end_work(first)));
    assert_eq!(left, all[1..]);

    // A new file and a missing area keep them, a copy does not have them.
    for n in 0..200 {
        again.claim("a", id(2, 2), 1).unwrap();
        again
            .edit("a", |plots| {
                plots.remove(plots.at(id(2, 2)).unwrap()).unwrap()
            })
            .unwrap();
        again.save(DAY + n);
    }
    assert!(fs::read_to_string(file(&folder)).unwrap().lines().count() < 200);
    let one = open_as(&folder, &[area("a")], true);
    assert_eq!(works(&one.store.get()).len(), 1);
    one.claim("a", id(3, 3), 1).unwrap();
    one.save(3 * DAY);
    let both = works(&open(&folder).store.get());
    assert_eq!(both, all[1..]);
    assert_eq!(both[1].0, elsewhere);
    for copy in fs::read_dir(folder.join(COPIES)).unwrap() {
        let text = fs::read_to_string(copy.unwrap().path()).unwrap();
        assert!(!text.contains("\"works\""), "{text}");
    }
}

#[test]
fn an_order_ends_once_wherever_the_server_crashes() {
    let folder = folder("store-orders");
    let order = Arc::new(Ordered {
        id: 5,
        plugin: "my-shop".into(),
    });
    let change = |trial: &Trial, edit: &dyn Fn(&mut View)| {
        let done: Result<(), Closed> = trial.store.change(&(), |view| {
            edit(view);
            Ok(())
        });
        assert_eq!(done, Ok(()));
        trial.save(DAY);
    };
    let trial = open(&folder);
    let plot = trial.claim("a", id(1, 1), 7).unwrap();
    let begun: Result<WorkNo, Closed> = trial.store.change(&(), |view| {
        let (area, _) = view.find("a").ok_or(Closed)?;
        let work = view.delete(area, plot, None).map_err(|_| Closed)?;
        view.order_work(work, &order);
        Ok(work)
    });
    let work = begun.unwrap();
    trial.save(DAY);

    // It crashes before the ground is done.
    let trial = open(&folder);
    let is_open = |view: &View| view.works().ordered(&order).map(|(number, _)| number);
    assert_eq!(is_open(&trial.store.get()), Some(work));
    assert!(trial.store.get().works().ended(&order).is_none());

    // It crashes when the ground is done and some chunks are not saved.
    let left = Left {
        unsaved: [[3, 4]].into(),
        ..Left::default()
    };
    change(&trial, &|view| {
        let ended = view.end_order(work, None).unwrap();
        assert_eq!((&*ended.area, ended.plot), ("a", id(1, 1)));
        view.settle_work(work, [left.clone(), Left::default()]);
    });
    let trial = open(&folder);
    assert_eq!(is_open(&trial.store.get()), Some(work));
    assert!(trial.store.get().works().ended(&order).is_some());
    change(&trial, &|view| {
        assert!(view.end_order(work, None).is_none(), "it is told once");
        view.settle_work(work, <[Left; 2]>::default());
    });

    // Long after that.
    let trial = open(&folder);
    let view = trial.store.get();
    assert_eq!(is_open(&view), None);
    let (number, ended) = view.works().ended(&order).unwrap();
    assert_eq!((number, &ended.problem), (work, &None));

    // Only the newest are remembered, and no number comes again.
    let refuse = |view: &mut View, id: u128| {
        let gone = Ended {
            order: Arc::new(Ordered {
                id,
                plugin: "my-shop".into(),
            }),
            work: "paste".into(),
            area: "a".into(),
            plot: PlotId::new(1, 1),
            problem: Some("gone".into()),
        };
        assert!(view.refuse_order(gone).is_some());
    };
    change(&trial, &|view| (100..1123).for_each(|id| refuse(view, id)));
    let trial = open(&folder);
    assert_eq!(trial.store.get().works().all_ended().count(), 1024);
    change(&trial, &|view| refuse(view, 9999));
    let view = open(&folder).store.get();
    assert_eq!(view.works().all_ended().count(), 1024);
    assert!(view.works().ended(&order).is_none());
}

const OWNER: &str = "00000000-0000-0000-0000-000000000007";

#[test]
fn clusters_stay_with_their_area_and_what_is_written_about_them() {
    let folder = folder("store-clusters");
    let market = format!(
        r#"{{"owner":"{OWNER}","from":[5,1],"to":[1,4],"home":{{"x":3,"y":64,"z":-1}},"colour":"x"}}"#
    );
    let other = format!(r#"{{"owner":"{OWNER}","from":[0,0],"to":[1,1],"invited":["{OWNER}"]}}"#);
    let text = format!(r#"{{"clusters":{{"a;market":{market},"c;old;town":{other}}}}}"#);
    fs::write(file(&folder), text).unwrap();
    let trial = open(&folder);
    assert!(trial.loaded.is_empty(), "{:?}", trial.loaded);
    let view = trial.store.get();
    let (_, a) = view.find("a").unwrap();
    assert!(a.closed_to(id(3, 4), 8).is_some() && a.closed_to(id(3, 5), 8).is_none());
    assert!(a.closed_to(id(3, 4), 7).is_none());
    // Often enough for a new file.
    for round in 0..200 {
        let owner = u128::from(round % 2 == 0);
        trial
            .edit("a", |plots| match plots.at(id(1, 1)) {
                Some(plot) => plots.change(plot, |plot| plot.set_owner(owner)).unwrap(),
                None => drop(plots.insert(Plot::new(id(1, 1), 1, 0)).unwrap()),
            })
            .unwrap();
        trial.save(0);
    }
    let all = open_as(&folder, &[area("a"), area("c")], true).store.get();
    let named = |area: &str| all.find(area).unwrap().1.clusters.clone();
    assert_eq!(
        (&*named("c")[0].name, named("c")[0].invited.len()),
        ("old;town", 1)
    );
    assert_eq!(named("a")[0].more["colour"], "x");
    assert_eq!(named("a")[0].home.unwrap().at, [3.0, 64.0, -1.0]);
    let changed = trial.store.change(&(), |view| {
        let (number, _) = view.find("a").ok_or(Closed)?;
        view.area_mut(number).ok_or(Closed)?.clusters = Arc::default();
        Ok::<_, Closed>(())
    });
    changed.unwrap();
    trial.save(0);
    let all = open_as(&folder, &[area("a"), area("c")], true).store.get();
    assert!(all.find("a").unwrap().1.clusters.is_empty());

    let bad = r#"{"clusters":{"a;b":{"owner":"me","from":[0,0],"to":[1,1]}}}"#;
    fs::write(file(&folder), bad).unwrap();
    assert_eq!(
        open(&folder).loaded[0],
        "plots.log:1: a;b: this cannot be read: me is no UUID"
    );
}

#[test]
fn an_admin_gets_copies_files_to_read_and_a_comparison() {
    let folder = folder("store-extra");
    let trial = open(&folder);
    for x in 0..400 {
        trial.claim("a", id(x, 0), 7).unwrap();
    }
    let reading = Reading::default();
    let check = || trial.store.check(&reading).unwrap();
    // What was not written yet is written first.
    assert_eq!(
        check(),
        Checked {
            plots: 400,
            ..Checked::default()
        }
    );
    trial.store.export(3_723_000).unwrap();
    let export = trial.store.export(3_723_000).unwrap();
    assert_eq!(export, "exports/plots-1970-01-01-010203-2.json");
    let export: serde_json::Value =
        serde_json::from_slice(&fs::read(folder.join(export)).unwrap()).unwrap();
    assert_eq!(export["plots"].as_object().unwrap().len(), 400);
    assert_eq!(export["plots"]["a;3;0"]["owner"], OWNER);
    assert_eq!(export["areas"]["b"]["size"], 42);

    let copy = trial.store.back_up(0).unwrap();
    assert_eq!(copy, "copies/plots-1970-01-01-000000.log");
    trial.claim("b", id(1, 1), 8).unwrap();
    trial.save(DAY);
    assert_eq!(check().copies, 2);
    // It is a whole file, and daily copies do not push it out.
    for day in 2..9 {
        trial
            .edit("b", |plots| {
                plots.remove(plots.at(id(1, 1)).unwrap()).unwrap()
            })
            .unwrap();
        trial.claim("b", id(1, 1), 8).unwrap();
        trial.save(day * DAY);
    }
    let of_copy = folder.join("of-copy");
    fs::create_dir_all(&of_copy).unwrap();
    fs::copy(folder.join(copy), file(&of_copy)).unwrap();
    assert_eq!(plots(&open(&of_copy).store.get()).len(), 400);

    let text = fs::read_to_string(file(&folder)).unwrap();
    let mut lines: Vec<_> = text.lines().collect();
    lines.push(r#"{"plots":{"a;0;0":null,"a;9;9":{"owner":"00000000-0000-0000-0000-000000000007"},"b;1;1":{"owner":"00000000-0000-0000-0000-000000000007"}}}"#);
    lines.push("nonsense");
    fs::write(file(&folder), lines.join("\n")).unwrap();
    fs::write(folder.join("copies/plots-broken.log"), "nonsense\n").unwrap();
    let checked = check();
    assert_eq!(
        (checked.plots, checked.wrong.len(), checked.more),
        (399, 5, 0)
    );
    let wrong: Vec<_> = checked
        .wrong
        .iter()
        .map(|one| ENGLISH.text(&one.message()))
        .collect();
    for part in [
        "a;0;0: this plot is not in the file",
        "a;9;9: this plot is in the file, but not in memory",
        "b;1;1: this plot is another one in memory",
        "copies/plots-broken.log:1: this line was changed",
    ] {
        assert!(
            wrong.iter().any(|line| line.contains(part)),
            "{part}: {wrong:?}"
        );
    }
}

/// The world `a` is there with this identity and starts empty if it is another one. Answers
/// whether its plots have to be put aside.
fn arrives(trial: &Trial, identity: u128) -> bool {
    comes(trial, identity, true).is_other
}

fn comes(trial: &Trial, identity: u128, starts_empty: bool) -> Identified {
    let key = WORLD;
    let arrived: Result<_, Closed> = trial.store.change(&(), |view| {
        view.unload(key.index);
        view.load(key, "a");
        let number = view.find("a").unwrap().0;
        let rules = &mut view.area_mut(number).unwrap().rules;
        Arc::make_mut(rules).new_world_starts_empty = starts_empty;
        Ok(view.identify(key, identity))
    });
    arrived.unwrap()
}

const WORLD: WorldKey = WorldKey {
    index: 3,
    generation: 1,
};

/// The owners in the area `a`.
fn owners(trial: &Trial) -> Vec<u128> {
    let view = trial.store.get();
    let area = view.find("a").unwrap().1;
    let mut owners: Vec<_> = area
        .plots
        .iter()
        .flat_map(|(_, plot)| plot.owners().collect::<Vec<_>>())
        .collect();
    owners.sort_unstable();
    owners
}

#[test]
fn a_new_world_under_an_old_name_has_plots_of_its_own() {
    let folder = folder("store-worlds");
    let reading = Reading {
        now_ms: DAY,
        ..Reading::default()
    };
    let trial = open(&folder);
    // As the version before has left it: nothing says whose the plots are.
    let plot = trial.claim("a", id(1, 1), 7).unwrap();
    trial.claim("a", id(2, 2), 8).unwrap();
    trial.claim("b", id(1, 1), 9).unwrap();
    let backups = |name: &str| {
        folder
            .join(crate::backup::FOLDER)
            .join(crate::backup::folder_name(name))
    };
    fs::create_dir_all(backups("a")).unwrap();
    fs::write(backups("a").join("one"), "old").unwrap();
    assert!(!arrives(&trial, 1));
    let begun: Result<_, Closed> = trial.store.change(&(), |view| {
        let number = view.find("a").unwrap().0;
        view.delete(number, plot, Some(7)).map_err(|_| Closed)
    });
    begun.unwrap();
    trial.save(DAY);

    // Closed until its plots are exchanged.
    assert!(arrives(&trial, 2));
    assert_eq!(trial.claim("a", id(3, 3), 5), Err(Closed));
    let done = trial.store.exchange(&(), 2, &reading).unwrap();
    let aside = done[0].aside.clone().unwrap();
    assert!(aside.starts_with("a@19700102-000000-"), "{aside}");
    assert_eq!((done.len(), &done[0].back), (1, &None));
    assert_eq!(
        (owners(&trial), trial.store.get().works().iter().count()),
        (vec![], 0)
    );
    assert!(!backups("a").exists() && backups(&aside).join("one").exists());
    assert_eq!(plots(&trial.store.get()).len(), 1, "that of b stays");
    trial.claim("a", id(1, 1), 5).unwrap();
    trial.save(DAY);

    // Over a restart, and back. Nothing says that plots are left over.
    let trial = open(&folder);
    assert!(trial.loaded.is_empty(), "{:?}", trial.loaded);
    trial.store.tidy_exchanged().unwrap();
    assert!(backups(&aside).exists());
    assert!(!arrives(&trial, 2));
    assert_eq!(owners(&trial), [5]);
    assert!(arrives(&trial, 1));
    let done = trial.store.exchange(&(), 1, &reading).unwrap();
    assert_eq!(done[0].back.as_deref(), Some(&*aside));
    assert_eq!(
        (owners(&trial), trial.store.get().works().iter().count()),
        (vec![8], 1)
    );
    assert!(backups("a").join("one").exists());
    let text = fs::read_to_string(file(&folder)).unwrap();
    assert!(
        trial.store.check(&reading).unwrap().wrong.is_empty(),
        "{text}"
    );

    // The same world with another identity: one command, and the same one changes it back.
    let reading = Reading {
        now_ms: 2 * DAY,
        ..Reading::default()
    };
    let trial = open(&folder);
    assert!(arrives(&trial, 3));
    trial.store.exchange(&(), 3, &reading).unwrap();
    assert_eq!(owners(&trial), []);
    let (number, _) = trial.store.get().find("a").unwrap();
    let day = std::cell::Cell::new(2);
    let take_back = || {
        day.set(day.get() + 1);
        let reading = Reading {
            now_ms: day.get() * DAY,
            ..Reading::default()
        };
        trial.store.take_back(&(), number, &reading).unwrap()
    };
    assert_eq!(take_back()[0].aside, None);
    assert_eq!(owners(&trial), [8]);
    assert_eq!(take_back().len(), 1);
    assert_eq!(owners(&trial), [5]);
    assert_eq!(take_back().len(), 1);
    assert_eq!(owners(&trial), [8]);
    let trial = open(&folder);
    assert!(!arrives(&trial, 3));
    assert_eq!(
        (owners(&trial), trial.store.get().works().iter().count()),
        (vec![8], 1)
    );
}

#[test]
fn plots_stay_with_the_name_unless_a_world_starts_empty() {
    let folder = folder("store-worlds-kept");
    let reading = Reading {
        now_ms: DAY,
        ..Reading::default()
    };
    let trial = open(&folder);
    let quiet = Identified::default();
    assert_eq!(comes(&trial, 1, false), quiet);
    assert_eq!(comes(&trial, 2, false), quiet, "nothing to keep");
    trial.claim("a", id(1, 1), 7).unwrap();
    let kept = Identified {
        kept: vec!["a".into()],
        ..Identified::default()
    };
    assert_eq!(comes(&trial, 3, false), kept);
    trial.save(DAY);

    // A map that is copied afresh for each start.
    for world in [3, 4, 5] {
        let trial = open(&folder);
        assert!(trial.loaded.is_empty(), "{:?}", trial.loaded);
        assert_eq!(comes(&trial, world, false), quiet);
        assert_eq!(owners(&trial), [7]);
        trial.save(DAY);
    }

    // The setting changes nothing about the world that is there.
    let trial = open(&folder);
    assert_eq!(comes(&trial, 5, true), quiet);
    assert!(comes(&trial, 6, true).is_other);
    // Not exchanged yet when the setting is switched off.
    assert_eq!(comes(&trial, 6, false), quiet);
    assert_eq!(owners(&trial), [7]);
    assert!(comes(&trial, 8, true).is_other);
    trial.store.exchange(&(), 8, &reading).unwrap();
    assert_eq!(owners(&trial), []);
    trial.claim("a", id(1, 1), 9).unwrap();
    // Nothing comes back by itself, and nothing is lost.
    assert_eq!(comes(&trial, 6, false), kept);
    assert_eq!(owners(&trial), [9]);
    let (number, _) = trial.store.get().find("a").unwrap();
    trial.store.take_back(&(), number, &reading).unwrap();
    assert_eq!(owners(&trial), [7]);
}

#[test]
fn plots_of_two_worlds_survive_whenever_the_server_stops() {
    let folder = folder("store-worlds-crash");
    let trial = open(&folder);
    trial.claim("a", id(1, 1), 7).unwrap();
    arrives(&trial, 1);
    trial.save(DAY);
    let before = fs::read(file(&folder)).unwrap();
    let old = folder.join(crate::backup::FOLDER).join("a");
    fs::create_dir_all(&old).unwrap();
    arrives(&trial, 2);
    let reading = Reading {
        now_ms: DAY,
        ..Reading::default()
    };
    let done = trial.store.exchange(&(), 2, &reading).unwrap();
    let after = fs::read(file(&folder)).unwrap();
    assert!(after.starts_with(&before), "one line more");
    let aside = folder.join(crate::backup::FOLDER);
    let aside = aside.join(crate::backup::folder_name(
        done[0].aside.as_deref().unwrap(),
    ));
    assert!(aside.exists());
    // Whatever part of the line is there, the plots are those of one of both worlds.
    for end in (before.len()..=after.len()).step_by(7).chain([after.len()]) {
        fs::write(file(&folder), &after[..end]).unwrap();
        let again = open(&folder);
        again.store.tidy_exchanged().unwrap();
        let is_done = end >= after.len() - 1;
        assert_eq!(old.exists(), !is_done, "{end}");
        assert_eq!(aside.exists(), is_done, "{end}");
        assert_eq!(arrives(&again, 2), !is_done, "{end}");
        let owner: &[u128] = if is_done { &[] } else { &[7] };
        assert_eq!(owners(&again), owner, "{end}");
        if !old.exists() {
            continue;
        }
        fs::rename(&old, &aside).unwrap();
    }
}

#[test]
fn plots_go_and_come_back_with_a_world_that_was_deleted_on_purpose() {
    let folder = folder("store-worlds-purpose");
    let reading = Reading {
        now_ms: DAY,
        ..Reading::default()
    };
    let trial = open(&folder);
    comes(&trial, 1, false);
    trial.claim("a", id(1, 1), 7).unwrap();
    let is_gone = |trial: &Trial| trial.store.get().find("a").unwrap().1.is_gone;
    let part = |trial: &Trial, gone, next| trial.store.part(&(), "A", gone, next, &reading);

    // Told twice, as after a crash. A new world under the name has nothing of it.
    let aside = part(&trial, 1, None).unwrap()[0].aside.clone().unwrap();
    assert!(aside.ends_with(&soulkit::uuid::write(1)), "{aside}");
    assert_eq!(part(&trial, 1, None).unwrap(), []);
    let trial = open(&folder);
    assert!(trial.loaded.is_empty(), "{:?}", trial.loaded);
    assert!(is_gone(&trial) && owners(&trial).is_empty());

    // A copy under this name leaves the plots where they are.
    let bring = |trial: &Trial, whose, is_copy| {
        let store = &trial.store;
        let done = store.bring_back(&(), "a", ("a", whose), is_copy, &reading);
        done.unwrap().len()
    };
    assert_eq!((bring(&trial, 5, false), bring(&trial, 1, true)), (0, 1));
    assert_eq!((owners(&trial), is_gone(&trial)), (vec![7], false));
    comes(&trial, 2, false);
    part(&trial, 2, None).unwrap();
    comes(&trial, 1, false);
    assert_eq!(owners(&trial), []);
    assert_eq!((bring(&trial, 1, false), bring(&trial, 1, false)), (1, 0));
    assert_eq!(owners(&trial), [7]);

    // Another world takes its place and is there before anybody hears of it.
    assert_eq!(comes(&trial, 2, false).kept.len(), 1);
    trial.save(DAY);
    let trial = open(&folder);
    let done = part(&trial, 1, Some((2, "a"))).unwrap();
    assert!(done[0].aside.is_some() && done[0].back.is_some());
    assert_eq!(comes(&trial, 2, false), Identified::default());
    assert_eq!(owners(&trial), [7], "those of the copy");
    let wrong = trial.store.check(&reading).unwrap().wrong;
    assert!(wrong.is_empty(), "{wrong:?}");

    let copied: Result<_, Closed> = trial.store.change(&(), |view| {
        let copied = view.copy("a", "b");
        Ok((copied.len(), view.copy("a", "b").len()))
    });
    assert_eq!(copied.unwrap(), (1, 0));
}
