use std::collections::BTreeMap;

use soulkit::message::Message;
use soulkit_api::Fault;
use soulkit_api::tools::{End, MOST_GUIDE};
use soulkit_server::sdk::{BlockPos, Uuid};
use soulplots_api as api;
use soulplots_commands::access::Spot;
use soulplots_core::flag;
use soulplots_core::grid::PlotId;
use soulplots_core::plot::Role;

use super::super::tests::{ANNA, BEN, edit, view};
use super::records::{Change, Search};
use super::{GUIDE, change, contains, ground, meanings, one, some};

fn names(id: u128) -> Option<String> {
    (id == ANNA).then(|| "Anna".to_owned())
}

#[test]
fn a_plot_is_told_with_names() {
    let (mut view, area) = view();
    edit(&mut view, area, (1, 1), |plot| {
        assert!(plot.flags.set(flag::PVP, flag::Value::Switch(true)));
        plot.members.put(BEN, Role::Trusted).unwrap();
        plot.members.set_everybody(Some(Role::Denied));
    });
    let days = 86_400_000 * 3 + 10;
    let told = one(&view, api::Which::of("plots", "2;1"), true, (days, &names)).unwrap();
    assert_eq!(
        (&*told.plot, told.parts.len(), told.owned),
        ("1;1", 2, true)
    );
    assert_eq!(told.owners, ["Anna"]);
    assert_eq!(told.trusted, ["00000000-0000-0000-0000-000000000002"]);
    assert_eq!((&*told.denied[0], told.claimed_days_ago), ("*", Some(3)));
    assert_eq!(told.flags["pvp"], "true");
    assert!(told.versions.unwrap().contains_key("flags.pvp") && !told.in_work);

    let search = |owner, count| {
        let search = Search {
            area: None,
            owner: None,
            member: None,
            after: None,
            count,
        };
        some(&view, search, [owner, None], &names).unwrap()
    };
    let anna = search(Some(ANNA), 50);
    assert_eq!(
        (anna.plots.len(), anna.plots[0].parts, anna.next),
        (1, 2, None)
    );
    let first = search(None, 1);
    assert!(first.plots.len() == 1 && first.next.is_some());
}

#[test]
fn a_plot_has_to_lie_in_the_area_with_its_roads() {
    let (view, area) = view();
    let id = PlotId::new(1, 1);
    let grid = view.area(area).unwrap().plots.grid();
    let (from, to) = (grid.plot(id).min, grid.plot(PlotId::new(2, 1)).max);
    let block = |[x, z]: [i32; 2], y| BlockPos { x, y, z };
    let is_in = |by: i32, low: i32, heights| {
        let corners = [
            block(to.map(|at| at + by), 319),
            block(from.map(|at| at - by), low),
        ];
        contains(&view, Spot { area, id }, corners, heights)
    };
    assert!(is_in(4, -64, Some([-64, 319])));
    assert!(!is_in(3, -64, Some([-64, 319])));
    assert!(!is_in(4, 0, Some([-64, 319])));
    assert!(is_in(4, 0, None));
}

fn nothing() -> Change {
    Change {
        area: "plots".to_owned(),
        plot: "1;1".to_owned(),
        remove: Vec::new(),
        trust: Vec::new(),
        add: Vec::new(),
        deny: Vec::new(),
        flags: BTreeMap::new(),
        alias: None,
        expects: BTreeMap::new(),
    }
}

#[test]
fn a_change_for_a_player_is_typed_as_commands() {
    let (view, _) = view();
    let mut change = nothing();
    change.trust = vec!["Ben".to_owned(), "*".to_owned()];
    change.flags = [("pvp", Some("true")), ("fly", None)]
        .map(|(name, value)| (name.to_owned(), value.map(str::to_owned)))
        .into();
    change.alias = Some("inn".to_owned());
    let expected = [
        ("trust", "Ben,*"),
        ("flag remove", "fly"),
        ("flag set", "pvp true"),
        ("alias", "set inn"),
    ];
    let lines = change::lines(&view, &change).unwrap();
    assert_eq!(
        lines,
        expected.map(|(name, behind)| (name, behind.to_owned()))
    );

    let is_refused = |edit: &dyn Fn(&mut Change)| {
        let mut change = nothing();
        edit(&mut change);
        change::lines(&view, &change).is_err()
    };
    assert!(is_refused(&|it| it.trust = vec!["Ben Cleo".to_owned()]));
    assert!(is_refused(&|it| it.alias = Some("a b".to_owned())));
    assert!(is_refused(&|it| {
        it.flags.insert("no-such-flag".to_owned(), None);
    }));
}

#[test]
fn an_order_is_followed_to_its_end() {
    let end = |problem: Option<&str>| {
        let id = (Uuid::from_u128(7), "soulmcp".to_owned());
        let place = ["plots".to_owned(), "1;1".to_owned()];
        let done = api::Done::new(id, api::Deed::Clear, place, problem.map(str::to_owned));
        ground::told(api::Progress::ended(done), false)
    };
    let done = end(None);
    assert!(done.end == Some(End::Done) && done.answer.is_some());
    let failed = end(Some("no room"));
    assert_eq!(failed.end, Some(End::Failed));
    assert_eq!(failed.text.as_deref(), Some("no room"));
    let running = ground::told(api::Progress::new(api::State::Running), true);
    assert!(running.end.is_none() && running.text.unwrap().contains("cannot be stopped"));
}

#[test]
fn flags_are_explained() {
    assert!(GUIDE.chars().count() <= MOST_GUIDE);
    let (view, _) = view();
    let say = |message: &Message| message.render(&|key| Some(key.to_owned()));
    let found = meanings(&view, Some("PVP"), &say).flags;
    assert!(
        found
            .iter()
            .any(|flag| flag.name == "pvp" && flag.values.is_some())
    );
    let all = meanings(&view, None, &say).flags;
    assert!(all.len() > found.len() && all.iter().all(|flag| flag.values.is_none()));
    assert!(matches!(
        one(&view, api::Which::of("plots", "x"), false, (0, &names)),
        Err(Fault::Refused(_))
    ));
}
