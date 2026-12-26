//! The order of the questions for one place.

use soulkit::pos::BlockPos;
use soulkit_protect::{Action, Case, Subject};

use super::Why;
use crate::flag;
use crate::grid::PlotId;
use crate::plot::{Online, Plot, Standing};
use crate::rule::{Guests, Rule, Way};
use crate::set::{Place, PlotNo};
use crate::view::{Area, AreaNo, Rules};

/// A place that was looked up. Everything in the same plot has the same answer, except for
/// heights.
#[derive(Clone, Copy)]
pub(super) struct Found<'a> {
    /// `None` outside of all areas.
    pub(super) area: Option<(AreaNo, &'a Area)>,
    pub(super) id: PlotId,
    pub(super) place: Place,
}

impl Found<'_> {
    /// Whether it is the same (merged) plot, or road of the same area.
    #[inline]
    pub(super) fn is_same(&self, other: &Self) -> bool {
        self.place == other.place && self.area.map(|area| area.0) == other.area.map(|area| area.0)
    }
}

/// Whether something may be done at a place. `from` is where it comes from, if that is known.
pub(super) fn judge(
    rule: &Rule,
    case: &Case,
    at: &Found<'_>,
    from: Option<&Found<'_>>,
    online: &dyn Online,
) -> Result<(), Why> {
    let Some((_, area)) = at.area else {
        // Nothing is protected there, but what belongs to an area stays inside.
        return if from.is_some_and(|from| from.area.is_some()) {
            Err(Why::Crosses)
        } else {
            Ok(())
        };
    };
    if !rule.is_used(&area.rules) {
        return Ok(());
    }
    if !area.is_open {
        return Err(Why::Closed);
    }
    if let Some(work) = area.locks.by(at.id) {
        // One that was put back at each tick would never be on the disk, and a plot that has gone
        // elsewhere is closed until all of it is. Before that, one that rolls into a chunk already
        // read would be in none of the files.
        let rolls_on = case.action == Action::RollVehicle
            && area.locks.has_landed(work)
            && from.is_some_and(|it| it.is_same(at));
        return if rolls_on {
            Ok(())
        } else {
            Err(Why::Working(work))
        };
    }
    if let Way::Appear(origin) = rule.way {
        return if area.rules.origins.has(origin) {
            Ok(())
        } else {
            Err(Why::Area)
        };
    }
    match at.place {
        Place::Road => road(rule, case, &area.rules)?,
        Place::Unowned(_) if !may_unowned(rule.way, &area.rules) => return Err(Why::Unowned),
        // Without an owner only the area's own flags are there.
        Place::Unowned(_) => switches(rule, &area.rules, &flag::Flags::default())?,
        Place::Plot(number) => {
            let plot = area.plots.get(number).ok_or(Why::Unowned)?;
            if from.is_some_and(|from| !from.is_same(at)) {
                return Err(Why::Crosses);
            }
            return owned(rule, case, &area.rules, (number, plot), online);
        }
        Place::Outside => return Ok(()),
    }
    if from.is_some_and(|from| !from.is_same(at)) {
        return Err(Why::Crosses);
    }
    Ok(())
}

/// Whether anybody may do it on a plot without an owner.
#[inline]
fn may_unowned(way: Way, rules: &Rules) -> bool {
    match way {
        Way::Rights(Guests::Everybody) => true,
        Way::Rights(Guests::Placing) => rules.has_things_unowned,
        _ => false,
    }
}

/// What has to be on or off for everybody.
#[inline]
fn switches(rule: &Rule, rules: &Rules, own: &flag::Flags) -> Result<(), Why> {
    let is_on = |flag: &flag::Flag| rules.flags.is_on(own, *flag);
    let is_off = |flag: &flag::Flag| !is_on(flag);
    let missing = rule.needs.filter(is_off);
    let missing = missing.or_else(|| rule.needs_too.filter(is_off));
    match missing.or_else(|| rule.forbids.filter(is_on)) {
        Some(flag) => Err(Why::Flag(flag)),
        None => Ok(()),
    }
}

/// On the road only its own flags permit something; nobody has rights there.
fn road(rule: &Rule, case: &Case, rules: &Rules) -> Result<(), Why> {
    let own = rules.roads.flags();
    let is_on = |flag| rules.roads.is_on(own, flag);
    let may = if let Way::Rights(guests) = rule.way {
        rule.needs.is_none_or(is_on)
            && !rule.forbids.is_some_and(is_on)
            && !rule.keeps.is_some_and(is_on)
            && guests.may(&rules.roads, own, case.what)
    } else {
        let is_on = |flag| own.is_on(flag);
        rule.needs.is_some_and(is_on) && rule.needs_too.is_none_or(is_on)
    };
    if may { Ok(()) } else { Err(Why::Road) }
}

/// A plot with an owner.
#[inline]
fn owned(
    rule: &Rule,
    case: &Case,
    rules: &Rules,
    (number, plot): (PlotNo, &Plot),
    online: &dyn Online,
) -> Result<(), Why> {
    switches(rule, rules, &plot.flags)?;
    let Way::Rights(guests) = rule.way else {
        return Ok(());
    };
    if let (Some(flag), Subject::Place(_) | Subject::Unknown) = (rule.needs_by_itself, case.subject)
        && !rules.flags.is_on(&plot.flags, flag)
    {
        return Err(Why::Flag(flag));
    }
    if rule.is_building && rules.done_restricts_building && plot.flags.has(flag::DONE) {
        return Err(Why::Done(number));
    }
    let is_away = match case.subject {
        // It is in the same plot, or it would have been refused by now.
        Subject::Place(_) => return Ok(()),
        Subject::Unknown => false,
        Subject::Player(player) => match plot.standing(player) {
            Standing::Owner | Standing::Trusted => return Ok(()),
            Standing::Added if plot.is_attended(online) => return Ok(()),
            Standing::Added => true,
            Standing::Guest => false,
            Standing::Denied => return Err(Why::Denied(number)),
        },
    };
    let is_kept = rule
        .keeps
        .is_some_and(|flag| rules.flags.is_on(&plot.flags, flag));
    if !is_kept && guests.may(&rules.flags, &plot.flags, case.what) {
        return Ok(());
    }
    Err(if is_away {
        Why::OwnerAway(number)
    } else {
        Why::NotYours {
            plot: number,
            flag: guests.flags(case.what).first().copied(),
        }
    })
}

/// Whether a player builds at a height where one may.
pub(super) fn height(rule: &Rule, case: &Case, rules: &Rules, at: BlockPos) -> Result<(), Why> {
    // Of bone meal on the ground everything is asked that it could reach, which can lie below the world.
    if !rule.is_building
        || case.action == Action::FertilizeGround
        || !matches!(case.subject, Subject::Player(_))
    {
        return Ok(());
    }
    if case.action == Action::Break && rules.bedrock.is_some_and(|bedrock| at.y <= bedrock) {
        return Err(Why::Bedrock);
    }
    let [low, high] = rules.heights;
    if (low..=high).contains(&at.y) {
        Ok(())
    } else {
        Err(Why::Height)
    }
}
