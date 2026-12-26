//! The order of the questions, and the tricks people try at the edge of a plot.

use std::sync::Arc;

use souledit_core::common::state::{
    DataVersion, StateId, StateInfo, StateTable, StateTableBuilder,
};
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::testing::Rng;
use soulkit_protect::catalog::{Harm, Kind};
use soulkit_protect::{
    Action, Being, Blast, BlockState, Case, Ground, Origin, Spot, Subject, What, ask,
};

use super::{Pass, Protection, Reach, Tool, Whose, Why};
use crate::flag::{self, Defaults, Flag, Flags, Reading, Value};
use crate::grid::{Grid, Limits, PlotId, Side};
use crate::plot::{Plot, Role};
use crate::rule::{self, Deed};
use crate::set::{Place, PlotNo, Plots};
use crate::view::{Area, Rules, View, WorkNo, WorldKey};

const KEY: WorldKey = WorldKey {
    index: 0,
    generation: 0,
};
const OWNER: u128 = 1;
const NEIGHBOUR: u128 = 2;
const TRUSTED: u128 = 3;
const ADDED: u128 = 4;
const DENIED: u128 = 5;
const GUEST: u128 = 6;

const STONE: What = What::Block(BlockState(0));
const LEVER: What = What::Block(BlockState(1));

const fn being(kind: Kind, harm: Harm) -> Being {
    Being {
        kind,
        harm,
        is_tame: false,
        number: 0,
        id: 0,
    }
}

fn blocks() -> StateTable {
    let mut table = StateTableBuilder::new(DataVersion(1));
    for (number, name) in (0..).zip(["minecraft:stone", "minecraft:lever", "minecraft:fire"]) {
        let id = StateId::new(number).unwrap();
        let info = StateInfo {
            text: name.to_owned(),
            ..StateInfo::default()
        };
        table.add_block(name, id, id, [info]).unwrap();
    }
    table.finish().unwrap()
}

fn set(flags: &mut Flags, flag: Flag, text: &str) {
    let table = blocks();
    let reading = Reading {
        states: Some(&table),
        ..Reading::default()
    };
    let value = Value::parse(flag.kind(), text, &reading).unwrap();
    assert!(flags.set(flag, value));
}

fn defaults(flag: Flag, text: &str) -> Defaults {
    let mut flags = Flags::default();
    set(&mut flags, flag, text);
    Defaults::new(flags)
}

/// Plots of ten blocks with roads between: 1;1 is the owner's, 2;1 the neighbour's.
struct Town {
    view: View,
    is_owner_online: bool,
}

impl Town {
    fn new(road: u32) -> Self {
        let limits = Limits {
            min: PlotId::new(-5, -5),
            max: PlotId::new(5, 5),
        };
        let mut plots = Plots::new(Grid::new(10, road, Some(limits)).unwrap());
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
            .insert(Plot::new(PlotId::new(2, 1), NEIGHBOUR, 0))
            .unwrap();
        let mut view = View::default();
        view.insert(Area::new("town", "town", plots)).unwrap();
        view.load(KEY, "town");
        Self {
            view,
            is_owner_online: true,
        }
    }

    fn area(&mut self) -> &mut Area {
        let (number, _) = self.view.find("town").unwrap();
        self.view.area_mut(number).unwrap()
    }

    fn rules(&mut self) -> &mut Rules {
        Arc::make_mut(&mut self.area().rules)
    }

    fn plot(&self) -> PlotNo {
        let (_, area) = self.view.find("town").unwrap();
        area.plots.at(PlotId::new(1, 1)).unwrap()
    }

    fn flag(&mut self, flag: Flag, text: &str) {
        let plot = self.plot();
        let edit = |plot: &mut Plot| set(&mut plot.flags, flag, text);
        self.area().plots.change(plot, edit).unwrap();
    }

    fn ask_case(&self, case: Case, places: &[BlockPos]) -> Result<(), Why> {
        let online = |player| player != OWNER || self.is_owner_online;
        let ground = Protection::new(&self.view, KEY, &online).unwrap();
        let mut asked = case;
        ask::all(&ground, &mut asked, places, || case.subject)
    }

    /// A player does something in the middle of plot 1;1.
    fn ask(&self, player: u128, action: Action, what: What) -> Result<(), Why> {
        self.ask_at(player, action, what, 5)
    }

    fn ask_at(&self, player: u128, action: Action, what: What, x: i32) -> Result<(), Why> {
        let mut case = Case::new(action, what);
        case.subject = Subject::Player(player);
        self.ask_case(case, &[at(x)])
    }

    /// A thing at one block does something to others.
    fn act(&self, action: Action, from: i32, to: &[i32]) -> Result<(), Why> {
        let mut case = Case::new(action, What::Nothing).from(at(from));
        case.subject = Subject::Place(at(from));
        let places: Vec<_> = to.iter().map(|&x| at(x)).collect();
        self.ask_case(case, &places)
    }
}

const fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 64, 5)
}

#[test]
fn tiers_build_as_the_table_says() {
    let mut town = Town::new(4);
    let plot = town.plot();
    let stranger = Err(Why::NotYours {
        plot,
        flag: Some(flag::BREAK),
    });
    let build = |town: &Town, player| town.ask(player, Action::Break, STONE);
    for (player, answer) in [
        (OWNER, Ok(())),
        (TRUSTED, Ok(())),
        (ADDED, Ok(())),
        (GUEST, stranger),
        (DENIED, Err(Why::Denied(plot))),
    ] {
        assert_eq!(build(&town, player), answer);
    }
    town.is_owner_online = false;
    assert_eq!(build(&town, TRUSTED), Ok(()));
    assert_eq!(build(&town, ADDED), Err(Why::OwnerAway(plot)));
    town.flag(flag::SERVER_PLOT, "true");
    assert_eq!(build(&town, ADDED), Ok(()));
    assert_eq!(build(&town, OWNER), stranger);
}

#[test]
fn flags_let_strangers_do_what_they_name() {
    let mut town = Town::new(4);
    town.flag(flag::USE, "lever");
    town.flag(flag::BREAK, "stone");
    assert_eq!(town.ask(GUEST, Action::Operate, LEVER), Ok(()));
    assert!(town.ask(GUEST, Action::Operate, STONE).is_err());
    // What one holds is a question of its own.
    assert!(town.ask(GUEST, Action::Place, LEVER).is_err());
    assert_eq!(town.ask(GUEST, Action::Break, STONE), Ok(()));
    assert!(town.ask(DENIED, Action::Break, STONE).is_err());
    assert!(town.ask(GUEST, Action::Rework, STONE).is_err());

    // Wind charges need two flags.
    town.flag(flag::WIND_CHARGE, "true");
    assert!(town.ask(GUEST, Action::BurstWind, What::Nothing).is_err());
    town.flag(flag::PROJECTILES, "true");
    assert_eq!(town.ask(GUEST, Action::BurstWind, What::Nothing), Ok(()));

    // These flags take away what is permitted otherwise.
    assert_eq!(town.ask(GUEST, Action::PickUp, What::Nothing), Ok(()));
    town.flag(flag::DROP_PROTECTION, "true");
    assert!(town.ask(GUEST, Action::PickUp, What::Nothing).is_err());
    assert_eq!(town.ask(TRUSTED, Action::PickUp, What::Nothing), Ok(()));
}

/// The same click needs another flag for each kind of being, and so does the same action.
#[test]
fn beings_and_things_have_flags_of_their_own() {
    let animal = being(Kind::Other, Harm::Animal);
    let tame = animal.tamed(true);
    let monster = being(Kind::Other, Harm::Monster);
    let horse = being(Kind::Steed, Harm::Animal);
    let cube = being(Kind::SulfurCube, Harm::Monster);
    let boat = being(Kind::ChestBoat, Harm::Vehicle);
    let cushion = being(Kind::Cushion, Harm::Cushion);
    let frame = being(Kind::Hanging, Harm::Frame);
    let table = [
        (Action::UseBeing, animal, flag::ANIMAL_INTERACT),
        (Action::UseBeing, tame, flag::ANIMAL_INTERACT),
        (Action::UseBeing, tame, flag::TAMED_INTERACT),
        (Action::UseBeing, monster, flag::HOSTILE_INTERACT),
        (Action::Mount, horse, flag::ANIMAL_INTERACT),
        (
            Action::OpenContainer,
            horse.tamed(true),
            flag::TAMED_INTERACT,
        ),
        (Action::LightTnt, cube, flag::HOSTILE_INTERACT),
        (Action::Mount, boat, flag::VEHICLE_USE),
        (Action::OpenContainer, boat, flag::VEHICLE_USE),
        (Action::PlaceThing, cushion, flag::MISC_PLACE),
        (Action::PlaceThing, frame, flag::HANGING_PLACE),
        (Action::BreakHanging, cushion, flag::MISC_BREAK),
        (Action::BreakHanging, frame, flag::HANGING_BREAK),
    ];
    for (action, being, wanted) in table {
        for (_, _, flag) in table {
            let mut town = Town::new(4);
            town.flag(flag, "true");
            let is_ok = town.ask(GUEST, action, What::Being(being)).is_ok();
            // Animals' flag covers tame ones, too.
            let is_wider = being.is_tame && flag == flag::ANIMAL_INTERACT;
            let is_wanted = is_wider || table.contains(&(action, being, flag));
            assert_eq!(is_ok, is_wanted, "{action:?} {wanted:?} {flag:?}");
        }
    }
    let mut town = Town::new(4);
    town.flag(flag::USE, "lever");
    assert_eq!(town.ask(GUEST, Action::OpenContainer, LEVER), Ok(()));
    assert!(town.ask(GUEST, Action::PlaceThing, LEVER).is_err());
    town.flag(flag::MISC_PLACE, "true");
    assert_eq!(town.ask(GUEST, Action::PlaceThing, LEVER), Ok(()));
    let unowned = |town: &Town| {
        town.ask_at(GUEST, Action::PlaceThing, What::Being(cushion), 33)
            .is_ok()
    };
    assert!(!unowned(&town));
    town.rules().has_things_unowned = true;
    assert!(unowned(&town));
}

#[test]
fn whoever_lights_something_needs_fire_in_the_list() {
    let mut town = Town::new(4);
    let light = |town: &Town| town.ask(GUEST, Action::Light, STONE).is_ok();
    town.flag(flag::PLACE, "stone");
    assert!(!light(&town));
    town.flag(flag::PLACE, "stone,fire");
    assert!(light(&town));
    town.flag(flag::BLOCK_IGNITION, "false");
    assert!(!light(&town));
}

#[test]
fn mobs_trample_only_where_they_may_change_blocks() {
    let mut town = Town::new(4);
    let refused = Err(Why::Flag(flag::ENTITY_CHANGE_BLOCK));
    assert_eq!(town.act(Action::Trample, 5, &[5]), refused);
    assert_eq!(town.ask(ADDED, Action::Trample, STONE), Ok(()));
    town.flag(flag::ENTITY_CHANGE_BLOCK, "true");
    assert_eq!(town.act(Action::Trample, 5, &[5]), Ok(()));
    assert!(town.ask(GUEST, Action::Trample, STONE).is_err());
}

/// Hoppers in the middle of a plot are not even asked, whoever moves the item.
#[test]
fn inside_one_plot_items_move_unasked() {
    let mut town = Town::new(4);
    let is_asked = |town: &Town, x| {
        let ground = Protection::new(&town.view, KEY, &|_| true).unwrap();
        let around = BlockBox::new(at(x), at(x)).grown(1);
        ground.spot(Action::MoveItem, around).is_some()
    };
    // Block 11 is the last one of the plot; the road follows, then plot 2;1 from 16 on.
    assert!(!is_asked(&town, 10) && !is_asked(&town, 17));
    assert!(is_asked(&town, 11) && is_asked(&town, 13) && is_asked(&town, 32));
    town.area()
        .locks
        .lock([PlotId::new(1, 1)], WorkNo(9))
        .unwrap();
    assert!(is_asked(&town, 10));
}

#[test]
fn an_area_speaks_for_plots_that_say_nothing() {
    let mut town = Town::new(4);
    town.rules().flags = defaults(flag::PVP, "true");
    assert_eq!(town.ask(GUEST, Action::HurtPlayer, What::Nothing), Ok(()));
    town.flag(flag::PVP, "false");
    let refused = Err(Why::Flag(flag::PVP));
    assert_eq!(town.ask(OWNER, Action::HurtPlayer, What::Nothing), refused);
    assert_eq!(
        town.ask_at(OWNER, Action::HurtPlayer, What::Nothing, 18),
        Ok(())
    );
    // Not for roads and unowned plots.
    assert_eq!(
        town.ask_at(OWNER, Action::HurtPlayer, What::Nothing, 13),
        Err(Why::Road)
    );
    assert_eq!(
        town.ask_at(OWNER, Action::HurtPlayer, What::Nothing, 33),
        Err(Why::Unowned)
    );
}

#[test]
fn on_the_road_only_its_own_flags_count() {
    let mut town = Town::new(4);
    let ask = |town: &Town, action, what| town.ask_at(OWNER, action, what, 13);
    assert_eq!(ask(&town, Action::Break, STONE), Err(Why::Road));
    assert_eq!(ask(&town, Action::GrowCrop, What::Nothing), Err(Why::Road));
    assert_eq!(ask(&town, Action::PickUp, What::Nothing), Ok(()));
    town.rules().roads = defaults(flag::USE, "lever");
    assert_eq!(ask(&town, Action::Operate, LEVER), Ok(()));
    assert_eq!(ask(&town, Action::Operate, STONE), Err(Why::Road));
    town.rules().roads = defaults(flag::LIQUID_FLOW, "enabled");
    assert_eq!(town.act(Action::FlowWater, 13, &[14]), Ok(()));
    assert_eq!(town.act(Action::FlowWater, 13, &[11]), Err(Why::Crosses));
    assert_eq!(town.act(Action::FlowWater, 11, &[12]), Err(Why::Crosses));
}

#[test]
fn some_things_nobody_may() {
    let mut town = Town::new(4);
    let plot = town.plot();
    let build = |town: &Town, y, action| {
        let mut case = Case::new(action, STONE);
        case.subject = Subject::Player(OWNER);
        town.ask_case(case, &[BlockPos::new(5, y, 5)])
    };
    assert_eq!(build(&town, -63, Action::Break), Ok(()));
    assert_eq!(build(&town, -64, Action::Break), Err(Why::Bedrock));
    assert_eq!(build(&town, -64, Action::Place), Err(Why::Height));
    assert_eq!(build(&town, 321, Action::Place), Err(Why::Height));
    assert_eq!(build(&town, 321, Action::Operate), Ok(()));
    assert_eq!(build(&town, -66, Action::FertilizeGround), Ok(()));

    town.flag(flag::DONE, "5");
    assert_eq!(build(&town, 64, Action::Place), Ok(()));
    town.rules().done_restricts_building = true;
    assert_eq!(build(&town, 64, Action::Place), Err(Why::Done(plot)));
    assert_eq!(build(&town, 64, Action::Operate), Ok(()));

    town.flag(flag::BLOCK_IGNITION, "false");
    let refused = Err(Why::Flag(flag::BLOCK_IGNITION));
    assert_eq!(build(&town, 64, Action::Light), refused);

    town.area()
        .locks
        .lock([PlotId::new(1, 1)], WorkNo(9))
        .unwrap();
    let locked = Err(Why::Working(WorkNo(9)));
    for action in [Action::Break, Action::PickUp, Action::HurtPlayer] {
        assert_eq!(town.ask(OWNER, action, What::Nothing), locked);
    }
    assert_eq!(town.act(Action::MoveItem, 5, &[6]), locked);
    assert_eq!(town.act(Action::MoveItem, 18, &[19]), Ok(()));
    // Once the ground is done, an empty minecart goes on falling, but neither out nor in.
    assert_eq!(town.act(Action::RollVehicle, 5, &[6]), locked);
    town.area().locks.land(WorkNo(9));
    assert_eq!(town.act(Action::RollVehicle, 5, &[6]), Ok(()));
    assert_eq!(town.act(Action::RollVehicle, 12, &[11]), locked);
    assert!(town.act(Action::RollVehicle, 11, &[12]).is_err());

    town.area().is_open = false;
    assert_eq!(
        town.ask_at(NEIGHBOUR, Action::Break, STONE, 18),
        Err(Why::Closed)
    );
}

/// With and without a road between the plots.
#[test]
fn nothing_reaches_over_the_edge_of_a_plot() {
    for (road, inside, outside) in [(4, 11, 12), (1, 10, 11), (0, 9, 10)] {
        let mut town = Town::new(road);
        for flag in [
            flag::EXPLOSION,
            flag::MOB_PLACE,
            flag::PVE,
            flag::BLOCK_BURN,
        ] {
            town.flag(flag, "true");
        }
        for action in [
            Action::PushBlock,
            Action::FlowWater,
            Action::FlowLava,
            Action::Place,
            Action::MoveItem,
            Action::CarryItem,
            Action::Land,
            Action::JumpEgg,
            Action::GrowTree,
            Action::RollVehicle,
            Action::SoakUp,
            Action::HardenLava,
            Action::GrowRock,
            Action::SpreadGrass,
            Action::SpreadMushroom,
            Action::SpreadSculk,
            Action::Burn,
        ] {
            assert_eq!(
                town.act(action, inside - 1, &[inside]),
                Ok(()),
                "{action:?}"
            );
            for (from, to) in [(inside, outside), (outside, inside)] {
                let answer = town.act(action, from, &[inside, to]);
                assert!(answer.is_err(), "{action:?} with a road of {road}");
            }
        }
        // The blocks next door stay.
        let ground = Protection::new(&town.view, KEY, &|_| true).unwrap();
        let mut case = Case::new(Action::Explode(Blast::Tnt), What::Nothing).from(at(inside));
        let mut stay = Vec::new();
        let places = [at(inside - 1), at(inside), at(outside), at(outside + 8)];
        let answer = ask::each(
            &ground,
            &mut case,
            &places,
            || Subject::Player(OWNER),
            |index| stay.push(index),
        );
        assert_eq!((answer, stay), (Ok(()), vec![2, 3]));
    }
}

/// Also not into a plot where the same player may build, however narrow the road is.
#[test]
fn trees_and_bone_meal_stay_in_the_plot_they_begin_in() {
    for (road, inside, outside) in [(4, 11, 12), (1, 10, 11), (0, 9, 10)] {
        let mut town = Town::new(road);
        let plots = &mut town.area().plots;
        let next = plots.at(PlotId::new(2, 1)).unwrap();
        let trust = |plot: &mut Plot| {
            assert_eq!(plot.members.put(OWNER, Role::Trusted), Ok(true));
        };
        plots.change(next, trust).unwrap();
        let ground = Protection::new(&town.view, KEY, &|_| true).unwrap();
        let next_door = outside + road.cast_signed();
        let places = [at(inside - 1), at(inside), at(outside), at(next_door)];
        let grows = |action, from, subject| {
            let mut case = Case::new(action, STONE).from(at(from));
            let mut stay = Vec::new();
            let answer = ask::each(&ground, &mut case, &places, || subject, |i| stay.push(i));
            assert_eq!(answer, Ok(()));
            stay
        };
        for action in [Action::GrowTree, Action::FertilizeGround] {
            for subject in [Subject::Player(OWNER), Subject::Place(at(inside))] {
                assert_eq!(grows(action, inside, subject), [2, 3], "{action:?}, {road}");
            }
            let from_next_door = grows(action, next_door, Subject::Player(OWNER));
            assert_eq!(
                from_next_door,
                [0, 1]
                    .into_iter()
                    .chain((road > 0).then_some(2))
                    .collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn a_merged_plot_is_one_with_its_former_road() {
    let mut town = Town::new(4);
    assert_eq!(town.act(Action::PushBlock, 11, &[12]), Err(Why::Road));
    town.area()
        .plots
        .join(PlotId::new(1, 1), Side::East)
        .unwrap();
    assert_eq!(town.act(Action::PushBlock, 11, &[12, 13]), Ok(()));
    assert_eq!(town.act(Action::MoveItem, 13, &[17]), Ok(()));
    for player in [OWNER, NEIGHBOUR, TRUSTED] {
        for x in [5, 13, 18] {
            assert_eq!(town.ask_at(player, Action::Break, STONE, x), Ok(()));
        }
    }
    // One owner of any part is enough.
    town.is_owner_online = false;
    assert_eq!(town.ask(ADDED, Action::Break, STONE), Ok(()));
    let mut case = Case::new(Action::Break, STONE);
    case.subject = Subject::Player(OWNER);
    let south_of_the_joined_road = BlockPos::new(13, 64, 13);
    assert_eq!(
        town.ask_case(case, &[south_of_the_joined_road]),
        Err(Why::Road)
    );
}

#[test]
fn the_wilderness_is_free_but_nothing_comes_in_or_out() {
    let town = Town::new(0);
    // The area ends at block 50.
    assert_eq!(town.ask_at(GUEST, Action::Break, STONE, 50), Ok(()));
    assert_eq!(town.act(Action::FlowWater, 50, &[51]), Ok(()));
    assert_eq!(town.act(Action::FlowWater, 50, &[49]), Err(Why::Unowned));
    assert_eq!(town.act(Action::PushBlock, 49, &[50]), Err(Why::Crosses));
}

#[test]
fn beings_appear_as_the_area_says() {
    let mut town = Town::new(4);
    let ask = |town: &Town, origin| town.ask(OWNER, Action::Appear(origin), What::Nothing);
    assert_eq!(ask(&town, Origin::Plugin), Ok(()));
    assert_eq!(ask(&town, Origin::Tame), Ok(()));
    assert_eq!(ask(&town, Origin::Egg), Err(Why::Area));
    town.rules().origins = crate::view::Origins::of(&[Origin::Egg]);
    assert_eq!(ask(&town, Origin::Dispenser), Ok(()));
    assert_eq!(ask(&town, Origin::Nature), Err(Why::Area));
}

#[test]
fn strict_switches_ask_only_where_they_are_on() {
    let mut town = Town::new(0);
    let ask = |town: &Town, action| town.ask(GUEST, action, STONE).is_ok();
    assert!(ask(&town, Action::PushVehicle) && ask(&town, Action::JoinChest));
    town.rules().strict.pushing_vehicles = true;
    assert!(!ask(&town, Action::PushVehicle) && ask(&town, Action::JoinChest));
    town.rules().strict.double_chests = true;
    assert!(!ask(&town, Action::SplitChest));
    let asks = |town: &Town| town.view.asks(Action::PushWithMace);
    assert!(!asks(&town));
    town.rules().strict.mace_pushes = true;
    assert!(asks(&town));
}

#[test]
fn a_refusal_names_the_permission_that_gets_past_it() {
    let town = Town::new(4);
    let node = |action, x| {
        let why = town.ask_at(GUEST, action, STONE, x).unwrap_err();
        why.pass(rule::of(action).deed).map(Pass::node)
    };
    assert_eq!(
        node(Action::Break, 5),
        Some("soulplots.admin.destroy.other")
    );
    assert_eq!(node(Action::Place, 13), Some("soulplots.admin.build.road"));
    let unowned = Some("soulplots.admin.interact.unowned");
    assert_eq!(node(Action::Operate, 33), unowned);
    assert_eq!(node(Action::HurtPlayer, 5), Some("soulplots.admin.pvp"));
    assert_eq!(Why::Closed.pass(Some(Deed::Build)), None);
    assert_eq!(Why::Working(WorkNo(1)).pass(Some(Deed::Build)), None);
    let pass = Pass::Deed(Deed::VehicleBreak, Whose::Road);
    assert_eq!(pass.node(), "soulplots.admin.vehicle.break.road");
}

/// The plots on both sides of the border have the same id and the same number.
#[test]
fn areas_side_by_side_are_kept_apart() {
    let mut view = View::default();
    for (name, size, columns, owner) in [("west", 14, 0..=3, OWNER), ("east", 20, 3..=9, NEIGHBOUR)]
    {
        let limits = Limits {
            min: PlotId::new(*columns.start(), 0),
            max: PlotId::new(*columns.end(), 9),
        };
        let mut plots = Plots::new(Grid::new(size, 0, Some(limits)).unwrap());
        plots
            .insert(Plot::new(PlotId::new(3, 1), owner, 0))
            .unwrap();
        view.insert(Area::new(name, "world", plots)).unwrap();
    }
    view.load(KEY, "world");
    let town = Town {
        view,
        is_owner_online: true,
    };
    let row = [at(41), at(42)];
    let mut case = Case::new(Action::Break, STONE);
    case.subject = Subject::Player(OWNER);
    assert_eq!(town.ask_case(case, &row[..1]), Ok(()));
    assert!(matches!(
        town.ask_case(case, &row),
        Err(Why::NotYours { .. })
    ));
    assert_eq!(town.act(Action::FlowWater, 41, &[42]), Err(Why::Crosses));
}

/// The owner is pushed by nothing the flags do not permit, and neither is anybody else.
#[test]
fn flags_say_whom_explosions_push() {
    let pushed = |flags: &[flag::Flag]| {
        let mut town = Town::new(3);
        for &flag in flags {
            town.flag(flag, "true");
        }
        let blasts = [Blast::Tnt, Blast::Breeze, Blast::WindCharge, Blast::Gust];
        let push = |action| town.ask(OWNER, action, What::Nothing).is_ok();
        let players = blasts.map(|blast| push(Action::PushByBlast(blast)));
        (
            players,
            blasts.map(|blast| push(Action::HurtByBlast(blast))),
        )
    };
    let (no, all) = ([false; 4], [true; 4]);
    let wind = [false, false, true, true];
    assert_eq!(pushed(&[]), (no, wind));
    assert_eq!(pushed(&[flag::PVE, flag::PVP]), (no, all));
    let gust = [false, false, false, true];
    assert_eq!(pushed(&[flag::EXPLOSION]), (gust, wind));
    assert_eq!(pushed(&[flag::EXPLOSION, flag::PVP]), (wind, wind));
    let by_nobody = [true, true, false, true];
    assert_eq!(pushed(&[flag::EXPLOSION, flag::PVE]), (by_nobody, all));
}

/// It breaks nothing without `explosion`, but it happens where it may hurt somebody.
#[test]
fn an_explosion_that_breaks_nothing_can_hurt() {
    let mut town = Town::new(3);
    let explode = |town: &Town, blast| {
        let ground = Protection::new(&town.view, KEY, &|_| true).unwrap();
        let mut case = Case::new(Action::Explode(blast), What::Nothing).from(at(5));
        let mut stay = Vec::new();
        let who = || Subject::Unknown;
        let answer = ask::each(&ground, &mut case, &[at(5), at(6)], who, |i| stay.push(i));
        (answer.is_ok(), stay.len())
    };
    assert!(!explode(&town, Blast::Tnt).0);
    assert_eq!(explode(&town, Blast::WindCharge), (true, 2));
    town.flag(flag::PVE, "true");
    assert_eq!(explode(&town, Blast::Tnt), (true, 2));
    town.flag(flag::EXPLOSION, "true");
    assert_eq!(explode(&town, Blast::Tnt), (true, 0));
}

/// Many places at once have the answers they have one by one.
#[test]
fn a_row_of_blocks_is_judged_like_each_block() {
    let mut town = Town::new(3);
    town.flag(flag::EXPLOSION, "true");
    town.area()
        .plots
        .join(PlotId::new(1, 1), Side::East)
        .unwrap();
    let ground = Protection::new(&town.view, KEY, &|_| true).unwrap();
    let mut random = Rng::new(3);
    let place = |random: &mut Rng| {
        let [x, z] = [0; 2].map(|_: i32| random.below(150).cast_signed() - 75);
        BlockPos::new(x, random.below(3).cast_signed() - 65, z)
    };
    let actions = [
        Action::Break,
        Action::Explode(Blast::Tnt),
        Action::MoveItem,
        Action::PickUp,
        Action::FlowWater,
    ];
    for round in 0..5000 {
        let mut case = Case::new(*random.pick(&actions).unwrap(), STONE);
        let start = place(&mut random);
        if random.below(2) == 0 {
            case = case.from(start);
        }
        case.subject = match random.below(3) {
            0 => Subject::Player(random.below(7).into()),
            1 => Subject::Place(start),
            _ => Subject::Unknown,
        };
        let row: Vec<_> = (0..8)
            .map(|step| start.offset([step * 2, 0, step]))
            .collect();
        let near = ground.spot(case.action, BlockBox::new(start, row[7]));
        let Some(near) = near else { continue };
        let single: Vec<_> = row.iter().map(|&at| near.may(&case, &[at])).collect();
        let first = single.iter().find(|answer| answer.is_err());
        assert_eq!(
            near.may(&case, &row),
            first.copied().unwrap_or(Ok(())),
            "{round}"
        );
        let mut stay = Vec::new();
        if near.sift(&case, &row, |index| stay.push(index)).is_ok() {
            let refused = (0..8).filter(|&index| single[index].is_err());
            assert_eq!(stay, refused.collect::<Vec<_>>(), "{round}");
        }
    }
}

/// Tools get for a whole box what hands get block by block, less what only tools are refused.
#[test]
fn a_box_is_judged_like_its_blocks() {
    let mut town = Town::new(3);
    let one = PlotId::new(1, 1);
    for (id, owner) in [
        (PlotId::new(0, 0), OWNER),
        (PlotId::new(1, 0), OWNER),
        (PlotId::new(0, 1), NEIGHBOUR),
    ] {
        let mut plot = Plot::new(id, owner, 0);
        plot.members.put(ADDED, Role::Added).unwrap();
        town.area().plots.insert(plot).unwrap();
    }
    let quiet = town.area().plots.at(PlotId::new(0, 1)).unwrap();
    let edit = |plot: &mut Plot| set(&mut plot.flags, flag::NO_WORLDEDIT, "true");
    town.area().plots.change(quiet, edit).unwrap();
    town.area().plots.join(one, Side::East).unwrap();
    town.area().plots.join(one, Side::North).unwrap();
    let busy = PlotId::new(0, 0);
    town.area().locks.lock([busy], WorkNo(1)).unwrap();
    town.rules().heights = [-62, -60];
    town.rules().bedrock = Some(-64);

    let ground = Protection::new(&town.view, KEY, &|_| true).unwrap();
    let (_, area) = town.view.find("town").unwrap();
    let mut random = Rng::new(17);
    let mut answers = [0; 3];
    for round in 0..3000 {
        let (wide, high) = ([1, 8, 40][random.below(3) as usize], 1 + random.below(8));
        let [x, z] = [0; 2].map(|_: i32| random.below(150).cast_signed() - 75);
        let min = BlockPos::new(x, random.below(8).cast_signed() - 67, z);
        let far = [wide, high, wide].map(|most| random.below(most).cast_signed());
        let within = BlockBox::new(min, min.offset(far));
        let tool = Tool {
            // Nobody known now and then.
            player: Some(random.below(8).into()).filter(|&player| player < 7),
            action: [Action::Break, Action::Place][random.below(2) as usize],
            is_unbound: random.below(4) == 0,
        };
        let all_pass = random.below(4) == 0;
        let gets_past = |why: Why| all_pass && why.pass(rule::of(tool.action).deed).is_some();
        let by_hand = |at: BlockPos| {
            let mut case = Case::new(tool.action, What::Nothing);
            let ask = || tool.player.map_or(Subject::Unknown, Subject::Player);
            let answer = ask::all(&ground, &mut case, &[at], ask);
            answer.map_or_else(gets_past, |()| true)
        };
        let with_tool = |at: BlockPos| {
            let Place::Plot(number) = area.plots.place(at.x, at.z) else {
                return by_hand(at);
            };
            let is_added = tool.player == Some(ADDED) && !all_pass;
            by_hand(at) && (tool.is_unbound || (number != quiet && !is_added))
        };
        let mut closed = Vec::new();
        let answer = ground.reach(
            tool,
            &within,
            &gets_past,
            Some(&mut |part| closed.push(part)),
        );
        let (mut open, mut blocks) = (0_u64, 0_u64);
        for at in blocks_of(&within) {
            let times = closed.iter().filter(|part| part.contains(at)).count();
            assert_eq!(
                times,
                usize::from(!with_tool(at)),
                "{round}: {at:?} {tool:?}"
            );
            open += u64::from(times == 0);
            blocks += 1;
        }
        let expected = match open {
            0 => Reach::Nothing,
            open if open == blocks => Reach::All,
            _ => Reach::Some,
        };
        assert_eq!(answer, expected, "{round}: {within:?} {tool:?}");
        assert_eq!(ground.reach(tool, &within, &gets_past, None), expected);
        answers[expected as usize] += 1;
    }
    assert!(answers.iter().all(|&count| count > 100), "{answers:?}");
}

/// Nobody waits for the answer to a box as large as the world.
#[test]
fn a_huge_box_is_cut_by_whoever_asks() {
    let town = Town::new(3);
    let ground = Protection::new(&town.view, KEY, &|_| true).unwrap();
    let tool = Tool {
        player: Some(OWNER),
        action: Action::Place,
        is_unbound: false,
    };
    let world = |edge: i32| {
        BlockBox::new(
            BlockPos::new(-edge, -64, -edge),
            BlockPos::new(edge, 319, edge),
        )
    };
    // The area ends after eleven plots, and outside everything is open.
    assert_eq!(
        ground.reach(tool, &world(30_000_000), &|_| false, None),
        Reach::Some
    );
    let outside = BlockBox::new(BlockPos::new(1000, 0, 0), BlockPos::new(30_000_000, 319, 9));
    assert_eq!(ground.reach(tool, &outside, &|_| false, None), Reach::All);
    let mut endless = View::default();
    let plots = Plots::new(Grid::new(10, 3, None).unwrap());
    endless.insert(Area::new("w", "w", plots)).unwrap();
    endless.load(KEY, "w");
    let ground = Protection::new(&endless, KEY, &|_| true).unwrap();
    assert_eq!(
        ground.reach(tool, &world(400), &|_| false, None),
        Reach::Nothing
    );
    assert_eq!(
        ground.reach(tool, &world(30_000_000), &|_| false, None),
        Reach::Some
    );
}

fn blocks_of(within: &BlockBox) -> impl Iterator<Item = BlockPos> {
    let (min, max) = (within.min(), within.max());
    (min.x..=max.x).flat_map(move |x| {
        (min.y..=max.y).flat_map(move |y| (min.z..=max.z).map(move |z| BlockPos::new(x, y, z)))
    })
}
