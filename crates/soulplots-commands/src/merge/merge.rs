//! `/plot merge`: joins a plot with its neighbours.

use std::collections::BTreeSet;
use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::caller::WithOwn;
use soulkit::command::confirm::Question;
use soulkit::command::direction::Direction;
use soulkit::command::kind::Choice;
use soulkit::command::{Answer, Before, Failure, Optional, Outcome};
use soulkit::message::Message;
use soulplots_core::grid::{PlotId, Side};
use soulplots_core::plot::Plot;
use soulplots_core::view::{Area, View, WorkNo};
use soulplots_core::work::Ordered;

use super::ROADS;
use crate::access::{self, Right, Spot};
use crate::kind::OnePlot;
use crate::pay::{self, Deal};
use crate::{Asker, Command, PLOT, Seen, SoulPlots, ask, begin, look};

/// Behind it stands how many plots a merged one can have.
const NODE: &str = "soulplots.merge";
/// Joins other people's plots.
const ADMIN: &str = "soulplots.admin.command.merge";
/// Leaves the blocks of the road.
const KEEP_ROAD: &str = "soulplots.merge.keeproad";
/// Joins with somebody else's plot if they agree.
const OTHER: &str = "soulplots.merge.other";
/// The same while they are not there.
const OFFLINE: &str = "soulplots.admin.command.merge.other.offline";

/// Where the neighbours are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// At one side.
    To(Side),
    /// Around it.
    All,
    /// The same, as a claimed plot is joined by itself.
    Auto,
}

impl Way {
    /// Its name for other plugins.
    const fn name(self) -> &'static str {
        match self {
            Self::To(Side::North) => "north",
            Self::To(Side::East) => "east",
            Self::To(Side::South) => "south",
            Self::To(Side::West) => "west",
            Self::All => "all",
            Self::Auto => "auto",
        }
    }

    fn sides(self) -> Vec<Side> {
        match self {
            Self::To(side) => vec![side],
            Self::All | Self::Auto => Side::ALL.to_vec(),
        }
    }
}

const WAY: Choice<Way> = Choice(&[
    (&["all"], Way::All),
    (&["n", "north"], Way::To(Side::North)),
    (&["e", "east"], Way::To(Side::East)),
    (&["s", "south"], Way::To(Side::South)),
    (&["w", "west"], Way::To(Side::West)),
    (&["auto"], Way::Auto),
]);

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        way: Option<Way> = Optional(WAY),
        removes_roads: Option<bool> = Optional(ROADS),
    }
}

pub const COMMAND: Command = Command::new(&["merge", "m"], NODE, |given, call| {
    let (input, caller) = (Input::read(given)?, call.caller());
    let way = match input.way {
        Some(way) => way,
        None => Way::To(ahead(caller)?),
    };
    let removes_roads = input.removes_roads.unwrap_or(true);
    let spot = access::spot(caller, input.plot)?;
    let right = access::manage(caller, spot, ADMIN)?;
    if way == Way::All {
        access::needs(caller, "soulplots.merge.all")?;
    }
    if !removes_roads {
        access::needs(caller, KEEP_ROAD)?;
    }
    let area = access::area(&call.own().view, spot)?;
    let (_, plot) = right.check(area, spot.id)?;
    if area.is_single() {
        return Err(Message::new("merge.single").into());
    }
    let (mut partners, others) = neighbours(caller, area, plot, &way.sides());
    if partners.is_empty() {
        // `all` and `auto` are only about one's own.
        let other = others.first().filter(|_| matches!(way, Way::To(_)));
        if let Some(&other) = other {
            let agreement = call.agreement();
            let id = Spot { id: other, ..spot };
            access::needs(caller, OTHER)?;
            if let Some(question) = consent(caller, spot, id)? {
                agreement.confirm(question)?;
            }
            partners.insert(other);
        }
    }
    let most = access::limit(caller, NODE);
    let merge = Merge {
        spot,
        right,
        partners,
        most,
        removes_roads,
        by: begin::who(caller),
    };
    merge.carry_out(caller, way)
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("merge.merge");

/// Joins a plot with those of the same owners beside it, for another plugin, which pays nothing.
pub fn merge(
    caller: Asker<'_>,
    spot: Spot,
    right: Right,
    way: Way,
    order: Option<&Arc<Ordered>>,
) -> Result<WorkNo, Message> {
    let area = access::area(&caller.own().view, spot)?;
    let (_, plot) = right.check(area, spot.id)?;
    if area.is_single() {
        return Err(Message::new("merge.single"));
    }
    let (partners, _) = neighbours(caller, area, plot, &way.sides());
    let merge = Merge {
        spot,
        right,
        partners,
        most: None,
        removes_roads: true,
        by: begin::who(caller),
    };
    merge.ask(caller, way)?;
    begin::change(caller, order, |view| Ok(merge.make(view)?.0))
}

/// Joins a plot its owner has got just now with their others beside it, if the area does that by
/// itself. `before` is the work that the same command has begun there. What comes of it, or why it is
/// refused, stands behind `answer`.
pub fn beside(
    caller: Asker<'_>,
    spot: Spot,
    player: u128,
    before: Option<WorkNo>,
    answer: Outcome<SoulPlots>,
) -> Outcome<SoulPlots> {
    let seen = caller.own();
    let area = seen.view.area(spot.area);
    if !area.is_some_and(|area| area.rules.joins_claimed) {
        return answer;
    }
    // The state the command began with does not know the new owner.
    let own = Seen::new(
        seen.server.newest(),
        Arc::clone(&seen.settings),
        Arc::clone(&seen.server),
        seen.by.clone(),
    );
    let right = Right::of_new_owner(player, ADMIN, before);
    match join(&WithOwn { caller, own }, spot, right) {
        Ok(None) => answer,
        Ok(Some(joined)) => followed(answer, Ok(joined)),
        Err(why) => followed(answer, Err(why)),
    }
}

/// Joins a plot with all others of its owner beside it; `None` if there are none.
fn join(
    caller: Asker<'_>,
    spot: Spot,
    right: Right,
) -> Result<Option<Outcome<SoulPlots>>, Failure> {
    let area = access::area(&caller.own().view, spot)?;
    let (_, plot) = right.check(area, spot.id)?;
    let (partners, _) = neighbours(caller, area, plot, &Side::ALL);
    if partners.is_empty() {
        return Ok(None);
    }
    let merge = Merge {
        spot,
        right,
        partners,
        most: access::limit(caller, NODE),
        removes_roads: true,
        by: begin::who(caller),
    };
    merge.carry_out(caller, Way::Auto).map(Some)
}

/// An answer with what came of joining behind it.
fn followed(answer: Outcome<SoulPlots>, joined: Answer<SoulPlots>) -> Outcome<SoulPlots> {
    let why = match joined {
        // It costs something, which is paid off the tick.
        Ok(Outcome::Later(job)) => {
            return Outcome::later(move |caller| Ok(followed(answer, job(caller))));
        }
        Ok(Outcome::Reply(lines)) => return pay::with(answer, lines),
        Ok(_) => return answer,
        Err(Failure::Refused(why)) => why,
        Err(Failure::Typed(fault)) => fault.what,
        Err(Failure::Confirm(question)) => question.why().clone(),
        Err(_) => Message::new("access.changed"),
    };
    let line = Message::join([Message::new("merge.not-joined"), Message::text(" "), why]);
    pay::with(answer, vec![look::error(line)])
}

/// Where the sender looks.
fn ahead(caller: Asker<'_>) -> Result<Side, Message> {
    let view = caller.view();
    let view = view.ok_or_else(|| Message::new("merge.no-view"))?;
    let [x, _, z] = Direction::compass(view, 0).step();
    let is_it = |side: &Side| side.step() == [x, z];
    let side = Side::ALL.into_iter().find(is_it);
    side.ok_or_else(|| Message::new("merge.no-view"))
}

/// The plots beside one at some sides: those of the same owner, and others.
fn neighbours(
    caller: Asker<'_>,
    area: &Area,
    plot: &Plot,
    sides: &[Side],
) -> (BTreeSet<PlotId>, Vec<PlotId>) {
    let player = begin::who(caller).filter(|player| plot.is_owner(*player));
    let is_same = |other: &Plot| match player {
        Some(player) => other.is_owner(player),
        // An admin joins what belongs to the owners of the plot.
        None => plot.owners().any(|owner| other.is_owner(owner)),
    };
    let (mut own, mut others) = (BTreeSet::new(), Vec::new());
    for lot in plot.lots() {
        for side in sides {
            let Ok((_, other)) = access::owned(area, lot.id().next(*side)) else {
                continue;
            };
            if other.id() == plot.id() {
                // Closes the road inside, too.
                if !lot.joins().has(*side) {
                    own.insert(plot.id());
                }
            } else if is_same(other) {
                own.insert(other.id());
            } else {
                others.push(other.id());
            }
        }
    }
    (own, others)
}

/// What an owner of the other plot has to agree to; `None` if nobody is there and the sender may
/// go on without.
fn consent(
    caller: Asker<'_>,
    spot: Spot,
    other: Spot,
) -> Result<Option<Question>, Failure> {
    let area = access::area(&caller.own().view, spot)?;
    let (_, plot) = access::owned(area, other.id)?;
    let mut players = caller.players().into_iter();
    let Some(owner) = players.find(|player| plot.is_owner(player.id)) else {
        if access::may(caller, OFFLINE) {
            return Ok(None);
        }
        let id = begin::name(caller, other);
        let away = Message::new("merge.nobody-there").arg(id);
        let needed = access::missing(OFFLINE);
        return Err(Message::join([away, Message::text(" "), needed]).into());
    };
    let asker = begin::who(caller).map_or_else(
        || Message::new("merge.server"),
        |player| look::player(caller, player),
    );
    let what = Message::new("merge.sure").arg(asker);
    let what = what.arg(begin::name(caller, spot));
    let what = what.arg(begin::name(caller, other));
    Ok(Some(
        begin::question(caller, what, &[spot, other], "")?.by(owner),
    ))
}

/// What is to be joined, by whom.
#[derive(Clone)]
struct Merge {
    spot: Spot,
    right: Right,
    /// The first ids of the other plots.
    partners: BTreeSet<PlotId>,
    /// How many plots one can have; `None` without a limit.
    most: Option<usize>,
    removes_roads: bool,
    by: Option<u128>,
}

impl Merge {
    /// Does it, if limit, money and other plugins allow it.
    fn carry_out(self, caller: Asker<'_>, way: Way) -> Answer<SoulPlots> {
        let (spot, view) = (self.spot, &caller.own().view);
        let deal = Deal {
            from: self.by,
            to: None,
            amount: self.price(caller, access::area(view, spot)?)?,
            command: "merge",
            area: spot.area,
            plot: Some(spot.id),
        };
        pay::check(caller, &deal)?;
        self.ask(caller, way)?;
        pay::run(
            caller,
            deal,
            move |caller| {
                let mut lots = 0;
                begin::change(caller, None, |view| {
                    let (work, count) = self.make(view)?;
                    lots = count;
                    Ok(work)
                })?;
                Ok(lots)
            },
            move |caller, lots, more| {
                let line = Message::new("merge.done").arg(begin::name(caller, spot));
                let line = line.arg(lots);
                Ok(pay::with(line.into(), more))
            },
        )
    }

    /// Asks other plugins, and only about what could be.
    fn ask(&self, caller: Asker<'_>, way: Way) -> Result<(), Message> {
        self.clone().make(&mut caller.own().view.as_ref().clone())?;
        let others: Vec<_> = self.partners.iter().map(PlotId::to_string).collect();
        let more = [
            ("way", way.name().to_owned()),
            ("with", others.join(" ")),
            ("removes-roads", self.removes_roads.to_string()),
        ];
        ask::others(caller, "merge", self.spot, &more)
    }

    /// What it costs: the same for each plot joined, however many the player has then.
    fn price(&self, caller: Asker<'_>, area: &Area) -> Result<f64, Message> {
        let Some(player) = self.by else {
            return Ok(0.0);
        };
        let has = area.plots.of(player).map(|(_, plot)| {
            let lots = plot.lots().iter();
            lots.filter(|lot| lot.owner() == player).count()
        });
        let joined = self.partners.iter().filter(|id| **id != self.spot.id);
        let each = pay::price(caller, area, |prices| &prices.merge, has.sum(), 1)?;
        #[allow(clippy::cast_precision_loss, reason = "nobody has that many plots")]
        let amount = each * joined.count() as f64;
        Ok(amount)
    }

    /// Joins them and answers which work follows and how many lots that are now.
    fn make(self, view: &mut View) -> Result<(WorkNo, usize), Message> {
        let spot = self.spot;
        let area = access::area(view, spot)?;
        let (_, plot) = self.right.check(area, spot.id)?;
        if self.partners.is_empty() {
            return Err(Message::new("merge.nobody"));
        }
        let mut lots: Vec<_> = plot.lots().to_vec();
        for &id in self.partners.iter().filter(|id| **id != spot.id) {
            let (_, partner) = access::at_rest(area, id)?;
            lots.extend_from_slice(partner.lots());
        }
        self.check(plot.lots().len(), lots.len())?;
        // Wherever two of them touch, so that no road stays inside.
        let ids: BTreeSet<_> = lots.iter().map(soulplots_core::plot::Lot::id).collect();
        let mut joins = Vec::new();
        for lot in &lots {
            for side in [Side::East, Side::South] {
                if ids.contains(&lot.id().next(side)) && !lot.joins().has(side) {
                    joins.push((lot.id(), side));
                }
            }
        }
        let begun = view.merge_after(
            spot.area,
            &joins,
            self.removes_roads,
            self.by,
            self.right.before,
        );
        begun
            .map(|work| (work, lots.len()))
            .map_err(|why| begin::refused(&why, view, spot))
    }

    fn check(&self, now: usize, then: usize) -> Result<(), Message> {
        let Some(most) = self.most.filter(|&most| then > now && then > most) else {
            return Ok(());
        };
        let why = if most == 0 {
            Message::new("merge.no-number")
        } else {
            Message::new("merge.too-many")
                .arg(then)
                .arg(most)
        };
        let needed = access::missing(&format!("{NODE}.{then}"));
        Err(Message::join([why, Message::text(" "), needed]))
    }
}
