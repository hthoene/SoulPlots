//! Which handlers the areas need.

use soulkit_protect::{Action, Follow};
use soulkit_protect_server::handler::Topic;
use soulkit_protect_server::{Contract, Wake};
use soulplots_core::view::View;

use crate::rights::{self, Rights};

/// The handlers, which follow the state: each is awake as long as an area has a say in what it
/// asks for.
#[derive(Debug)]
pub struct Handlers {
    wake: Wake<Topic>,
    /// Answers other plugins as long as there are plots.
    contract: Contract<Rights>,
}

impl Handlers {
    pub const fn new(wake: Wake<Topic>, rights: Rights) -> Self {
        Self {
            wake,
            contract: rights::contract(rights),
        }
    }
}

impl Follow<View> for Handlers {
    fn before(&self, next: &View) {
        self.wake.wake(|topic| wants(next, topic));
        if next.asks(Action::Break) {
            self.contract.wake();
        }
    }

    fn after(&self, now: &View) {
        if !now.asks(Action::Break) {
            self.contract.rest();
        }
        self.wake.rest(|topic| wants(now, topic));
    }
}

/// Whether handlers for this have something to do.
fn wants(view: &View, topic: Topic) -> bool {
    topic.actions().iter().any(|&action| view.asks(action))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulkit_protect_server::Handlers as Taken;
    use soulkit_protect_server::handler;
    use soulplots_core::grid::Grid;
    use soulplots_core::set::Plots;
    use soulplots_core::view::{Area, WorldKey};

    use super::*;
    use crate::plugin::SoulPlots;

    #[test]
    fn handlers_wake_with_the_first_area_in_a_loaded_world() {
        let mut list = Vec::new();
        handler::add_all::<SoulPlots, Topic>(&mut Taken::listing(&mut list)).unwrap();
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
        // Only what the setting `strict.pushing-vehicles` asks for.
        assert_eq!(resting(&view), [Topic::Push]);
        let area = view.area_mut(area).unwrap();
        Arc::make_mut(&mut area.rules).strict.pushing_vehicles = true;
        assert_eq!(resting(&view), []);
        view.unload(key.index);
        assert_eq!(resting(&view).len(), list.len());
    }
}
