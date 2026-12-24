//! Which handlers the areas need.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use soulkit_protect::{Action, Follow};
use soulkit_protect_server::{Contract, Wake, handler, movement};
use soulplots_core::view::View;

use crate::handler::Topic;
use crate::rights::{self, Rights};
use crate::visit::{self, Visits};

/// What a handler is for: those shared with other plugins and our own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Asks before something is done.
    Shared(handler::Topic),
    /// Only SoulPlots has it.
    Own(Topic),
    /// Follows players from place to place.
    Movement(movement::Topic),
    /// What else happens to them there.
    Visit(visit::Topic),
}

impl From<movement::Topic> for Need {
    fn from(topic: movement::Topic) -> Self {
        Self::Movement(topic)
    }
}

impl From<handler::Topic> for Need {
    fn from(topic: handler::Topic) -> Self {
        Self::Shared(topic)
    }
}

impl From<Topic> for Need {
    fn from(topic: Topic) -> Self {
        Self::Own(topic)
    }
}

/// The handlers, which follow the state: each is awake as long as an area has a say in what it
/// asks for.
#[derive(Debug)]
pub struct Handlers {
    wake: Wake<Need>,
    /// Answers other plugins as long as there are plots.
    contract: Contract<Rights>,
    /// Follows players through the areas, once it is there.
    visits: OnceLock<Visits>,
}

impl Handlers {
    pub const fn new(wake: Wake<Need>, rights: Rights) -> Self {
        Self {
            wake,
            contract: rights::contract(rights),
            visits: OnceLock::new(),
        }
    }

    /// From now on players online get what changes around them.
    pub fn follow_with(&self, visits: Visits) {
        self.visits.get_or_init(|| visits);
    }

    /// What the handlers that are awake are for, each once.
    pub fn awake(&self) -> Vec<String> {
        let names = self.wake.awake().map(|need| match need {
            Need::Shared(topic) => format!("{topic:?}"),
            Need::Own(topic) => format!("{topic:?}"),
            Need::Movement(topic) => format!("{topic:?}"),
            Need::Visit(topic) => format!("{topic:?}"),
        });
        let names: BTreeSet<_> = names.collect();
        names.into_iter().collect()
    }

    /// Something else holds for this player.
    pub fn look_at(&self, player: u128) {
        if let Some(visits) = self.visits.get() {
            movement::look_at(visits, player);
        }
    }
}

impl Follow<View> for Handlers {
    fn before(&self, next: &View) {
        self.wake.wake(|need| wants(next, need));
        if next.asks(Action::Break) {
            self.contract.wake();
        }
    }

    fn after(&self, now: &View) {
        if !now.asks(Action::Break) {
            self.contract.rest();
        }
        self.wake.rest(|need| wants(now, need));
        if let Some(visits) = self.visits.get() {
            movement::look(visits, now.needs().areas);
        }
    }
}

/// Whether handlers for this have something to do.
fn wants(view: &View, need: Need) -> bool {
    match need {
        Need::Shared(topic) => topic.actions().iter().any(|&action| view.asks(action)),
        Need::Own(topic) => topic.is_needed(view),
        Need::Movement(topic) => {
            let needs = view.needs();
            topic.is_needed(needs.refuses, needs.areas)
        }
        Need::Visit(topic) => topic.is_needed(view),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulkit_protect_server::Handlers as Taken;
    use soulkit_protect_server::handler::Topic as Shared;
    use soulplots_core::flag::{self, Flags, Value};
    use soulplots_core::grid::{Grid, PlotId};
    use soulplots_core::plot::Plot;
    use soulplots_core::set::Plots;
    use soulplots_core::view::{Area, WorldKey};

    use super::*;
    use crate::plugin::SoulPlots;

    #[test]
    fn handlers_wake_with_the_first_area_in_a_loaded_world() {
        let mut list = Vec::new();
        handler::add_all::<SoulPlots, Need>(&mut Taken::listing(&mut list)).unwrap();
        crate::handler::add_all(&mut Taken::listing(&mut list)).unwrap();
        let resting = |view: &View| {
            let resting = list.iter().filter(|one| !wants(view, one.topic));
            resting.map(|one| one.topic).collect::<Vec<_>>()
        };
        let mut view = View::default();
        assert_eq!(resting(&view).len(), list.len());
        let plots = Plots::new(Grid::new(42, 7, None).unwrap());
        let area = view.insert(Area::new("plots", "plots", plots)).unwrap();
        assert_eq!(resting(&view).len(), list.len(), "its world is not loaded");
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        view.load(key, "plots");
        // What a setting asks for, and flags nobody has set.
        let flags = [
            Topic::Redstone,
            Topic::Physics,
            Topic::Drops,
            Topic::InstaBreak,
            Topic::Invincible,
            Topic::KeepInventory,
            Topic::Caps,
            Topic::Caps,
        ];
        let flags = flags.map(Need::Own).to_vec();
        let push = vec![Need::Shared(Shared::Push)];
        assert_eq!(resting(&view), [push, flags].concat());
        view.acting.needs_member = true;
        let area = view.area_mut(area).unwrap();
        Arc::make_mut(&mut area.rules).strict.pushing_vehicles = true;
        let mut plot = Plot::new(PlotId::new(0, 0), 1, 0);
        plot.flags = Flags::default();
        for flag in [
            flag::DISABLE_PHYSICS,
            flag::TILE_DROP,
            flag::INSTABREAK,
            flag::INVINCIBLE,
            flag::KEEP_INVENTORY,
        ] {
            assert!(plot.flags.set(flag, Value::Switch(true)));
        }
        assert!(plot.flags.set(flag::MISC_CAP, Value::Whole(1)));
        area.plots.insert(plot).unwrap();
        assert_eq!(resting(&view), []);
        view.unload(key.index);
        assert_eq!(resting(&view).len(), list.len());
    }
}
