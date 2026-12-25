//! Answers the questions of the shared protection.

use std::fmt;

use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::{Action, Case, Ground, Spot, Subject, What};

use super::Why;
use super::judge::{Found, height, judge};
use crate::grid::PlotId;
use crate::plot::Online;
use crate::rule::{self, Rule, Way};
use crate::set::Place;
use crate::view::{AreaNo, View, WorldKey};

/// The areas of a world as the ones who answer.
#[derive(Clone, Copy)]
pub struct Protection<'a> {
    pub(super) view: &'a View,
    pub(super) areas: &'a [AreaNo],
    pub(super) online: &'a dyn Online,
}

/// The areas around some places, for one action.
#[derive(Clone, Copy, Debug)]
pub struct Near<'a> {
    protection: Protection<'a>,
    rule: &'static Rule,
}

impl<'a> Protection<'a> {
    /// The areas of a loaded world; `None` if it has none, and nothing is protected. `online`
    /// knows who is on the server.
    #[inline]
    pub fn new(view: &'a View, world: WorldKey, online: &'a dyn Online) -> Option<Self> {
        Some(Self {
            view,
            areas: view.world(world)?,
            online,
        })
    }

    #[inline]
    fn find(&self, at: BlockPos) -> Found<'a> {
        for &number in self.areas {
            let Some(area) = self.view.area(number) else {
                continue;
            };
            if let Some((id, place)) = area.plots.find(at.x, at.z) {
                return Found {
                    area: Some((number, area)),
                    id,
                    place,
                };
            }
        }
        Found {
            area: None,
            id: PlotId::new(0, 0),
            place: Place::Outside,
        }
    }
}

impl Protection<'_> {
    /// Whether a player may shoot or throw something from this block.
    pub fn throws(&self, player: u128, is_wind_charge: bool, at: BlockPos) -> Result<(), Why> {
        let rule = if is_wind_charge {
            rule::of(Action::BurstWind)
        } else {
            &rule::THROW
        };
        let mut case = Case::new(Action::BurstWind, What::Nothing);
        case.subject = Subject::Player(player);
        judge(rule, &case, &self.find(at), None, self.online)
    }

    /// Whether a box of at least three blocks each way lies inside one plot that has an owner and
    /// on which no work runs. A smaller one does not tell what stands beside the place: the
    /// machine can be next door.
    fn is_in_one_plot(&self, within: &BlockBox) -> bool {
        let (from, to) = (within.min(), within.max());
        if to.x - from.x < 2 || to.z - from.z < 2 {
            return false;
        }
        let [low, high] = [from, to].map(|corner| self.find(corner));
        let Some((_, area)) = low.area else {
            return false;
        };
        matches!(low.place, Place::Plot(_))
            && low.id == high.id
            && low.is_same(&high)
            && area.is_open
            && area.locks.by(low.id).is_none()
    }
}

impl Ground for Protection<'_> {
    type Why = Why;
    type Spot<'a>
        = Near<'a>
    where
        Self: 'a;

    #[inline]
    fn spot(&self, action: Action, within: BlockBox) -> Option<Near<'_>> {
        let rule = rule::of(action);
        if rule.is_free() {
            return None;
        }
        let touches = |&number: &AreaNo| {
            let area = self.view.area(number);
            area.is_some_and(|area| {
                rule.is_used(&area.rules) && area.plots.grid().cells(&within).is_some()
            })
        };
        if !self.areas.iter().any(touches) {
            return None;
        }
        // Hoppers ask far more often than anybody else, and nearly always inside one plot.
        if action == Action::MoveItem && self.is_in_one_plot(&within) {
            return None;
        }
        Some(Near {
            protection: *self,
            rule,
        })
    }
}

impl<'a> Near<'a> {
    /// Hands over each place with its answer, until `then` says no. Places in a row in the same
    /// plot are judged once.
    #[inline]
    fn each(
        &self,
        case: &Case,
        places: &[BlockPos],
        mut then: impl FnMut(usize, Result<(), Why>) -> bool,
    ) {
        let find = |at| self.protection.find(at);
        let from = self.source(case).map(find);
        let mut last: Option<(Found<'a>, Result<(), Why>)> = None;
        for (index, &at) in places.iter().enumerate() {
            let found = find(at);
            let known = last.filter(|(last, _)| last.id == found.id && last.is_same(&found));
            let mut answer = known.map_or_else(
                || {
                    judge(
                        self.rule,
                        case,
                        &found,
                        from.as_ref(),
                        self.protection.online,
                    )
                },
                |(_, answer)| answer,
            );
            last = Some((found, answer));
            if let (Ok(()), Some((_, area))) = (answer, found.area) {
                answer = height(self.rule, case, &area.rules, at);
            }
            if !then(index, answer) {
                return;
            }
        }
    }

    /// Where it comes from: the case says so, or the thing behind it stands there.
    #[inline]
    fn source(&self, case: &Case) -> Option<BlockPos> {
        match (case.from, case.subject) {
            _ if matches!(self.rule.way, Way::Appear(_)) => None,
            (Some(from), _) | (None, Subject::Place(from)) => Some(from),
            _ => None,
        }
    }
}

impl Spot for Near<'_> {
    type Why = Why;

    #[inline]
    fn may(&self, case: &Case, places: &[BlockPos]) -> Result<(), Why> {
        let mut answer = Ok(());
        self.each(case, places, |_, this| {
            answer = this;
            answer.is_ok()
        });
        answer
    }

    fn sift(
        &self,
        case: &Case,
        places: &[BlockPos],
        mut stay: impl FnMut(usize),
    ) -> Result<(), Why> {
        // An explosion that may not be where it begins breaks nothing anywhere. Where it may hurt or
        // push beings all the same, it does only that; otherwise there is none.
        if let (Way::Inside, Some(from)) = (self.rule.way, case.from) {
            let found = self.protection.find(from);
            let ask = |rule| judge(rule, case, &found, None, self.protection.online);
            if let Err(why) = ask(self.rule) {
                let Action::Explode(blast) = case.action else {
                    return Err(why);
                };
                ask(rule::of(Action::HurtByBlast(blast))).map_err(|_| why)?;
                (0..places.len()).for_each(stay);
                return Ok(());
            }
        }
        self.each(case, places, |index, answer| {
            if answer.is_err() {
                stay(index);
            }
            true
        });
        Ok(())
    }
}

impl fmt::Debug for Protection<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Protection").field(&self.areas).finish()
    }
}
