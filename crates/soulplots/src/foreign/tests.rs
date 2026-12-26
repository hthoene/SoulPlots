use std::collections::BTreeMap;

use soulkit_api::{Fault, Page, Reason, Value};
use soulkit_server::sdk::{BlockPos, Uuid};
use soulplots_api::{
    self as api, At, Blocks, By, Change, Flags, Kind, List, NewFlags, On, Part, Place, Seen,
    Stored, Version, Versions, Which, Who,
};
use soulplots_commands::access::Spot;
use soulplots_core::flag::{self, Defaults, Foreign, Kind as FlagKind, NoFlag};
use soulplots_core::grid::{Grid, PlotId, Side};
use soulplots_core::plot::{AnyFlag, Home, Plot, Role};
use soulplots_core::set::Plots;
use soulplots_core::store::Written;
use soulplots_core::view::{Area, AreaNo, View, WorldKey};

use super::values::Values;
use super::{change, flags, here, list, saved};

const WORLD: WorldKey = WorldKey {
    index: 0,
    generation: 1,
};
pub const ANNA: u128 = 1;
pub const BEN: u128 = 2;

/// Plots of 10 blocks with roads of 4, as in the tests of the commands: 1;1 and 2;1 are one plot of
/// Anna, 4;4 is Ben's.
pub fn view() -> (View, AreaNo) {
    let mut view = View::default();
    let mut plots = Plots::new(Grid::new(10, 4, None).unwrap());
    for (x, z, owner) in [(1, 1, ANNA), (2, 1, ANNA), (4, 4, BEN)] {
        let plot = Plot::new(PlotId::new(x, z), owner, 5);
        plots.insert(plot).unwrap();
    }
    plots.join(PlotId::new(1, 1), Side::East).unwrap();
    let area = view.insert(Area::new("plots", "plots", plots)).unwrap();
    view.load(WORLD, "plots");
    (view, area)
}

pub fn edit(view: &mut View, area: AreaNo, (x, z): (i32, i32), change: impl FnOnce(&mut Plot)) {
    let area = view.area_mut(area).unwrap();
    let number = area.plots.at(PlotId::new(x, z)).unwrap();
    area.plots.change(number, change).unwrap();
}

/// The middle of a plot, or as far beside it.
fn block(view: &View, (x, z): (i32, i32), [by_x, by_z]: [i32; 2]) -> BlockPos {
    let (_, area) = view.find("plots").unwrap();
    let [x, z] = area.plots.grid().middle(PlotId::new(x, z));
    let (x, z) = (x + by_x, z + by_z);
    BlockPos { x, y: 64, z }
}

fn at(view: &View, at: BlockPos) -> Option<Place> {
    let asked = At {
        world: "minecraft:plots".to_owned(),
        at: Some(at),
        places: None,
    };
    here::plots_at(view, WORLD, &asked).unwrap().place
}

fn which(plot: &str) -> Which {
    Which::of("plots", plot).with_versions()
}

fn reason(result: Result<impl Sized, Fault>) -> Reason {
    match result {
        Err(Fault::Refused(refused)) => refused.reason,
        Err(fault) => panic!("{fault}"),
        Ok(_) => panic!("it is not refused"),
    }
}

/// The name of the field that is wrong.
fn mistake(result: Result<impl Sized, Fault>) -> String {
    match result {
        Err(Fault::Failed(error)) => error.to_string(),
        _ => panic!("it is no mistake"),
    }
}

fn flag(view: &View, asked: &Flags) -> Result<Option<String>, Fault> {
    let world = asked.world.is_some().then_some(WORLD);
    let values = here::flags_at(view, world, asked)?;
    Ok(values.flags.into_values().next().unwrap())
}

fn flag_at(view: &View, name: &str, at: BlockPos) -> Option<String> {
    let asked = Flags {
        flags: vec![name.to_owned()],
        world: Some("minecraft:plots".to_owned()),
        at: Some(at),
        area: None,
        plot: None,
    };
    flag(view, &asked).unwrap()
}

fn flag_of(view: &View, name: &str, plot: &str) -> Result<Option<String>, Fault> {
    let asked = Flags {
        flags: vec![name.to_owned()],
        world: None,
        at: None,
        area: Some("plots".to_owned()),
        plot: Some(plot.to_owned()),
    };
    flag(view, &asked)
}

#[test]
fn each_part_of_a_merged_plot_answers_the_same() {
    let (mut view, area) = view();
    edit(&mut view, area, (1, 1), |plot| {
        assert!(plot.flags.set(flag::PVP, flag::Value::Switch(true)));
        plot.members.put(BEN, Role::Trusted).unwrap();
        plot.members.set_everybody(Some(Role::Denied));
        plot.set_alias(Some("inn")).unwrap();
        plot.edit_more(|more| {
            more.home = Some(Home {
                at: [1.5, 64.0, 2.0],
                yaw: 90.0,
                pitch: 0.0,
            });
        });
    });
    let [one, other] = ["1;1", "2;1"].map(|id| list::one(&view, &which(id)).unwrap());
    assert_eq!(one.clone().into_data(), other.into_data());
    assert_eq!((&*one.plot, one.owned), ("1;1", true));
    assert_eq!((one.plots.len(), one.boxes.len()), (2, 2));
    assert_eq!(one.boxes[1].max_x - one.boxes[1].min_x, 9);
    assert!(one.is_owner(Uuid::from_u128(ANNA)));
    assert_eq!(one.trusted, [Who::Player(Uuid::from_u128(BEN))]);
    assert_eq!(one.denied, [Who::Everybody]);
    assert_eq!((one.alias.as_deref(), one.claimed), (Some("inn"), Some(5)));
    assert_eq!(one.home.map(|home| (home.z, home.yaw)), Some((2.0, 90.0)));
    assert_eq!(one.flags["pvp"], "true");

    // In both, and on the road that was between them.
    let places = [((1, 1), [0, 0]), ((2, 1), [0, 0]), ((1, 1), [7, 0])];
    for (plot, by) in places {
        let place = block(&view, plot, by);
        let there = at(&view, place).unwrap();
        assert_eq!((there.on, there.plot.as_deref()), (On::Plot, Some("1;1")));
        assert!(there.owned);
        assert_eq!(flag_at(&view, "pvp", place).as_deref(), Some("true"));
    }
    for id in ["1;1", "2;1"] {
        let value = flag_of(&view, "pvp", id).unwrap();
        assert_eq!(value.as_deref(), Some("true"));
    }
}

#[test]
fn roads_crossings_and_what_lies_outside() {
    let (mut view, area) = view();
    // The road beside a plot, below the merged one, and a crossing.
    for (plot, by) in [((4, 4), [7, 0]), ((1, 1), [0, 7]), ((4, 4), [7, 7])] {
        let there = at(&view, block(&view, plot, by)).unwrap();
        assert_eq!((there.on, there.plot, there.owned), (On::Road, None, false));
        assert_eq!(there.area, "plots");
    }
    let free = at(&view, block(&view, (3, 3), [0, 0])).unwrap();
    assert_eq!((free.plot.as_deref(), free.owned), (Some("3;3"), false));
    let free = list::one(&view, &which("3;3")).unwrap();
    assert!(!free.owned && free.owners.is_empty() && free.boxes.len() == 1);

    // What an area says for plots does not count on its roads.
    let mut rules = soulplots_core::view::Rules::default();
    let mut flags = flag::Flags::default();
    assert!(flags.set(flag::PVP, flag::Value::Switch(true)));
    rules.flags = Defaults::new(flags);
    view.area_mut(area).unwrap().follow(&rules.into());
    let [plot, road] = [[0, 0], [7, 0]].map(|by| block(&view, (4, 4), by));
    assert_eq!(flag_at(&view, "pvp", plot).as_deref(), Some("true"));
    assert_eq!(flag_at(&view, "pvp", road).as_deref(), Some("false"));
    let value = flag_of(&view, "pvp", "3;3").unwrap();
    assert_eq!(value.as_deref(), Some("true"));

    let limits = soulplots_core::grid::Limits::between(PlotId::new(1, 1), PlotId::new(2, 2));
    let small = Plots::new(Grid::new(10, 4, Some(limits)).unwrap());
    view.area_mut(area).unwrap().plots = small;
    let outside = BlockPos {
        x: -500,
        y: 64,
        z: 0,
    };
    assert!(at(&view, outside).is_none());
    assert_eq!(flag_at(&view, "pvp", outside), None);
    let asked = At {
        world: "minecraft:plots".to_owned(),
        at: None,
        places: Some(vec![outside, BlockPos { x: 5, y: 0, z: 5 }]),
    };
    let places = here::plots_at(&view, WORLD, &asked)
        .unwrap()
        .places
        .unwrap();
    assert!(places[0].is_none() && places[1].is_some());
    assert_eq!(reason(list::one(&view, &which("3;3"))), Reason::NotFound);
}

#[test]
fn what_cannot_be_answered_says_why() {
    let (mut view, area) = view();
    assert_eq!(reason(list::one(&view, &which("one"))), Reason::NotFound);
    assert_eq!(reason(flag_of(&view, "pvpp", "1;1")), Reason::NotFound);
    let ask = |at, places| At {
        world: "minecraft:plots".to_owned(),
        at,
        places,
    };
    let place = BlockPos { x: 0, y: 0, z: 0 };
    let both = here::plots_at(&view, WORLD, &ask(Some(place), Some(vec![place])));
    assert!(mistake(both).contains("the field places"));
    let none = here::plots_at(&view, WORLD, &ask(None, None));
    assert!(mistake(none).contains("the field at"));
    let many = ask(None, Some(vec![place; 1001]));
    assert_eq!(reason(here::plots_at(&view, WORLD, &many)), Reason::Limit);
    let list = |after: Option<&str>, count| List {
        after: after.map(str::to_owned),
        count,
        ..List::all()
    };
    assert!(mistake(list::some(&view, &list(None, 0))).contains("the field count"));
    assert!(mistake(list::some(&view, &list(Some("1;1"), 5))).contains("the field after"));

    view.area_mut(area).unwrap().is_open = false;
    assert_eq!(reason(list::one(&view, &which("1;1"))), Reason::Closed);
    let asked = ask(Some(block(&view, (1, 1), [0, 0])), None);
    assert_eq!(reason(here::plots_at(&view, WORLD, &asked)), Reason::Closed);
    // A list of everything has what there is.
    assert!(list::some(&view, &List::all()).unwrap().entries.is_empty());
}

#[test]
fn a_hidden_flag_is_only_told_by_its_name() {
    let (mut view, area) = view();
    let data = Foreign {
        name: "shop-data".into(),
        kind: FlagKind::Text,
        default: None,
        help: "".into(),
        is_hidden: true,
    };
    assert_eq!(view.foreign_mut().add("shop", [data]), []);
    let known = AnyFlag::find("shop-data", view.foreign()).unwrap();
    edit(&mut view, area, (1, 1), |plot| {
        known
            .put(plot, Some(flag::Value::Text("5".into())))
            .unwrap();
    });
    assert!(list::one(&view, &which("1;1")).unwrap().flags.is_empty());
    let value = flag_of(&view, "shop-data", "1;1").unwrap();
    assert_eq!(value.as_deref(), Some("5"));
}

#[test]
fn flags_of_two_plugins_come_and_come_back() {
    const TAX: api::Flag<u32> = api::Flag::new("town-tax", "What a sale costs.").default("5");
    const FLOOR: api::Flag<Blocks> = api::Flag::new("town-floor", "What the floor is made of.");
    let mut view = view().0;
    let mut takes_in = |plugin: &str, adds: Vec<api::NewFlag>| {
        let (known, mut refused) = flags::read(NewFlags { flags: adds });
        refused.extend(view.foreign_mut().add(plugin, known));
        let refused = refused.into_iter();
        let lines = refused.map(|(name, why)| format!("{name}: {why}"));
        lines.collect::<Vec<_>>().join("; ")
    };
    assert_eq!(
        takes_in("taxes", vec![TAX.describe(), FLOOR.describe()]),
        ""
    );
    let mut long = TAX.describe();
    long.help = format!(" a\n{}", "b".repeat(300));
    let (read, _) = flags::read(NewFlags { flags: vec![long] });
    assert!(read[0].help.starts_with("a bb") && read[0].help.len() == 256);
    let mut day = TAX.describe();
    (day.name, day.kind) = ("town-day".to_owned(), "weekday".into());
    let other = vec![
        TAX.describe(),
        api::Flag::<String>::new("town-floor", "").describe(),
        api::Flag::<bool>::new("pvp", "").describe(),
        day,
    ];
    assert_eq!(
        takes_in("fights", other),
        "town-day: the kinds are switch, whole, decimal, text, words and blocks; town-floor: taxes \
         has a flag with this name already, of another kind; pvp: SoulPlots has a flag with this \
         name itself"
    );
    let mut wrong = TAX.describe();
    wrong.default = Some("much".to_owned());
    assert_eq!(
        takes_in("more", vec![wrong]),
        format!("town-tax: {}", NoFlag::Default)
    );
    assert_eq!(
        takes_in("taxes", vec![TAX.describe(), FLOOR.describe()]),
        ""
    );
    let value = flag_of(&view, "town-tax", "4;4").unwrap();
    assert_eq!(value.as_deref(), Some("5"));
}

#[test]
fn areas_say_what_they_are() {
    let (mut view, area) = view();
    let limits = soulplots_core::grid::Limits::between(PlotId::new(1, 1), PlotId::new(2, 3));
    let plots = Plots::new(Grid::new(20, 6, Some(limits)).unwrap());
    view.insert(Area::new("town:inner", "town", plots)).unwrap();
    let id = |world| (world == WORLD).then(|| "minecraft:plots".to_owned());
    let levels = |number| {
        (number == area).then_some(soulplots_core::blank::Levels {
            lowest: 1,
            floor: 62,
            wall: 62,
            highest: 63,
        })
    };
    let areas = list::areas(&view, &levels, &id).areas;
    let [plots, inner] = areas.as_slice() else {
        panic!("{areas:?}");
    };
    assert_eq!((&plots.kind, plots.plots), (&Kind::Normal, 2));
    assert_eq!(plots.world_id.as_deref(), Some("minecraft:plots"));
    assert_eq!(
        plots.heights.as_ref().map(|heights| heights.floor),
        Some(62)
    );
    assert_eq!(
        (&inner.kind, inner.size_x, inner.road),
        (&Kind::Partial, 20, 6)
    );
    assert_eq!((&*inner.first, &*inner.last), ("1;1", "2;3"));
    assert!(inner.world_id.is_none() && inner.heights.is_none());
}

/// All plots a list has, in parts. `between` gets what was told after each part and changes the plots.
fn all(
    view: &mut View,
    wanted: &List,
    mut between: impl FnMut(&mut View, &[soulplots_api::Plot]),
) -> Vec<soulplots_api::Plot> {
    let (mut told, mut after) = (Vec::new(), wanted.after.clone());
    loop {
        let list = List {
            after,
            ..wanted.clone()
        };
        let Page { entries, next } = list::some(view, &list).unwrap();
        told.extend(entries);
        if next.is_none() {
            return told;
        }
        after = next;
        between(view, &told);
    }
}

#[test]
fn a_hundred_thousand_plots_while_others_are_claimed() {
    const EACH: i32 = 316;
    let (mut view, area) = view();
    let mut plots = Plots::new(Grid::new(10, 4, None).unwrap());
    for x in 0..EACH {
        for z in 0..=EACH {
            // One player with nearly all of them would make each new plot slower than the last.
            let owner = if z == 7 {
                BEN
            } else {
                1000 + u128::from(x.unsigned_abs())
            };
            plots
                .insert(Plot::new(PlotId::new(x, z), owner, 0))
                .unwrap();
        }
    }
    let count = plots.len();
    assert!(count > 100_000);
    view.area_mut(area).unwrap().plots = plots;
    // Another area follows.
    let mut small = Plots::new(Grid::new(10, 4, None).unwrap());
    small.insert(Plot::new(PlotId::new(0, 0), BEN, 0)).unwrap();
    view.insert(Area::new("small", "small", small)).unwrap();

    let wanted = List {
        count: 1000,
        only: Some(vec![Part::Owners]),
        ..List::all()
    };
    // After each part one is claimed, and the one where the next part goes on is given up.
    let mut claimed = 0;
    let told = all(&mut view, &wanted, |view, told| {
        let plots = &mut view.area_mut(area).unwrap().plots;
        claimed += 1;
        let new = Plot::new(PlotId::new(-claimed, 0), ANNA, 0);
        plots.insert(new).unwrap();
        let last = PlotId::parse(&told.last().unwrap().plot).unwrap();
        plots.remove(plots.at(last).unwrap()).unwrap();
    });
    let mut seen = BTreeMap::new();
    for plot in &told {
        *seen
            .entry((plot.area.clone(), plot.plot.clone()))
            .or_insert(0) += 1;
        assert!(plot.boxes.is_empty() && plot.owners.len() == 1);
    }
    assert!(seen.values().all(|times| *times == 1));
    // Everything that was there all the time, and what was claimed meanwhile.
    for (number, area) in view.areas() {
        for (_, plot) in area.plots.iter() {
            let key = (area.name.to_string(), plot.id().to_string());
            assert!(seen.contains_key(&key), "{number:?} {key:?}");
        }
    }
    assert!(told.len() > count);

    let of_ben = List {
        owner: Some(Uuid::from_u128(BEN)),
        count: 100,
        ..List::all()
    };
    let told = all(&mut view, &of_ben, |_, _| {});
    assert!(told.len() > 300 && told.iter().all(|plot| plot.is_owner(Uuid::from_u128(BEN))));
    let here = List {
        area: Some("small".to_owned()),
        ..of_ben
    };
    assert_eq!(all(&mut view, &here, |_, _| {}).len(), 1);
}

#[test]
fn lists_of_a_member() {
    let (mut view, area) = view();
    edit(&mut view, area, (1, 1), |plot| {
        plot.members.put(BEN, Role::Added).unwrap();
    });
    edit(&mut view, area, (4, 4), |plot| {
        plot.members.put(ANNA, Role::Denied).unwrap();
    });
    let of = |member| List {
        member: Some(Uuid::from_u128(member)),
        ..List::all()
    };
    let told = list::some(&view, &of(BEN)).unwrap().entries;
    assert_eq!((told.len(), &*told[0].plot), (1, "1;1"));
    assert!(list::some(&view, &of(ANNA)).unwrap().entries.is_empty());
}

#[test]
fn a_change_is_read_as_it_was_sent() {
    let [anna, ben] = [ANNA, BEN].map(Uuid::from_u128);
    let sent = Change::of("plots", "1;1").trust(anna).trust(anna);
    let sent = sent
        .trust(Who::Everybody)
        .deny(ben)
        .no_flag("pvp")
        .no_home();
    let name = |id| (id == ANNA).then(|| "Anna".to_owned());
    let read = change::changes(sent, &name).unwrap();
    assert!(read.trust.everyone && read.trust.known.len() == 1);
    assert_eq!(read.trust.known[0].name.as_deref(), Some("Anna"));
    assert_eq!(
        (read.deny.known[0].id, &read.deny.known[0].name),
        (BEN, &None)
    );
    assert_eq!(read.flags, [("pvp".to_owned(), None)]);
    assert!(read.home == Some(None) && read.alias.is_none() && read.owner.is_none());
}

fn spot(area: AreaNo, x: i32, z: i32) -> Spot {
    let id = PlotId::new(x, z);
    Spot { area, id }
}

/// What the call would be refused with if somebody has seen this.
fn conflict(view: &View, spot: Spot, seen: &[(&str, Version)]) -> Option<Vec<api::Conflict>> {
    let values = Values::at(view, spot, view.foreign());
    let seen = seen
        .iter()
        .map(|(name, version)| ((*name).to_owned(), version.clone()));
    let expected = change::expected(values, seen.collect()).unwrap();
    if change::is_seen(&expected, values) {
        return None;
    }
    let refused = change::conflict(view, spot, &expected, |_| Some(By::console()));
    assert_eq!(refused.reason, Reason::Conflict);
    let all = refused.conflicts();
    assert_eq!(refused.get::<String>("field"), Some(all[0].field.clone()));
    Some(all)
}

#[test]
fn nobody_overwrites_what_they_have_not_seen() {
    let (mut view, area) = view();
    let set = |view: &mut View, value: bool| {
        edit(view, area, (1, 1), |plot| {
            assert!(plot.flags.set(flag::PVP, flag::Value::Switch(value)));
        });
    };
    set(&mut view, true);
    // Any part of a merged plot stands for the whole.
    let (here, part) = (spot(area, 1, 1), spot(area, 2, 1));
    let first = list::one(&view, &which("1;1")).unwrap();
    assert_eq!(
        first.versions,
        list::one(&view, &which("2;1")).unwrap().versions
    );
    let names: Vec<_> = first.versions.keys().map(String::as_str).collect();
    let all = [
        "added",
        "alias",
        "denied",
        "flags",
        "flags.pvp",
        "home",
        "owners",
        "trusted",
    ];
    assert_eq!(names, all);
    assert_eq!(first.version("alias"), Version::none());
    let pvp = || ("flags.pvp", first.version("flags.pvp"));
    assert!(conflict(&view, part, &[pvp()]).is_none());

    set(&mut view, false);
    let conflicts = conflict(&view, part, &[pvp(), ("alias", Version::none())]).unwrap();
    let [one] = &conflicts[..] else {
        panic!("{conflicts:?}");
    };
    let now = list::one(&view, &which("1;1")).unwrap();
    assert_eq!((&*one.field, one.index), ("flags.pvp", None));
    assert_eq!(
        (&one.value, &one.version),
        (&Some("false".into()), &now.version("flags.pvp"))
    );
    assert_eq!(one.by, Some(By::console()));
    // Another flag is no conflict, also one that was not there. All of them together are.
    let other = [
        ("flags.pve", Version::none()),
        ("owners", first.version("owners")),
    ];
    assert!(conflict(&view, here, &other).is_none());
    let flags = [("flags", first.version("flags"))];
    assert!(conflict(&view, here, &flags).is_some());
    set(&mut view, true);
    assert!(conflict(&view, here, &[pvp(), ("flags", first.version("flags"))]).is_none());

    // It is gone, which is a conflict as well and not a mistake.
    let plots = &mut view.area_mut(area).unwrap().plots;
    plots.remove(plots.at(PlotId::new(1, 1)).unwrap()).unwrap();
    let gone = conflict(&view, here, &[("owners", first.version("owners"))]).unwrap();
    assert_eq!(
        (&gone[0].value, &gone[0].version),
        (&None, &Version::none())
    );
    let free = list::one(&view, &which("1;1")).unwrap();
    assert!(
        free.versions
            .values()
            .all(|version| *version == Version::none())
    );

    let values = Values::at(&view, here, view.foreign());
    let expects = |name: &str| Versions::from([(name.to_owned(), Version::none())]);
    let wrong = change::expected(values, expects("colour"));
    assert!(mistake(wrong).contains("expects.colour"));
    let unknown = change::expected(values, expects("flags.no-such"));
    assert_eq!(reason(unknown), Reason::NotFound);
}

#[test]
fn a_change_answers_the_versions_of_what_it_names() {
    let (view, area) = view();
    let answered = |change: Change| {
        let changes = change::changes(change, &|_| None).unwrap();
        let values = Values::at(&view, spot(area, 1, 1), view.foreign());
        let names = change::seen(values, &changes, Vec::new()).into_keys();
        names.collect::<Vec<_>>().join(" ")
    };
    let change = || Change::of("plots", "1;1");
    assert_eq!(answered(change()), "");
    assert_eq!(answered(change().no_alias().no_home()), "alias home");
    assert_eq!(answered(change().no_flag("pvp")), "flags flags.pvp");
    assert_eq!(
        answered(change().add(Who::Everybody)),
        "added denied trusted"
    );
    let given = change().owner(Uuid::from_u128(BEN));
    assert_eq!(answered(given), "added denied owners trusted");
}

#[test]
fn flags_of_other_plugins_have_versions_before_and_after_their_plugin() {
    let (mut view, area) = view();
    let name = "flags.shop-tax";
    edit(&mut view, area, (1, 1), |plot| {
        plot.edit_more(|more| more.set_foreign("shop-tax", Some("7")))
            .unwrap();
    });
    let version = |view: &View| {
        let field = change::field(name).unwrap();
        Values::at(view, spot(area, 1, 1), view.foreign()).version(&field)
    };
    let before = version(&view);
    assert_ne!(before, Version::none());
    assert!(conflict(&view, spot(area, 1, 1), &[(name, before.clone())]).is_none());
    let tax = |is_hidden| Foreign {
        name: "shop-tax".into(),
        kind: FlagKind::Whole,
        default: Some("1".into()),
        help: "".into(),
        is_hidden,
    };
    assert_eq!(view.foreign_mut().add("shop", [tax(false)]), []);
    assert_eq!(version(&view), before);
    assert_eq!(
        list::one(&view, &which("1;1")).unwrap().version(name),
        before
    );
    // A hidden one has a version for whoever knows its name.
    view.foreign_mut().add("shop", [tax(true)]);
    assert_eq!(version(&view), before);
    assert_eq!(
        list::one(&view, &which("1;1")).unwrap().version(name),
        Version::none()
    );
}

#[test]
fn versions_say_what_is_on_the_disk() {
    let (mut view, area) = view();
    let in_file = view.clone();
    let versions = |view: &View| list::one(view, &which("4;4")).unwrap().versions;
    let first = versions(&view);
    edit(&mut view, area, (4, 4), |plot| {
        plot.set_alias(Some("inn")).unwrap();
    });
    let second = versions(&view);
    let ask = |view: &View, file: &View, versions: &Versions, problem: Option<&str>| {
        let written = Written {
            view: file.clone().into(),
            problem: problem.map(Into::into),
        };
        let seen = Seen {
            area: "plots".to_owned(),
            plot: "4;4".to_owned(),
            versions: versions.clone(),
        };
        let kept = saved::are_saved(view, &written, &[seen]).unwrap();
        (kept.plots[0].clone(), kept.all, kept.text)
    };
    let full = || Some("the disk is full".to_owned());
    assert_eq!(
        ask(&view, &in_file, &second, None),
        (Stored::Waiting, false, None)
    );
    let failed = ask(&view, &in_file, &second, full().as_deref());
    assert_eq!(failed, (Stored::Failed, false, full()));
    assert_eq!(ask(&view, &in_file, &first, None).0, Stored::Different);
    assert_eq!(
        ask(&view, &view, &second, None),
        (Stored::Saved, true, None)
    );
    // What this change has not touched is on the disk all the time.
    let owners = Versions::from([("owners".to_owned(), first["owners"].clone())]);
    assert_eq!(
        ask(&view, &in_file, &owners, full().as_deref()).0,
        Stored::Saved
    );
    // After a crash the file counts, and the change is lost.
    assert_eq!(ask(&in_file, &in_file, &second, None).0, Stored::Different);

    let seen = |area: &str, name: &str| Seen {
        area: area.to_owned(),
        plot: "4;4".to_owned(),
        versions: Versions::from([(name.to_owned(), Version::none())]),
    };
    let ask = |all: &[Seen]| saved::are_saved(&view, &Written::default(), all);
    // The plugin of this flag may come later, and nobody has set it.
    let kept = ask(&[seen("plots", "flags.town-tax")]).unwrap();
    assert_eq!(kept.plots, [Stored::Saved]);
    let wrong = ask(&[seen("plots", "alias"), seen("plots", "colour")]);
    assert!(mistake(wrong).contains("plots[1].versions.colour"));
    assert_eq!(reason(ask(&[seen("away", "alias")])), Reason::NotFound);
    let many: Vec<_> = (0..1001).map(|_| seen("plots", "alias")).collect();
    assert_eq!(reason(ask(&many)), Reason::Limit);
    assert_eq!(ask(&[]).unwrap().plots, []);
}
