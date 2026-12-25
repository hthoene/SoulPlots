use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use soulkit::command::caller::OnlinePlayer;
use soulkit::command::players::{KnownPlayer, Players};
use soulkit::testing::Somebody;
use soulplots_core::flag::{Foreign, Kind};
use soulplots_core::grid::{PlotId, Side};
use soulplots_core::plot::{Home, Role};
use soulplots_core::view::View;
use soulplots_core::work::{Component, Order, Ordered};

use super::*;
use crate::SoulPlots;
use crate::access::Spot;
use crate::testing::{ANNA, BEN, CLEO, Town, english};

/// Lets a player have this many plots.
fn permit_plots(town: &Town, player: u128, count: u32) {
    let node = "soulplots.plot";
    town.permit(player, &format!("{node}.{count}"));
}

fn shop() -> Arc<str> {
    "my-shop".into()
}

fn by(player: Option<u128>) -> By {
    let plugin = shop();
    By { plugin, player }
}

/// The server as a call sees it now, with Anna and Ben in the game.
fn server(town: &Town) -> Somebody<SoulPlots> {
    let mut server = town.console();
    server.others.push(OnlinePlayer {
        id: ANNA,
        name: "Anna".to_owned(),
    });
    server
}

fn spot(town: &Town, x: i32, z: i32) -> Spot {
    Spot {
        area: town.area(),
        id: PlotId::new(x, z),
    }
}

/// Asks for a plot for a player, up to what has to wait for a file.
fn asked(
    town: &Town,
    server: &Somebody<SoulPlots>,
    (x, z): (i32, i32),
    player: u128,
    is_free: bool,
) -> Result<Reply<Spot>, Refusal> {
    let plots = Plots::At(spot(town, x, z));
    let wish = Claim {
        player,
        plots,
        is_free,
    };
    claim(server, &shop(), wish).map(|(_, reply)| reply)
}

fn finish<T>(reply: Result<Reply<T>, Refusal>, server: &Somebody<SoulPlots>) -> Result<T, Word> {
    let done = reply.and_then(|reply| match reply {
        Reply::Now(done) => Ok(done),
        Reply::Later(job) => job(server),
    });
    done.map_err(|why| {
        assert_ne!(english().text(&why.text), "");
        why.word
    })
}

fn get(town: &Town, plot: (i32, i32), player: u128, is_free: bool) -> Result<(), Word> {
    let server = server(town);
    finish(asked(town, &server, plot, player, is_free), &server).map(drop)
}

#[test]
fn of_two_claims_at_the_same_moment_one_wins() {
    let town = Town::new();
    town.pays(250.0);
    for (x, player) in [(5, ANNA), (6, BEN)] {
        town.plot(x, 5, player);
        permit_plots(&town, player, 9);
    }
    let server = server(&town);
    // Both have been allowed before either has changed anything.
    let [anna, ben] = [ANNA, BEN].map(|player| asked(&town, &server, (1, 1), player, false));
    assert!(matches!(
        (&anna, &ben),
        (Ok(Reply::Later(_)), Ok(Reply::Later(_)))
    ));
    assert_eq!(finish(anna, &server), Ok(spot(&town, 1, 1)));
    assert_eq!(finish(ben, &server), Err(Word::Exists));
    assert!(town.show(1, 1).unwrap().is_owner(ANNA));
    assert_eq!((town.purse(ANNA), town.purse(BEN)), (150.0, 250.0));
    assert_eq!(town.payments().len(), 2);
    assert_eq!(get(&town, (1, 1), BEN, true), Err(Word::Exists));
}

#[test]
fn limit_and_price_hold_unless_the_claim_is_free() {
    let town = Town::new();
    town.pays(120.0);
    assert_eq!(get(&town, (1, 1), ANNA, false), Err(Word::Limit));
    permit_plots(&town, ANNA, 2);
    assert_eq!(get(&town, (1, 1), ANNA, false), Ok(()));
    assert_eq!(get(&town, (3, 1), ANNA, false), Ok(()));
    assert_eq!(town.purse(ANNA), 20.0);
    assert_eq!(get(&town, (5, 1), ANNA, false), Err(Word::Limit));
    permit_plots(&town, ANNA, 9);
    assert_eq!(get(&town, (5, 1), ANNA, false), Err(Word::NoMoney));
    assert_eq!(get(&town, (5, 1), CLEO, false), Err(Word::Offline));
    assert!(town.show(5, 1).is_none());
    for (x, player) in [(5, ANNA), (7, CLEO)] {
        assert_eq!(get(&town, (x, 1), player, true), Ok(()));
        assert!(town.show(x, 1).unwrap().is_owner(player));
    }
    assert_eq!(town.purse(ANNA), 20.0);
    assert_eq!(town.payments().len(), 1);
    // The border and closed areas hold for everybody.
    town.border(60);
    assert_eq!(get(&town, (50, 1), ANNA, true), Err(Word::Unfit));
    town.edit(|area| area.is_open = false);
    assert_eq!(get(&town, (2, 2), ANNA, true), Err(Word::Closed));
}

#[test]
fn a_refused_claim_moves_no_money() {
    let town = Town::new();
    town.pays(250.0);
    town.plot(5, 5, ANNA);
    permit_plots(&town, ANNA, 9);
    let mut server = server(&town);
    server.plugins.refuse = vec!["what=claim".to_owned()];
    let refused = asked(&town, &server, (1, 1), ANNA, false);
    assert_eq!(finish(refused, &server), Err(Word::RefusedByPlugin));
    let heard = server.plugins.heard();
    assert!(
        heard[0]
            .1
            .contains("\nplayer=00000000-0000-0000-0000-000000000001\n")
    );
    assert!(heard[0].1.ends_with("by=my-shop\n"), "{heard:?}");
    assert_eq!(town.purse(ANNA), 250.0);
    assert_eq!(town.payments(), []);
    assert!(town.show(1, 1).is_none());
}

#[test]
fn a_payment_stays_open_if_the_server_stops_before_the_claim() {
    let town = Town::new();
    town.pays(250.0);
    town.plot(5, 5, ANNA);
    permit_plots(&town, ANNA, 9);
    let server = server(&town);
    let reply = asked(&town, &server, (1, 1), ANNA, false);
    town.stops(true);
    let stopped = catch_unwind(AssertUnwindSafe(|| finish(reply, &server)));
    assert!(stopped.is_err());
    town.stops(false);
    // The next start names it on the console, and the money can be given back.
    assert_eq!(town.open_payments(), [100.0]);
    assert_eq!(town.purse(ANNA), 150.0);
    assert!(town.show(1, 1).is_none());
}

#[test]
fn the_next_free_plots_are_claimed_and_joined_with_those_beside_them() {
    let town = Town::new();
    town.rules(|rules| rules.joins_claimed = true);
    let next = |size| {
        let server = server(&town);
        let plots = Plots::Next(town.area(), Size(size));
        let wish = Claim {
            player: CLEO,
            plots,
            is_free: true,
        };
        let claimed = claim(&server, &shop(), wish);
        finish(claimed.map(|(_, reply)| reply), &server)
    };
    let first = next([2, 1]).unwrap().id;
    let size = || town.show(first.x, first.z).unwrap().lots().len();
    assert_eq!(size(), 2);
    town.done();
    next([1, 1]).unwrap();
    assert_eq!(size(), 3);
    assert_eq!(next([0, 1]), Err(Word::Unfit));
    assert_eq!(next([9, 9]), Err(Word::Limit));
}

fn known(ids: &[u128]) -> Players {
    let known = ids.iter().map(|&id| KnownPlayer { id, name: None });
    Players {
        everyone: false,
        known: known.collect(),
    }
}

#[test]
fn a_change_is_made_as_a_whole_and_says_what_is_different() {
    let town = Town::new();
    town.plot(1, 1, ANNA);
    town.stand(BEN, 1, 1);
    let flag = |name: &str, is_hidden| Foreign {
        name: name.into(),
        kind: Kind::Whole,
        default: None,
        help: "".into(),
        is_hidden,
    };
    town.describe([flag("tax", false), flag("shop-data", true)]);
    let set = |changes: &Changes| {
        let server = server(&town);
        let changed = change(&server, &by(None), spot(&town, 1, 1), changes, &|_| true);
        (changed.map_err(|why| why.word), server.plugins.heard())
    };
    let text = |name: &str, text: &str| (name.to_owned(), Some(text.to_owned()));
    let all = Changes {
        flags: vec![
            text("pvp", "true"),
            text("tax", "5"),
            text("shop-data", "7"),
        ],
        trust: known(&[ANNA]),
        deny: known(&[BEN]),
        alias: Some(Some("castle".to_owned())),
        home: Some(Some(Home {
            at: [5.0, 64.0, 5.0],
            yaw: 0.0,
            pitch: 0.0,
        })),
        owner: Some(CLEO),
        ..Changes::default()
    };
    let (changed, heard) = set(&all);
    let changed = changed.unwrap();
    assert_eq!(
        changed.differs.join(" "),
        "alias denied flag.pvp flag.tax home owners trusted"
    );
    assert_eq!(changed.trips.len(), 1);
    let plot = town.show(1, 1).unwrap();
    assert!(plot.is_owner(CLEO));
    assert_eq!(town.list(1, 1, Role::Trusted), [ANNA]);
    assert_eq!(plot.foreign().len(), 2);
    let what = |(_, data): &(String, String)| data.lines().next().unwrap().to_owned();
    let what: Vec<_> = heard.iter().map(what).collect();
    let asked = ["flag", "flag", "owner", "trust", "deny"].map(|what| format!("what={what}"));
    assert_eq!(what, asked);
    assert_eq!(town.done(), [Order::Signs]);

    // The same again changes nothing and asks nobody.
    let (changed, heard) = set(&all);
    assert_eq!((changed.unwrap().differs, heard), (vec![], vec![]));
    assert_eq!(town.done(), []);
    for (wrong, word) in [
        (text("nonsense", "1"), Word::NotFound),
        (text("done", "1"), Word::NotFound),
        (text("tax", "much"), Word::Unreadable),
    ] {
        let changes = Changes {
            flags: vec![text("pvp", "false"), wrong],
            ..Changes::default()
        };
        assert_eq!(set(&changes).0, Err(word));
    }
    let far = Changes {
        flags: vec![text("pvp", "false")],
        home: Some(Some(Home {
            at: [50.0, 64.0, 5.0],
            yaw: 0.0,
            pitch: 0.0,
        })),
        ..Changes::default()
    };
    assert_eq!(set(&far).0, Err(Word::Unfit));
    assert_eq!(town.show(1, 1).unwrap(), plot);
}

#[test]
fn nothing_changes_that_was_not_seen_and_a_refusal_names_its_field() {
    let town = Town::new();
    town.plot(1, 1, ANNA);
    town.plot(2, 1, ANNA);
    town.change(2, 1, |plot| plot.set_alias(Some("inn")).unwrap());
    let before = town.view();
    let try_it = |changes: &Changes, refuses: &str, is_seen: &dyn Fn(&View) -> bool| {
        let mut server = server(&town);
        server.plugins.refuse = vec![refuses.to_owned()];
        let changed = change(&server, &by(None), spot(&town, 1, 1), changes, is_seen);
        let why = changed.unwrap_err();
        (why.word, why.field, server.plugins.heard().len())
    };
    let flag = |name: &str, value: &str| Changes {
        flags: vec![(name.to_owned(), Some(value.to_owned()))],
        ..Changes::default()
    };
    let alias = |name: &str| Changes {
        alias: Some(Some(name.to_owned())),
        ..Changes::default()
    };
    // Somebody was faster before the call, or while others were asked.
    let pvp = flag("pvp", "true");
    assert_eq!(try_it(&pvp, "nobody", &|_| false), (Word::Changed, None, 0));
    let looks = std::cell::Cell::new(0);
    let once = |_: &View| looks.replace(looks.get() + 1) == 0;
    assert_eq!(try_it(&pvp, "nobody", &once), (Word::Changed, None, 1));

    let of = |people: Players, owner| Changes {
        deny: people,
        owner,
        ..Changes::default()
    };
    for (changes, word, field) in [
        (flag("nonsense", "1"), Word::NotFound, "flags.nonsense"),
        (flag("pvp", "perhaps"), Word::Unreadable, "flags.pvp"),
        (pvp, Word::RefusedByPlugin, "flags.pvp"),
        (alias("a b"), Word::Unreadable, "alias"),
        (alias("inn"), Word::Exists, "alias"),
        (of(known(&[BEN]), None), Word::RefusedByPlugin, "deny"),
        (of(known(&[]), Some(BEN)), Word::RefusedByPlugin, "owner"),
    ] {
        let (is, named, _) = try_it(&changes, "what=", &|_| true);
        assert_eq!((is, named.as_deref()), (word, Some(field)));
    }
    assert!(town.view().has_same_plots(&before));
}

#[test]
fn an_order_is_noted_with_its_work_and_begins_once() {
    let town = Town::new();
    town.plot(1, 1, ANNA);
    town.plot(2, 1, ANNA);
    let order = |id: u128, x: i32, deed: Deed| {
        let server = server(&town);
        let begun = work(&server, &by(None), id, spot(&town, x, 1), deed);
        finish(begun, &server)
    };
    let first = order(1, 1, Deed::Clear).unwrap();
    assert!(!first.is_known);
    let noted = town.view();
    let noted = noted.works().get(first.work).unwrap().ordered.clone();
    assert_eq!(
        noted.map(|order| (order.id, order.plugin.clone())),
        Some((1, "my-shop".into()))
    );
    // The number counts, whatever else is asked for.
    let again = order(1, 2, Deed::Delete).unwrap();
    assert_eq!((again.work, again.is_known), (first.work, true));
    assert!(town.show(2, 1).is_some());
    assert_eq!(order(2, 1, Deed::Clear), Err(Word::Busy));
    assert_eq!(town.done(), [Order::Clear]);

    // Two at the same moment: the second one still sees the plots as they were.
    let before = server(&town);
    let deed = || Deed::Set(Component::Floor, "stone".to_owned());
    let same = |server| work(server, &by(None), 3, spot(&town, 1, 1), deed());
    let first = server(&town);
    let one = finish(same(&first), &first).unwrap();
    let other = finish(same(&before), &before).unwrap();
    assert_eq!((other.work, other.is_known), (one.work, true));
    assert_eq!(town.done().len(), 1);
}

#[test]
fn an_order_that_is_over_begins_nothing_any_more() {
    let town = Town::new();
    town.plot(1, 1, ANNA);
    let order = |id: u128| {
        let server = server(&town);
        let begun = work(&server, &by(None), id, spot(&town, 1, 1), Deed::Clear);
        finish(begun, &server).unwrap()
    };
    let known = Ordered {
        id: 1,
        plugin: "my-shop".into(),
    };
    let first = order(1);
    assert_eq!(
        standing(&town.view(), &known),
        Some(Standing::Open(first.work))
    );
    assert_eq!(town.view().works().open_orders("my-shop"), 1);
    assert_eq!(town.done(), [Order::Clear]);
    let Some(Standing::Ended(ended)) = standing(&town.view(), &known) else {
        panic!("it is not over");
    };
    assert_eq!((&*ended.work, ended.problem.as_deref()), ("clear", None));
    assert_eq!(town.view().works().open_orders("my-shop"), 0);
    let again = order(1);
    assert_eq!((again.is_known, again.ended), (true, Some(ended)));
    assert_eq!(town.view().works().iter().count(), 0);
    // Another plugin may have made up the same id.
    let other = Ordered {
        plugin: "jobs".into(),
        ..known
    };
    assert_eq!(standing(&town.view(), &other), None);
    assert!(!order(2).is_known);
}

#[test]
fn each_work_begins_as_its_command_does() {
    let town = Town::new();
    for (x, z) in [(1, 1), (2, 1), (4, 1), (6, 1), (8, 1)] {
        town.plot(x, z, ANNA);
    }
    let orders = std::cell::Cell::new(0);
    let order = |x: i32, deed: Deed| {
        let server = server(&town);
        orders.set(orders.get() + 1);
        let begun = work(
            &server,
            &by(Some(BEN)),
            orders.get(),
            spot(&town, x, 1),
            deed,
        );
        finish(begun, &server)?;
        let done = town.done();
        assert_eq!(done.len(), 1);
        Ok(done[0].name())
    };
    let to = |x: i32| spot(&town, x, 1);
    for (x, deed, answer) in [
        (1, Deed::Unlink, Err(Word::Unfit)),
        (1, Deed::Merge(Way::To(Side::West)), Err(Word::Unfit)),
        (1, Deed::Merge(Way::All), Ok("merge")),
        (1, Deed::Unlink, Ok("unlink")),
        (4, Deed::Copy(to(5)), Ok("copy")),
        (4, Deed::Copy(to(6)), Err(Word::Exists)),
        (6, Deed::Move(to(7)), Ok("move")),
        (7, Deed::Swap(to(8)), Ok("swap")),
        (8, Deed::Biome("minecraft:desert".to_owned()), Ok("biome")),
        (8, Deed::Biome("nowhere".to_owned()), Err(Word::NotFound)),
        (
            8,
            Deed::Set(Component::Floor, "stome".to_owned()),
            Err(Word::Unreadable),
        ),
        (8, Deed::Delete, Ok("delete")),
        (8, Deed::Clear, Err(Word::NotFound)),
    ] {
        assert_eq!(order(x, deed.clone()), answer, "{deed:?}");
    }
    assert!(town.show(5, 1).unwrap().is_owner(BEN));
    let paste = Deed::Paste(soulplots_core::schematic::Name::parse("house").unwrap());
    assert_eq!(order(1, paste), Err(Word::NotFound));
}

#[test]
fn others_learn_how_many_plots_somebody_may_have() {
    let town = Town::new();
    town.plot(1, 1, ANNA);
    town.plot(2, 1, ANNA);
    permit_plots(&town, ANNA, 5);
    let told = |player| {
        let told = limit(&server(&town), player, town.area());
        told.map_err(|refusal| refusal.word)
    };
    let (has, most, grants) = (2, Some(5), 0);
    assert_eq!(told(ANNA), Ok(Limit { has, most, grants }));
    // The plugin has every permission, but it is not about the plugin.
    assert_eq!(told(BEN).map(|limit| limit.most), Ok(Some(0)));
    assert_eq!(told(CLEO), Err(Word::Offline));
}

/// Runs a command of Anna's for a plugin: what she is told, or why not. A question begins with `?`.
fn for_anna(town: &Town, words: [&str; 3], is_agreed: bool) -> Result<Vec<String>, String> {
    let server = server(town);
    let anna = Behalf::new(&server, &shop(), ANNA);
    let grid = soulplots_core::grid::Grid::new(10, 4, None).unwrap();
    let [x, z] = grid.middle(PlotId::new(-1, -1));
    let world = "minecraft:overworld".to_owned();
    let anna = anna.standing(world, soulkit::pos::BlockPos::new(x, 0, z));
    let text = |line: &soulkit::message::Message| english().text(line);
    match anna.run(words, is_agreed) {
        Ok(said) => Ok(said.lines.iter().map(text).collect()),
        Err(Stopped::Ask(what)) => Err(format!("? {}", text(&what))),
        Err(Stopped::Refused(why)) => Err(text(&why.text)),
    }
}

#[test]
fn for_a_player_the_commands_run_with_their_own_rights() {
    let town = Town::new();
    town.plot(1, 1, ANNA);
    town.plot(4, 4, BEN);
    let trust = |plot| for_anna(&town, [plot, "trust", "Ben"], false);
    assert!(trust("world;1;1").unwrap_err().contains("soulplots.trust"));
    town.permit(ANNA, "soulplots.trust");
    assert!(trust("world;1;1").unwrap_err().ends_with("trust.1."));
    town.permit(ANNA, &format!("soulplots.trust.{}", 1));
    assert_eq!(trust("world;1;1").map(drop), Ok(()));
    assert_eq!(town.list(1, 1, Role::Trusted), [BEN]);
    // What only admins may does not go over.
    for node in ["soulplots.admin", "soulplots.admin.command.trust"] {
        town.permit(ANNA, node);
    }
    assert!(trust("world;4;4").is_err());
    assert_eq!(town.list(4, 4, Role::Trusted), []);

    town.permit(ANNA, "soulplots.auto");
    permit_plots(&town, ANNA, 1);
    let auto = || for_anna(&town, ["", "auto", ""], false);
    assert!(auto().unwrap_err().ends_with("plot.2."));
    permit_plots(&town, ANNA, 2);
    assert!(auto().is_ok());
    assert_eq!(town.view().plots_of(ANNA).count(), 2);
}

#[test]
fn for_a_player_what_is_lost_is_asked_and_others_are_not_agreed_for() {
    let town = Town::new();
    town.plot(1, 1, ANNA);
    town.plot(2, 1, BEN);
    let nodes = [
        "soulplots.clear",
        "soulplots.merge",
        "soulplots.merge.other",
        "soulplots.confirm.bypass",
    ];
    for node in nodes {
        town.permit(ANNA, node);
    }
    let clear = ["world;1;1", "clear", ""];
    let asked = for_anna(&town, clear, false).unwrap_err();
    assert!(asked.starts_with("? "), "{asked}");
    let merge = for_anna(&town, ["world;1;1", "merge", "east"], true);
    assert!(merge.unwrap_err().contains("has to agree"));
    assert_eq!(town.done(), []);
    assert!(for_anna(&town, clear, true).is_ok());
    let id = PlotId::new(1, 1);
    let view = town.view();
    assert!(view.area(town.area()).unwrap().locks.by(id).is_some());
    assert_eq!(town.done(), [Order::Clear]);
}
