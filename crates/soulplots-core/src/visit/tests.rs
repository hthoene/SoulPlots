//! Who comes in, what holds there and what is said, on a road of four blocks between plots of ten.

use std::sync::Arc;

use soulkit::pos::BlockPos;
use soulkit_protect::effect::{GameMode, Time, Weather};

use super::*;
use crate::decide::{Pass, Why};
use crate::flag::{self, Defaults, Flag, Flags, Reading, Value};
use crate::grid::{Grid, Limits, PlotId, Side as Edge};
use crate::plot::{Plot, Role};
use crate::set::Plots;
use crate::settings::Titles;
use crate::view::{Area, AreaNo, Rules, View, WorldKey};

const KEY: WorldKey = WorldKey {
    index: 0,
    generation: 0,
};
const OWNER: u128 = 1;
const TRUSTED: u128 = 2;
const ADDED: u128 = 3;
const DENIED: u128 = 4;
const GUEST: u128 = 5;

/// 1;1 (blocks 2 to 11) is the owner's, joined with 2;1 (16 to 25). 1;2 is empty.
struct Town {
    view: View,
    area: AreaNo,
}

impl Town {
    fn new() -> Self {
        let mut plots = Plots::new(Grid::new(10, 4, None).unwrap());
        let mut plot = Plot::new(PlotId::new(1, 1), OWNER, 0);
        for (player, role) in [
            (TRUSTED, Role::Trusted),
            (ADDED, Role::Added),
            (DENIED, Role::Denied),
        ] {
            assert_eq!(plot.members.put(player, role), Ok(true));
        }
        plots.insert(plot).unwrap();
        plots
            .insert(Plot::new(PlotId::new(2, 1), OWNER, 0))
            .unwrap();
        plots.join(PlotId::new(1, 1), Edge::East).unwrap();
        let mut view = View::default();
        let area = view.insert(Area::new("town", "town", plots)).unwrap();
        view.load(KEY, "town");
        Self { view, area }
    }

    fn area(&mut self) -> &mut Area {
        self.view.area_mut(self.area).unwrap()
    }

    fn rules(&mut self, change: impl FnOnce(&mut Rules)) {
        change(Arc::make_mut(&mut self.area().rules));
    }

    fn set(&mut self, flag: Flag, text: &str) {
        let plots = &mut self.area().plots;
        let plot = plots.at(PlotId::new(1, 1)).unwrap();
        plots
            .change(plot, |plot| put(&mut plot.flags, flag, text))
            .unwrap();
    }

    fn enter(&self, from: At, to: At, how: How, player: u128) -> Result<(), Why> {
        enter(&self.view, Some(from), to, how, player)
    }

    fn stay(&self, player: u128) -> Stay {
        stay(&self.view, PLOT, player, true, |_| false)
    }
}

fn put(flags: &mut Flags, flag: Flag, text: &str) {
    let value = Value::parse(flag.kind(), text, &Reading::default()).unwrap();
    assert!(flags.set(flag, value));
}

const fn at(x: i32, z: i32) -> At {
    At {
        world: KEY,
        block: BlockPos::new(x, 64, z),
    }
}

const ROAD: At = at(5, 0);
const PLOT: At = at(5, 5);
/// On the former road between the two.
const FORMER_ROAD: At = at(13, 5);
const FREE: At = at(5, 20);
const AWAY: At = At {
    world: WorldKey {
        index: 1,
        generation: 0,
    },
    block: BlockPos::new(5, 64, 5),
};

#[test]
fn a_step_stays_in_the_same_place_or_not() {
    // Two areas side by side, the farther one asked first.
    let mut halves = View::default();
    for (id, min, max) in [("east", [1, 1], [2, 2]), ("west", [-1, 1], [0, 2])] {
        let limits = Limits {
            min: PlotId::new(min[0], min[1]),
            max: PlotId::new(max[0], max[1]),
        };
        let grid = Grid::new(10, 4, Some(limits)).unwrap();
        halves
            .insert(Area::new(id, "town", Plots::new(grid)))
            .unwrap();
    }
    halves.load(KEY, "town");
    let towns = [Town::new().view, halves];
    for view in &towns {
        for (x, z) in (-32..32).flat_map(|x| (-20..32).map(move |z| (x, z))) {
            for (dx, dz) in [(1, 0), (0, 1), (1, 1), (0, 0), (14, 0), (3, -14)] {
                let (from, to) = (at(x, z), at(x + dx, z + dz));
                let is_same = view.here(KEY, from.block) == view.here(KEY, to.block);
                assert_eq!(from.is_alike(&to, view), is_same, "{from:?} to {to:?}");
            }
        }
    }
}

#[test]
fn whoever_is_denied_gets_in_by_no_way() {
    let mut town = Town::new();
    let ways = [How::Step, How::Teleport, How::Portal];
    let is_kept_out = |answer: Result<(), Why>| matches!(answer.unwrap_err(), Why::Denied(_));
    for how in ways {
        for from in [ROAD, FREE, AWAY] {
            assert!(is_kept_out(town.enter(from, PLOT, how, DENIED)));
            assert!(is_kept_out(town.enter(from, FORMER_ROAD, how, DENIED)));
            for player in [OWNER, TRUSTED, ADDED, GUEST] {
                assert_eq!(town.enter(from, PLOT, how, player), Ok(()));
            }
        }
        // Nobody knows where they come from.
        assert!(is_kept_out(enter(&town.view, None, PLOT, how, DENIED)));
        assert_eq!(town.enter(PLOT, ROAD, how, DENIED), Ok(()));
        assert_eq!(town.enter(ROAD, FREE, how, DENIED), Ok(()));
    }
    // Denied while inside, or back from a time away: they can move, but not stay.
    assert_eq!(town.enter(PLOT, FORMER_ROAD, How::Step, DENIED), Ok(()));
    assert!(is_kept_out(may_stay(&town.view, PLOT, DENIED)));
    assert_eq!(may_stay(&town.view, ROAD, DENIED), Ok(()));
    let plots = &mut town.area().plots;
    let plot = plots.at(PlotId::new(1, 1)).unwrap();
    let everybody = |plot: &mut Plot| plot.members.set_everybody(Some(Role::Denied));
    plots.change(plot, everybody).unwrap();
    assert!(is_kept_out(may_stay(&town.view, PLOT, GUEST)));
    assert_eq!(may_stay(&town.view, PLOT, TRUSTED), Ok(()));
}

#[test]
fn nobody_but_owners_leaves_a_plot_that_keeps_them() {
    let mut town = Town::new();
    town.set(flag::DENY_EXIT, "true");
    let kept = Err(Why::Flag(flag::DENY_EXIT));
    for player in [TRUSTED, ADDED, GUEST] {
        assert_eq!(town.enter(PLOT, ROAD, How::Step, player), kept);
        assert_eq!(town.enter(PLOT, AWAY, How::Portal, player), kept);
        assert_eq!(town.enter(PLOT, ROAD, How::Teleport, player), Ok(()));
        assert_eq!(town.enter(PLOT, FORMER_ROAD, How::Step, player), Ok(()));
    }
    assert_eq!(town.enter(PLOT, ROAD, How::Step, OWNER), Ok(()));
}

#[test]
fn teleports_and_portals_are_refused_to_groups() {
    let mut town = Town::new();
    let players = [OWNER, TRUSTED, ADDED, GUEST];
    for (group, refused) in [
        ("members", [false, true, true, false]),
        ("nonmembers", [false, false, false, true]),
        ("trusted", [false, true, false, false]),
        ("nontrusted", [false, false, true, true]),
        ("nonowners", [false, true, true, true]),
    ] {
        town.set(flag::DENY_TELEPORT, group);
        let is_refused = |player| town.enter(AWAY, PLOT, How::Teleport, player).is_err();
        assert_eq!(players.map(is_refused), refused, "{group}");
        assert_eq!(town.enter(ROAD, PLOT, How::Step, GUEST), Ok(()));
        assert_eq!(town.enter(PLOT, FORMER_ROAD, How::Teleport, GUEST), Ok(()));
    }
    town.set(flag::DENY_PORTAL_TRAVEL, "true");
    assert!(town.enter(PLOT, AWAY, How::Portal, OWNER).is_err());
    assert_eq!(town.enter(ROAD, AWAY, How::Portal, OWNER), Ok(()));
}

#[test]
fn the_border_follows_the_farthest_plot() {
    let mut town = Town::new();
    assert_eq!(town.enter(ROAD, at(9000, 0), How::Teleport, GUEST), Ok(()));
    town.rules(|rules| rules.border = Some(1));
    // Cells of 14 blocks: two are claimed to the east, and one more.
    assert_eq!(town.area().border(), Some(42));
    let step = |town: &Town, from: i32, to: i32| {
        let is_let = |at: fn(i32) -> At| town.enter(at(from), at(to), How::Step, GUEST).is_ok();
        [is_let(|x| at(x, 0)), is_let(|z| at(0, z))]
    };
    for (from, to, is_let) in [
        (41, 42, false),
        (-42, -43, false),
        (40, 41, true),
        (-41, -42, true),
        // Whoever is outside comes back.
        (50, 49, true),
        (50, 51, false),
    ] {
        assert_eq!(step(&town, from, to), [is_let; 2], "{from} to {to}");
    }
    assert!(town.enter(AWAY, at(42, 0), How::Teleport, GUEST).is_err());
    let far = Plot::new(PlotId::new(0, -3), OWNER, 0);
    let far = town.area().plots.insert(far).unwrap();
    assert_eq!(town.area().border(), Some(70));
    town.area().plots.remove(far).unwrap();
    assert_eq!(town.area().border(), Some(70), "until the next start");
}

#[test]
fn a_closed_area_lets_nobody_in() {
    let mut town = Town::new();
    town.area().is_open = false;
    assert_eq!(
        town.enter(AWAY, ROAD, How::Teleport, OWNER),
        Err(Why::Closed)
    );
    assert_eq!(town.enter(ROAD, FREE, How::Step, OWNER), Ok(()));
    assert_eq!(town.enter(ROAD, AWAY, How::Teleport, OWNER), Ok(()));
}

#[test]
fn a_plot_decides_what_holds_for_whom() {
    let mut town = Town::new();
    assert_eq!(town.stay(GUEST).wants.mode, Some(GameMode::Creative));
    town.set(flag::GAMEMODE, "survival");
    town.set(flag::GUEST_GAMEMODE, "adventure");
    let modes = [OWNER, ADDED, GUEST].map(|player| town.stay(player).wants.mode);
    let (survival, adventure) = (Some(GameMode::Survival), Some(GameMode::Adventure));
    assert_eq!(modes, [survival, survival, adventure]);
    for (flag, text) in [
        (flag::TIME, "42000"),
        (flag::WEATHER, "rain"),
        (flag::FLY, "false"),
        (flag::MUSIC, "minecraft:music_disc_cat"),
        (flag::FEED, "3 2"),
        (flag::HEAL, "5"),
    ] {
        town.set(flag, text);
    }
    let there = town.stay(OWNER);
    assert_eq!(there.wants.time, Some(Time::Fixed(18_000)));
    assert_eq!(there.wants.weather, Some(Weather::Rain));
    assert_eq!(there.wants.flight, Some(false));
    assert_eq!(there.music.as_deref(), Some("music_disc_cat"));
    let steps = [there.wants.feed, there.wants.heal].map(|steps| steps.unwrap());
    let steps = steps.map(|steps| (steps.every, steps.by.to_bits()));
    assert_eq!(steps, [(3, 2f64.to_bits()), (5, 1f64.to_bits())]);

    let staff = stay(&town.view, PLOT, GUEST, false, |_| true);
    assert_eq!((staff.wants.mode, staff.wants.flight), (None, None));
    assert_eq!((staff.wants.time, staff.wants.weather), (None, None));
    let road = stay(&town.view, ROAD, GUEST, true, |_| false);
    assert_eq!(road.wants.mode, Some(GameMode::Creative));
    assert_eq!((road.wants.time, road.music), (None, None));
    let outside = stay(&town.view, AWAY, GUEST, true, |_| false);
    assert_eq!(outside, Stay::default());

    town.rules(|rules| {
        rules.game_mode = None;
        rules.border = Some(0);
        let mut roads = Flags::default();
        put(&mut roads, flag::FLY, "enabled");
        rules.roads = Defaults::new(roads);
    });
    let road = stay(&town.view, ROAD, GUEST, true, |pass| pass == Pass::Border);
    assert_eq!(
        (road.wants.mode, road.wants.flight, road.border),
        (None, Some(true), None)
    );
    assert_eq!(town.stay(GUEST).border, Some(28));
}

#[test]
fn somebody_who_comes_reads_what_the_plot_says() {
    let mut town = Town::new();
    let titles = Titles::default();
    let read = |town: &Town, from, to, player, titles: &Titles| {
        let said = said(&town.view, Some(from), to, player, titles);
        let title = said.title.map(|title| match title {
            Title::Own([title, below]) => format!("{title}/{below}"),
            Title::Usual(plot) => plot.id().to_string(),
        });
        let line = |line: Option<(&Plot, &str)>| line.map(|(_, text)| text.to_owned());
        let told = [said.left.is_some(), said.entered.is_some()];
        (line(said.farewell), line(said.greeting), title, told)
    };
    let nothing = (None, None, None, [false; 2]);
    let usual = Some("1;1".to_owned());
    let entered = read(&town, ROAD, FORMER_ROAD, GUEST, &titles);
    assert_eq!(entered, (None, None, usual.clone(), [false; 2]));
    assert_eq!(read(&town, ROAD, FREE, GUEST, &titles), nothing);
    assert_eq!(read(&town, PLOT, ROAD, GUEST, &titles), nothing);

    town.set(flag::GREETING, "Hello");
    town.set(flag::FAREWELL, "Bye");
    town.set(flag::NOTIFY_ENTER, "true");
    town.set(flag::NOTIFY_LEAVE, "true");
    let (_, hello, _, told) = read(&town, ROAD, PLOT, GUEST, &titles);
    assert_eq!((hello.as_deref(), told), (Some("Hello"), [false, true]));
    let (bye, _, _, told) = read(&town, PLOT, ROAD, TRUSTED, &titles);
    assert_eq!((bye.as_deref(), told), (Some("Bye"), [true, false]));
    let (_, _, _, told) = read(&town, ROAD, PLOT, OWNER, &titles);
    assert_eq!(told, [false; 2], "owners hear nothing of themselves");

    let title = |town: &Town, titles: &Titles| read(town, ROAD, PLOT, GUEST, titles).2;
    let off = Titles {
        display_titles: false,
        ..Titles::default()
    };
    assert_eq!(title(&town, &off), None);
    town.set(flag::TITLES, "true");
    assert_eq!(title(&town, &off), usual);
    town.set(flag::SERVER_PLOT, "true");
    assert_eq!(title(&town, &titles), None);
    town.set(flag::PLOT_TITLE, r#""Spawn" "Be nice""#);
    assert_eq!(title(&town, &titles).as_deref(), Some("Spawn/Be nice"));
    town.set(flag::TITLES, "false");
    assert_eq!(title(&town, &titles), None);
}

#[test]
fn plot_chat_stays_in_the_plot() {
    let mut town = Town::new();
    let is_kept =
        |town: &Town, at, wants, is_free| room(&town.view, at, wants, || is_free).is_some();
    assert!(is_kept(&town, PLOT, true, false) && !is_kept(&town, PLOT, false, false));
    assert!(!is_kept(&town, ROAD, true, false) && !is_kept(&town, FREE, true, false));
    town.rules(|rules| rules.chat.is_forced = true);
    assert!(is_kept(&town, FORMER_ROAD, false, false) && !is_kept(&town, PLOT, false, true));
    town.set(flag::CHAT, "false");
    assert!(!is_kept(&town, PLOT, true, false));
    town.set(flag::CHAT, "true");
    town.rules(|rules| rules.chat.is_enabled = false);
    assert!(!is_kept(&town, PLOT, true, false));
}

#[test]
fn some_commands_do_not_work_for_guests() {
    let mut town = Town::new();
    town.set(flag::BLOCKED_CMDS, "home,/warp shop,msg");
    let is_blocked = |player, typed: &str, is_owner_online: bool| {
        let online = |_| is_owner_online;
        // All names of the command that is typed, as the server knows them.
        let names: &[&str] = match typed.split(' ').next() {
            Some("tell") => &["tell", "msg", "w"],
            _ => &[],
        };
        is_blocked(&town.view, PLOT, player, typed, names, &online)
    };
    for (typed, is_stopped) in [
        ("home", true),
        ("Essentials:Home kitchen", true),
        ("homes", false),
        ("warp shop", true),
        ("warp spawn", false),
        ("warp", false),
        ("tell Anna hi", true),
        ("", false),
    ] {
        assert_eq!(is_blocked(GUEST, typed, true), is_stopped, "{typed}");
    }
    assert!(!is_blocked(TRUSTED, "home", false) && !is_blocked(ADDED, "home", true));
    assert!(is_blocked(ADDED, "home", false));
}

#[test]
fn strangers_are_pushed_away_from_members() {
    let mut town = Town::new();
    assert_eq!(side(&town.view, PLOT, OWNER), None);
    town.set(flag::FORCEFIELD, "true");
    let is = |at, player| side(&town.view, at, player).map(|(_, side)| side);
    assert_eq!(is(PLOT, ADDED), Some(Side::Pushes));
    assert_eq!(is(FORMER_ROAD, GUEST), Some(Side::IsPushed));
    assert_eq!(is(ROAD, GUEST), None);
    assert_eq!(push([0.0; 3], [0.0, 1.0, -3.0], 5.0), Some([0.0, -1.0]));
    assert_eq!(push([0.0; 3], [4.0, 3.1, 0.0], 5.0), None);
    assert_eq!(push([1.0; 3], [1.0; 3], 5.0), Some([1.0, 0.0]));
}
