//! What plots answer to the situations of the shared protection.

use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::testing::{ANNA, BEN, BLOCKS, FIGHTING, MACHINES, NATURE, USING, answers};
use soulkit_protect::{Action, Case, Ground, Spot, Subject};

use super::{Near, Protection, Why};
use crate::flag::{self, Flag, Value};
use crate::grid::{Grid, Limits, PlotId};
use crate::plot::Plot;
use crate::set::Plots;
use crate::view::{Area, View, WorldKey};

const KEY: WorldKey = WorldKey {
    index: 0,
    generation: 0,
};

/// The tables have plots from block 0 on, ours begin behind half a road: everything is asked two
/// blocks further.
struct Moved<'a>(Protection<'a>);

const fn moved(at: BlockPos) -> BlockPos {
    BlockPos::new(at.x + 2, at.y, at.z + 2)
}

fn moved_case(case: &Case) -> Case {
    let subject = match case.subject {
        Subject::Place(at) => Subject::Place(moved(at)),
        other => other,
    };
    Case {
        subject,
        from: case.from.map(moved),
        ..*case
    }
}

impl Ground for Moved<'_> {
    type Why = Why;
    type Spot<'a>
        = Moved<'a>
    where
        Self: 'a;

    fn spot(&self, action: Action, within: BlockBox) -> Option<Moved<'_>> {
        let within = BlockBox::new(moved(within.min()), moved(within.max()));
        self.0.spot(action, within).map(|_| Moved(self.0))
    }
}

impl Moved<'_> {
    fn ask<R>(
        &self,
        case: &Case,
        places: &[BlockPos],
        then: impl FnOnce(&Near<'_>, &Case, &[BlockPos]) -> R,
    ) -> R {
        let places: Vec<_> = places.iter().copied().map(moved).collect();
        let far = BlockBox::new(places[0], case.from.map_or(places[0], moved));
        let within = places
            .iter()
            .fold(far, |all, &at| all.union(&BlockBox::new(at, at)));
        let near = self.0.spot(case.action, within).unwrap();
        then(&near, &moved_case(case), &places)
    }
}

impl Spot for Moved<'_> {
    type Why = Why;

    fn may(&self, case: &Case, places: &[BlockPos]) -> Result<(), Why> {
        self.ask(case, places, |near, case, places| near.may(case, places))
    }

    fn sift(&self, case: &Case, places: &[BlockPos], stay: impl FnMut(usize)) -> Result<(), Why> {
        self.ask(case, places, |near, case, places| {
            near.sift(case, places, stay)
        })
    }
}

/// Anna's plot, a road of four blocks, Ben's plot.
fn town(flags: &[(Flag, Value)]) -> View {
    let limits = Limits {
        min: PlotId::new(-9, -9),
        max: PlotId::new(9, 9),
    };
    let mut plots = Plots::new(Grid::new(16, 4, Some(limits)).unwrap());
    for (x, owner) in [(1, ANNA), (2, BEN)] {
        let mut plot = Plot::new(PlotId::new(x, 1), owner, 0);
        for (flag, value) in flags {
            assert!(plot.flags.set(*flag, value.clone()));
        }
        plots.insert(plot).unwrap();
    }
    let mut view = View::default();
    view.insert(Area::new("plots", "plots", plots)).unwrap();
    view.load(KEY, "plots");
    view
}

/// The situations that are refused, without what `Why` says besides.
fn refused(
    view: &View,
    table: &[soulkit_protect::testing::Situation],
) -> Vec<(&'static str, String)> {
    let ground = Moved(Protection::new(view, KEY, &|_| true).unwrap());
    let answers = answers(&ground, table).into_iter();
    let short = |answer: String| {
        let end = answer.find(" {").unwrap_or(answer.len());
        answer[..end].to_owned()
    };
    answers
        .filter(|(_, answer)| answer != "yes")
        .map(|(name, answer)| (name, short(answer)))
        .collect()
}

fn check(found: &[(&str, String)], wanted: &[(&str, &str)]) {
    let found: Vec<_> = found
        .iter()
        .map(|(name, answer)| (*name, &**answer))
        .collect();
    assert_eq!(found, wanted);
}

#[test]
fn blocks() {
    check(
        &refused(&town(&[]), BLOCKS),
        &[
            ("a player breaks a block next door", "no: NotYours"),
            ("a player breaks a block in between", "no: Road"),
            ("a player places a bed over the edge", "no: Road"),
            ("a block breaks one next door", "no: Crosses"),
            ("nobody known breaks a block", "no: NotYours"),
            ("a piston pushes over the edge", "no: Road"),
            ("an explosion near the edge", "no: Flag(explosion)"),
            ("an explosion in between", "no: Road"),
        ],
    );
    let on = [(flag::EXPLOSION, Value::Switch(true))];
    let answers = refused(&town(&on), BLOCKS);
    let explosions: Vec<_> = answers
        .into_iter()
        .filter(|(name, _)| name.starts_with("an explosion"))
        .collect();
    check(
        &explosions,
        &[
            // Also not in the neighbour's plot, although explosions are on there.
            ("an explosion near the edge", "all but 2, 3"),
            ("an explosion in between", "no: Road"),
        ],
    );
}

#[test]
fn using() {
    let answers = refused(&town(&[]), USING);
    // Everything next door, except the tripwire, a copy of the chest, and what lies on the road.
    let open = [
        "a player opens a chest at home",
        "a player opens a chest far away",
        "a player walks through a tripwire next door",
        "a player copies a chest with its contents next door",
    ];
    for (situation, (name, answer)) in USING
        .iter()
        .filter(|situation| !open.contains(&situation.name))
        .zip(&answers)
    {
        assert_eq!(situation.name, *name);
        let is_over = name.ends_with("over the edge");
        assert_eq!(answer, if is_over { "no: Road" } else { "no: NotYours" });
    }
    assert_eq!(answers.len() + open.len(), USING.len());
}

#[test]
fn machines() {
    check(
        &refused(&town(&[]), MACHINES),
        &[
            ("a hopper takes from a chest next door", "no: Crosses"),
            (
                "a hopper in between takes from a chest at home",
                "no: Crosses",
            ),
            (
                "a hopper minecart takes from a chest at home",
                "no: NotYours",
            ),
            ("a dispenser places water over the edge", "no: Road"),
            ("a dispenser lights TNT next door", "no: Crosses"),
            ("sand from in between lands at home", "no: Crosses"),
            ("sand from home lands in between", "no: Road"),
            ("sand from nowhere lands at home", "no: NotYours"),
            ("water flows from in between into a home", "no: Crosses"),
            ("lava flows from home to next door", "no: Crosses"),
            ("a tree grows over the edge", "all but 2"),
            (
                "a tree that nobody fertilized grows to next door",
                "all but 2, 3",
            ),
            ("bone meal lets grass grow over the edge", "all but 1, 2"),
            (
                "a dispenser lets grass grow over the edge",
                "all but 0, 1, 2",
            ),
        ],
    );
}

#[test]
fn fighting() {
    check(
        &refused(&town(&[]), FIGHTING),
        &[
            ("a player hits another at home", "no: Flag(pvp)"),
            ("a player hits another next door", "no: Flag(pvp)"),
            ("a player hits an animal next door", "no: NotYours"),
            ("a player hits a tame animal next door", "no: NotYours"),
            ("a player hits a villager next door", "no: NotYours"),
            ("a player hits a monster next door", "no: NotYours"),
            ("a player hits an armour stand next door", "no: NotYours"),
            ("a player hits an end crystal next door", "no: NotYours"),
            ("a player hits a boat next door", "no: NotYours"),
            (
                "a player shoots at a pot next door",
                "no: Flag(projectile-change-block)",
            ),
            (
                "a player shoots at a bell next door",
                "no: Flag(projectile-change-block)",
            ),
            (
                "a player lights a candle with an arrow next door",
                "no: Flag(projectile-change-block)",
            ),
            ("a player makes a portal next door", "no: NotYours"),
            ("a player fishes next door", "no: NotYours"),
            (
                "a dying player leaves cobwebs next door",
                "no: Flag(weaving-death-place)",
            ),
            ("a wolf bites a sheep next door", "no: Crosses"),
            ("a creeper hurts a sheep over the edge", "no: Crosses"),
            ("a creeper explodes near the edge", "no: Flag(explosion)"),
            (
                "a creeper that hunts Ben explodes there",
                "no: Flag(explosion)",
            ),
            ("a mob appears at home", "no: Area"),
            ("an enderman takes a block at home", "no: Flag(mob-break)"),
            (
                "a sheep eats grass at home",
                "no: Flag(entity-change-block)",
            ),
            ("an enderman next door puts a block here", "no: Crosses"),
            ("a skeleton shoots a painting next door", "no: Crosses"),
            ("an empty minecart rolls over the edge", "no: Road"),
        ],
    );
}

#[test]
fn nature() {
    check(
        &refused(&town(&[]), NATURE),
        &[
            ("fire spreads in between", "no: Road"),
            ("a block burns away", "no: Flag(block-burn)"),
            ("vines grow in between", "no: Road"),
            ("snow settles", "no: Flag(snow-form)"),
            ("water freezes", "no: Flag(ice-form)"),
            ("ice melts", "no: Flag(ice-melt)"),
            ("water freezes underfoot", "no: Flag(ice-form)"),
            ("a snow golem leaves snow", "no: Flag(snow-form)"),
            ("copper weathers", "no: Flag(copper-oxide)"),
            ("coral dries", "no: Flag(coral-dry)"),
            ("farmland dries", "no: Flag(soil-dry)"),
        ],
    );
}
