//! Making roads and other ground nobody owns anew, a part of the world after another, behind all works
//! on plots.

use std::sync::Arc;

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulplots_core::grid::Plan;
use soulplots_core::view::{View, WorkNo};
use soulplots_core::work::{Order, Work};

use super::Works;

/// So many chunks can wait for being saved until the next part begins. All of them are noted.
const MOST_UNSAVED: usize = 1 << 15;

/// The part of the world whose roads or free ground a work makes.
pub fn part(work: &Work) -> Option<&Plan> {
    match &work.order {
        Order::Roads { part, .. } | Order::Unowned { part } => Some(part),
        _ => None,
    }
}

/// Whether a work on plots and one on roads touch the same ground.
pub fn meet(view: &View, plots: &Work, roads: &Work) -> bool {
    let Some(part) = part(roads) else {
        return false;
    };
    plots.places().any(|place| {
        let area = view.find(&place.area);
        let area = area.filter(|_| place.area == roads.at.area);
        area.is_some_and(|(_, area)| {
            let grid = area.plots.grid();
            // The walls and roads around it change with it.
            let more = grid.road().saturating_add(1);
            plots.plans(place, grid).iter().any(|cell| {
                (0..2).all(|axis| {
                    cell.min[axis].saturating_sub(more) <= part.max[axis]
                        && cell.max[axis].saturating_add(more) >= part.min[axis]
                })
            })
        })
    })
}

/// The next part whose turn it is; `is_settled` says which works are done but for being saved.
pub fn next(view: &View, is_settled: impl Fn(WorkNo) -> bool) -> Option<(WorkNo, &Arc<Work>)> {
    let (settled, open): (Vec<_>, Vec<_>) = view
        .works()
        .iter()
        .partition(|(number, _)| is_settled(*number));
    let unsaved: usize = settled
        .iter()
        .filter(|(_, work)| part(work).is_some())
        .map(|(_, work)| work.at.left.unsaved.len())
        .sum();
    if unsaved >= MOST_UNSAVED {
        return None;
    }
    let is_road = |work: &Work| part(work).is_some();
    let mut roads = open.iter().filter(|(_, work)| is_road(work));
    let is_free = |(_, work): &&(WorkNo, &Arc<Work>)| {
        let mut plots = open.iter().filter(|(_, other)| !is_road(other));
        super::runner::is_there(view, work) && !plots.any(|(_, other)| meet(view, other, work))
    };
    roads.find(is_free).copied()
}

impl Works {
    /// Says that the roads of an area are done, once the last part is.
    pub(super) fn roads_done(&self, done: &Work) {
        let view = self.areas().get();
        let is_left = |(_, work): (WorkNo, &Arc<Work>)| {
            matches!(work.order, Order::Roads { .. })
                && !work.is_settled()
                && work.at.area == done.at.area
        };
        if !view.works().iter().any(is_left) {
            let line = Message::new("work.roads").arg(done.at.area.to_string());
            self.say(done, line.tone(Tone::Done));
        }
    }

    /// Tells whoever wanted a work, also the console.
    pub(super) fn say(&self, work: &Work, what: Message) {
        let whose = work.by.map_or(Sender::Console, Sender::Player);
        self.texts().send(whose, vec![what]);
    }
}
