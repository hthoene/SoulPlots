use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use soulkit::command::caller::OnlinePlayer;
use soulkit::files::Problem;
use soulkit::testing::{English, folder};
use soulkit_api::panel::testing::Trial;
use soulkit_api::panel::{
    Apply, Asked, Asks, Block, Change, Changed, Counts, End, Limits, List, Options, Order, Origin,
    Outcome, Owner as _, PageText, Person as Who, Press, Reader, verify_page,
};
use soulkit_api::tools::json;
use soulkit_api::{Fault, Reason, Refused};
use soulkit_protect::State;
use soulkit_server::Wait;
use soulkit_server::api::Tell;
use soulkit_server::sdk::Uuid;
use soulkit_server::sdk::calls::Data;
use soulplots_api::SAVED;
use soulplots_commands::testing::{ANNA, BEN, CLEO, Town, english};
use soulplots_core::flag::{self, Decimal, Flag, Kind, Value};
use soulplots_core::plot::Role;
use soulplots_core::settings::{Areas, Edit};

use super::plots::PAGE;
use super::settings::{AREAS, EXPIRY, SETTINGS};
use super::works::NEW_OWNER;
use super::*;
use crate::files::{Files, NotChanged};

/// The small server of the commands. Anna and Ben are in the game.
struct Square {
    town: Town,
    saving: Soon,
    /// What is on the disk.
    written: Mutex<Arc<View>>,
    is_read: AtomicBool,
}

impl Ground for Square {
    fn view(&self) -> Arc<View> {
        Arc::new(self.town.view())
    }

    fn is_read(&self) -> bool {
        self.is_read.load(Ordering::Relaxed)
    }

    fn written(&self) -> Written {
        Written {
            view: Arc::clone(&self.written.lock().unwrap()),
            problem: None,
        }
    }

    fn saving(&self) -> &Soon {
        &self.saving
    }

    fn with<R>(&self, _: &str, run: impl FnOnce(Asker<'_>) -> R) -> R {
        let mut server = self.town.console();
        for (id, name) in [(ANNA, "Anna"), (BEN, "Ben")] {
            if server.others.iter().all(|one| one.id != id) {
                let name = name.to_owned();
                server.others.push(OnlinePlayer { id, name });
            }
        }
        run(&server)
    }

    fn follow_up(&self, _: Option<u128>, _: Said) {}

    fn name(&self, player: u128) -> Option<String> {
        let names = [(ANNA, "Anna"), (BEN, "Ben"), (CLEO, "Cleo")];
        let name = names.into_iter().find(|(id, _)| *id == player);
        name.map(|(_, name)| name.to_owned())
    }

    fn player(&self, name: &str) -> Option<u128> {
        [ANNA, BEN, CLEO]
            .into_iter()
            .find(|id| self.name(*id).unwrap().eq_ignore_ascii_case(name))
    }

    fn open_orders(&self, view: &View, plugin: &str) -> usize {
        view.works().open_orders(plugin)
    }

    fn most_orders(&self) -> usize {
        8
    }

    fn stage(&self, _: WorkNo) -> String {
        "works".to_owned()
    }
}

/// Anna has 1;1 and 3;3, Ben has 2;1.
fn square() -> Arc<Square> {
    let town = Town::new();
    town.plot(1, 1, ANNA);
    town.plot(3, 3, ANNA);
    town.plot(2, 1, BEN);
    let wait = Wait {
        quiet: Duration::ZERO,
        most: Duration::ZERO,
    };
    Arc::new(Square {
        written: Mutex::new(Arc::new(town.view())),
        town,
        saving: Soon::new("Trying", wait, || Ok::<_, String>(())),
        is_read: AtomicBool::new(true),
    })
}

/// The settings of a folder, without a server.
struct Quiet {
    files: Files,
    english: English,
}

impl Rules for Quiet {
    fn files(&self) -> &Files {
        &self.files
    }

    fn follow(&self) {
        self.files.follow_config(&());
    }

    fn edit<E>(
        &self,
        is_dry: bool,
        plan: impl FnOnce(&Areas) -> Result<Vec<Edit>, E>,
    ) -> Result<(), NotChanged<E>> {
        self.files.edit_areas(&(), is_dry, plan)
    }

    fn say(&self, message: &Message) -> String {
        self.english.text(message)
    }
}

fn quiet(folder: PathBuf) -> Arc<Quiet> {
    let state = Arc::new(State::new(View::default()));
    let (files, problems) = Files::open(folder, state, Tell::new(SAVED));
    assert!(problems.iter().all(Problem::is_notice), "{problems:?}");
    Arc::new(Quiet {
        files,
        english: english(),
    })
}

fn pages_of(square: &Arc<Square>) -> Pages {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    panel(square, &quiet(folder(&format!("page-{number}"))))
}

fn reader(pages: &Pages, who: Who) -> Reader<'_> {
    let ask = |function: &str, request: Data| Ok(pages.answer(function, &request));
    Reader::new(ask, Asked::by(who))
}

fn anna() -> Who {
    Who::player(Uuid::from_u128(ANNA), "Anna")
}

fn name(square: &Square, id: &str) -> String {
    let view = square.town.view();
    let area = view.area(square.town.area()).unwrap();
    format!("{} {id}", area.name)
}

/// Sets one value as somebody who has just looked.
fn set(
    square: &Square,
    who: &Reader<'_>,
    (id, plot): (&str, &str),
    (path, value): (&str, impl Into<Data>),
) -> Result<Outcome<Vec<Changed>>, Fault> {
    let object = name(square, plot);
    let seen = who.read_all(PAGE, Some(&object)).unwrap();
    let version = seen.values[path].version.clone();
    let change = Change::on(PAGE, Some(&object)).set(path, value, version);
    who.apply(Apply::new(id, vec![change]))
}

fn refusal<T: std::fmt::Debug>(answer: Result<T, Fault>) -> Refused {
    match answer {
        Err(Fault::Refused(refused)) => refused,
        other => panic!("{other:?}"),
    }
}

fn list(names: &[String]) -> Data {
    Data::List(names.iter().map(|name| name.as_str().into()).collect())
}

/// `RECORD_PAGES=<folder>` writes down there what is said, as SoulKit keeps it of every version.
#[test]
fn the_page_keeps_to_the_interface() {
    let square = square();
    let folder = folder("page-trial");
    fs::write(folder.join("worlds.toml"), "[worlds.a]\n[worlds.b]\n").unwrap();
    let pages = panel(&square, &quiet(folder));
    let mut trial = Trial::new(&pages)
        .settled(|| square.saving.finish())
        .example(EXPIRY, "creative", BTreeMap::new())
        .value("flags.plot-title", "\"One\" \"two\"")
        .value("flags.feed", "5 2")
        .value("flags.heal", "5 2")
        .value("flags.keep", "true")
        .value("flags.music", "music_disc_cat")
        .value("alias", "castle");
    let record = std::env::var_os("RECORD_PAGES").map(PathBuf::from);
    if let Some(folder) = &record {
        trial = trial.write_down(folder, "soulplots");
    }
    let tried = trial.run();
    assert_eq!((tried.pages, tried.objects), (4, 1), "{tried:?}");
    if let Some(folder) = record {
        record_work(&square, &pages, &folder);
    }
}

/// Writes down a work from the question to its end, which a trial does not begin, behind what is there.
fn record_work(square: &Square, pages: &Pages, folder: &Path) {
    let count = Cell::new(fs::read_dir(folder).unwrap().count());
    let write = |kind: &str, data: Data| {
        count.set(count.get() + 1);
        let file = folder.join(format!("{:02}-soulplots.{kind}.json", count.get()));
        let text = serde_json::to_string_pretty(&json::from_data(data)).unwrap();
        fs::write(file, text + "\n").unwrap();
    };
    let ask = |function: &str, request: Data| {
        let answer = pages.answer(function, &request);
        write(&format!("{function}.request"), request);
        write(&format!("{function}.answer"), answer.clone());
        Ok(answer)
    };
    let console = Reader::new(ask, Asked::by(Who::new(Asks::Console)));
    let mut press = Press::new("clear-1", PAGE, "clear");
    press.object = Some(name(square, "2;1"));
    let asked = console.press(press.clone());
    assert!(matches!(asked, Ok(Outcome::Ask(_))), "{asked:?}");
    (press.id, press.asked) = ("clear-2".to_owned(), true);
    let begun = console.press(press);
    assert!(matches!(begun, Ok(Outcome::Order(_))), "{begun:?}");
    let far = || console.order(Order::new("clear-2")).unwrap().end;
    assert_eq!(far(), None);
    let work = square.town.view().works().iter().next().unwrap().0;
    square.town.end(work);
    *square.written.lock().unwrap() = square.view();
    assert_eq!(far(), Some(End::Done));
}

/// `UPDATE_PAGES=1` writes what the pages say of themselves into `lang/pages`.
#[test]
fn pages_have_their_texts() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang/pages");
    pages_of(&square()).check_texts(folder);
}

#[test]
fn the_page_can_be_described_before_the_areas_are_read() {
    let page = PageText::new(super::blocks::all(&View::default()));
    verify_page(&page, &Limits::new()).unwrap();
}

#[test]
fn every_flag_can_be_set_and_is_as_the_answer_says() {
    let square = square();
    let pages = pages_of(&square);
    let console = reader(&pages, Who::new(Asks::Console));
    let sample = |flag: Flag| -> Data {
        match flag.kind() {
            Kind::Switch => true.into(),
            Kind::Whole => 3.into(),
            Kind::Decimal => 5.into(),
            Kind::Choice(names) => names[0][0].into(),
            Kind::Text => "&6Hi, you".into(),
            Kind::TwoTexts => "\"one\"".into(),
            Kind::Item => "minecraft:Music_Disc_Cat".into(),
            Kind::Blocks => list(&["minecraft:Stone".to_owned(), "stone".to_owned()]),
            Kind::Words => list(&["Home".to_owned(), "spawn".to_owned()]),
            Kind::Interval => "5".into(),
            Kind::Until => "5w3h".into(),
            Kind::Moment => 1.into(),
        }
    };
    let object = name(&square, "1;1");
    let seen = console.read_all(PAGE, Some(&object)).unwrap();
    // A plot of the server has no owner, which is another matter.
    let flags = Flag::all().filter(|flag| !flag.is_internal() && *flag != flag::SERVER_PLOT);
    for (at, flag) in flags.enumerate() {
        let path = format!("flags.{}", flag.name());
        let version = seen.values[&path].version.clone();
        let change = Change::on(PAGE, Some(&object)).set(&*path, sample(flag), version);
        let done = console.apply(Apply::new(at.to_string(), vec![change]));
        let Ok(Outcome::Done { done, .. }) = done else {
            panic!("{path}: {done:?}");
        };
        let now = console.read_all(PAGE, Some(&object)).unwrap();
        assert!(now.values[&path].value.is_some(), "{path}");
        let said = &done[0].values[&path].version;
        assert_eq!(*said, now.values[&path].version, "{path}");
    }
    let price = square.town.show(1, 1).unwrap().flags.get(flag::PRICE);
    assert_eq!(price, Decimal::new(5.0).map(Value::Decimal));
}

#[test]
fn whoever_changes_plots_needs_the_permissions_of_the_commands() {
    let square = square();
    let pages = pages_of(&square);
    for node in [
        "soulplots.list",
        concat!("soulplots.list", ".all"),
        "soulplots.info",
        "soulplots.trust",
        concat!("soulplots.trust", ".2"),
        "soulplots.confirm.bypass",
        "soulplots.clear",
    ] {
        square.town.permit(ANNA, node);
    }
    let anna = reader(&pages, anna());
    let trusted = || ("trusted", list(&[object::uuid(CLEO)]));
    let done = set(&square, &anna, ("1", "1;1"), trusted());
    assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
    assert_eq!(square.town.list(1, 1, Role::Trusted), [CLEO]);
    let refused = refusal(set(&square, &anna, ("2", "2;1"), trusted()));
    assert_eq!(refused.reason, Reason::NotAllowed, "{refused}");
    assert_eq!(refused.places()[0].path.as_deref(), Some("trusted"));
    let refused = refusal(set(&square, &anna, ("3", "1;1"), ("flags.pvp", true)));
    assert_eq!(refused.reason, Reason::NotAllowed, "{refused}");
    let everybody = [object::uuid(CLEO), "n:*".to_owned()];
    let everybody = ("trusted", list(&everybody));
    let refused = refusal(set(&square, &anna, ("4", "1;1"), everybody));
    assert!(
        refused.text.contains("soulplots.trust.everyone"),
        "{refused}"
    );
    // Nobody is let off a question here.
    let press = |id: &str, plot: &str| {
        let mut press = Press::new(id, PAGE, "clear");
        press.object = Some(name(&square, plot));
        press
    };
    assert!(matches!(anna.press(press("5", "1;1")), Ok(Outcome::Ask(_))));
    let refused = refusal(anna.press(press("6", "2;1")));
    assert_eq!(refused.reason, Reason::NotAllowed, "{refused}");

    let guest = reader(&pages, Who::new(Asks::Guest));
    let refused = refusal(set(&square, &guest, ("7", "1;1"), ("alias", "castle")));
    assert_eq!(refused.reason, Reason::NotAllowed);
    let cleo = reader(&pages, Who::player(Uuid::from_u128(CLEO), "Cleo"));
    let refused = refusal(set(&square, &cleo, ("8", "1;1"), ("alias", "castle")));
    assert_eq!(refused.reason, Reason::Offline);
    let agent = reader(&pages, Who::new(Asks::Agent));
    let done = set(&square, &agent, ("9", "2;1"), ("alias", "castle"));
    assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
}

#[test]
fn people_come_go_and_move_all_or_nothing() {
    let square = square();
    let pages = pages_of(&square);
    let console = reader(&pages, Who::new(Asks::Console));
    square.town.change(1, 1, |plot| {
        plot.members.put(CLEO, Role::Trusted).unwrap();
        plot.members.put(9, Role::Added).unwrap();
    });
    let object = name(&square, "1;1");
    let seen = console.read_all(PAGE, Some(&object)).unwrap();
    let all = |lists: [(&str, Vec<String>); 3], alias: &str| {
        let change = Change::on(PAGE, Some(&object));
        let change = lists.iter().fold(change, |change, (path, who)| {
            change.set(*path, list(who), seen.values[*path].version.clone())
        });
        let version = seen.values["alias"].version.clone();
        change.set("alias", alias, version)
    };
    let wanted = || {
        [
            ("trusted", vec!["n:*".to_owned()]),
            ("added", Vec::new()),
            ("denied", vec![object::uuid(CLEO)]),
        ]
    };
    let before = square.town.show(1, 1);
    let refused = refusal(console.apply(Apply::new("1", vec![all(wanted(), "ben")])));
    assert_eq!(
        refused.places()[0].path.as_deref(),
        Some("alias"),
        "{refused}"
    );
    assert_eq!(square.town.show(1, 1), before);
    let mut both = wanted();
    both[1].1.push(object::uuid(CLEO));
    let refused = refusal(console.apply(Apply::new("2", vec![all(both, "castle")])));
    assert_eq!(refused.reason, Reason::Invalid, "{refused}");
    let mut named = wanted();
    named[1].1.push("n:Cleo".to_owned());
    let refused = refusal(console.apply(Apply::new("3", vec![all(named, "castle")])));
    assert!(refused.text.contains(&object::uuid(CLEO)), "{refused}");
    let done = console.apply(Apply::new("4", vec![all(wanted(), "castle")]));
    assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
    let plot = square.town.show(1, 1).unwrap();
    assert_eq!(plot.members.everybody(), Some(Role::Trusted));
    assert_eq!(plot.members.named(CLEO), Some(Role::Denied));
    assert_eq!(
        (plot.members.named(9), plot.alias()),
        (None, Some("castle"))
    );
}

#[test]
fn a_new_owner_is_chosen_by_name_and_nobody_is_everybody() {
    let square = square();
    let pages = pages_of(&square);
    let console = reader(&pages, Who::new(Asks::Console));
    let proposed = |path: &str, typed: &str| {
        let mut options = Options::new(PAGE, path);
        options.object = Some(name(&square, "1;1"));
        options.text = Some(typed.to_owned());
        let found = console.options(options).unwrap().options;
        found
            .into_iter()
            .filter_map(|one| one.title)
            .collect::<BTreeSet<_>>()
    };
    let named = |names: &[&str]| BTreeSet::from_iter(names.iter().map(|&name| name.to_owned()));
    assert_eq!(proposed(NEW_OWNER, ""), named(&["Anna", "Ben"]));
    assert_eq!(proposed(NEW_OWNER, "cleo"), named(&["Cleo"]));
    assert_eq!(proposed("trusted", "ever"), named(&["Everybody"]));
}

#[test]
fn a_button_that_says_it_asks_always_does() {
    let square = square();
    square.town.plot(1, 2, ANNA);
    let pages = pages_of(&square);
    let console = reader(&pages, Who::new(Asks::Console));
    let promised = |block: &Block| block.get::<bool>("asks") == Some(true);
    let buttons = super::works::buttons();
    assert_eq!(buttons.iter().filter(|block| !promised(block)).count(), 2);
    let ben = object::uuid(BEN);
    let typed = [
        ("merge-way", "south"),
        ("set-part", "floor"),
        ("set-blocks", "stone"),
        ("biome-name", "minecraft:plains"),
        ("paste-name", "house"),
        ("copy-to", "9;9"),
        ("move-to", "9;9"),
        ("swap-to", "2;1"),
        (NEW_OWNER, &ben),
    ];
    // Joined plots, so that one can be taken apart.
    let joined = console.press({
        let mut press = Press::new("join", PAGE, "merge");
        (press.object, press.asked) = (Some(name(&square, "1;1")), true);
        press.values.insert("merge-way".into(), "south".into());
        press
    });
    assert!(joined.is_ok(), "{joined:?}");
    for (work, _) in square.town.view().works().iter() {
        square.town.end(work);
    }
    for button in buttons.iter().filter(|block| promised(block)) {
        let mut press = Press::new(button.id(), PAGE, button.id());
        press.object = Some(name(&square, "1;1"));
        for field in button.blocks() {
            let path = field.path().unwrap();
            let value = typed.iter().find(|(name, _)| *name == path).unwrap().1;
            press.values.insert(path.into(), value.into());
        }
        let asked = console.press(press);
        assert!(
            matches!(asked, Ok(Outcome::Ask(_))),
            "{}: {asked:?}",
            button.id()
        );
    }
}

#[test]
fn work_is_over_once_that_is_on_the_disk() {
    let square = square();
    let pages = pages_of(&square);
    let console = reader(&pages, Who::new(Asks::Console));
    let press = |id: &str, asked| {
        let mut press = Press::new(id, PAGE, "clear");
        (press.object, press.asked) = (Some(name(&square, "2;1")), asked);
        console.press(press)
    };
    let Ok(Outcome::Ask(question)) = press("1", false) else {
        panic!("it has not asked");
    };
    assert!(
        question.contains("2;1") && question.contains("Ben"),
        "{question}"
    );
    let begun = press("1-asked", true);
    assert!(matches!(begun, Ok(Outcome::Order(_))), "{begun:?}");
    let far = || console.order(Order::new("1-asked")).unwrap();
    assert_eq!((far().end, far().cancel), (None, Some(false)));
    // The same plugin after a crash.
    let again = pages_of(&square);
    let again = reader(&again, Who::new(Asks::Console));
    let mut repeated = Press::new("1-asked", PAGE, "clear");
    (repeated.object, repeated.asked) = (Some(name(&square, "2;1")), true);
    let repeated = again.press(repeated);
    assert!(matches!(repeated, Ok(Outcome::Order(_))), "{repeated:?}");
    assert_eq!(square.town.view().works().iter().count(), 1);

    let work = square.town.view().works().iter().next().unwrap().0;
    square.town.end(work);
    assert_eq!(far().end, None);
    *square.written.lock().unwrap() = square.view();
    assert_eq!(far().end, Some(End::Done));

    // Right after a start, a work the plots do not know yet is not lost.
    let other = || again.order(Order::new("2-asked"));
    assert!(other().is_err());
    square.is_read.store(false, Ordering::Relaxed);
    assert_eq!(other().unwrap().end, None);
}

#[test]
fn what_an_owner_hides_only_those_see_who_may() {
    let square = square();
    let pages = pages_of(&square);
    for node in [
        "soulplots.list",
        concat!("soulplots.list", ".all"),
        "soulplots.info",
    ] {
        square.town.permit(ANNA, node);
    }
    let hide = |plot: &mut Plot| assert!(plot.flags.set(flag::HIDE_INFO, Value::Switch(true)));
    square.town.change(2, 1, hide);
    square.town.change(3, 3, hide);
    let anna = reader(&pages, anna());
    let names = || {
        let rows = anna.list(List::new(PAGE)).unwrap().rows;
        rows.into_iter().map(|row| row.object).collect::<Vec<_>>()
    };
    assert_eq!(names(), [name(&square, "1;1"), name(&square, "3;3")]);
    let hidden = anna.read_all(PAGE, Some(&name(&square, "2;1")));
    assert_eq!(refusal(hidden).reason, Reason::NotFound);
    square.town.permit(ANNA, "soulplots.admin.info.force");
    assert_eq!(names().len(), 3);
}

#[test]
fn an_area_says_itself_what_differs_and_the_ground_is_locked() {
    let folder = folder("page-areas");
    let file = folder.join("worlds.toml");
    fs::write(&file, "# Mine.\n[worlds.a]\nmisc_spawn_unowned = true\n").unwrap();
    let quiet = quiet(folder);
    let pages = panel(&square(), &quiet);
    let console = reader(&pages, Who::new(Asks::Console));
    let read = || console.read_all(AREAS, Some("a")).unwrap().values;
    let seen = read();
    let height = &seen["world.max_height"];
    assert_eq!(
        (&height.value, &height.from),
        (&Some(320.into()), &Some(Origin::Above))
    );
    assert_eq!(seen["count"].value, Some(1.into()));
    let set = |id: &str, path: &str, value: Data| {
        let version = read()[path].version.clone();
        let change = Change::on(AREAS, Some("a")).set(path, value, version);
        console.apply(Apply::new(id, vec![change]))
    };
    // Edited by hand meanwhile: that stays, and waits until it is read.
    let edited =
        fs::read_to_string(&file).unwrap() + "[worlds.a.strict]\npushing-vehicles = true\n";
    fs::write(&file, &edited).unwrap();
    let done = set("1", "world.max_height", 200.into());
    assert!(
        matches!(done, Ok(Outcome::Done { saved: true, .. })),
        "{done:?}"
    );
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("pushing-vehicles = true"), "{text}");
    assert!(text.contains("max_height = 200"), "{text}");
    let areas = quiet.files.areas();
    let now = areas.get("a").unwrap();
    assert_eq!(
        (now.world.max_height, now.strict.pushing_vehicles),
        (200, false)
    );
    assert_eq!(
        read()["strict.pushing-vehicles"].counts,
        Some(Counts::Reload)
    );

    for (id, path, value) in [
        ("2", "plot.size", 9.into()),
        ("3", "world.max_height", (-70).into()),
        (
            "4",
            "flags",
            Data::Fields([("pvp".to_owned(), "seven".into())].into()),
        ),
    ] {
        let refused = refusal(set(id, path, value));
        assert_eq!(refused.reason, Reason::Invalid, "{refused}");
        assert_eq!(refused.places()[0].path.as_deref(), Some(path), "{refused}");
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn settings_count_at_once_also_in_areas_and_those_that_do_not_fit_are_refused() {
    let folder = folder("page-settings");
    fs::write(folder.join("worlds.toml"), "[worlds.a]\n").unwrap();
    let quiet = quiet(folder);
    let pages = panel(&square(), &quiet);
    let console = reader(&pages, Who::new(Asks::Console));
    let set = |id: &str, path: &str, value: Data| {
        let seen = console.read_all(SETTINGS, None).unwrap().values;
        let change = Change::on(SETTINGS, None).set(path, value, seen[path].version.clone());
        console.apply(Apply::new(id, vec![change]))
    };
    let flags = |value: &str| Data::Fields([("pvp".to_owned(), value.into())].into());
    let refused = refusal(set("1", "area-defaults.flags", flags("seven")));
    let path = refused.places()[0].path.clone();
    assert_eq!(path.as_deref(), Some("area-defaults.flags"), "{refused}");
    let done = set("2", "area-defaults.flags", flags("true"));
    assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
    assert_eq!(quiet.files.areas().get("a").unwrap().flags["pvp"], "true");
    let done = set("3", "queue.max-iteration-time", 20.into());
    let Ok(Outcome::Done { done, .. }) = done else {
        panic!("{done:?}")
    };
    let time = &done[0].values["queue.max-iteration-time"];
    assert_eq!(time.counts, Some(Counts::Restart));
    let settings = quiet.files.settings();
    assert_eq!(settings.queue.max_iteration_time, 10);
    let waiting = quiet.files.config().waiting();
    assert_eq!(waiting.len(), 1, "{waiting:?}");
}
