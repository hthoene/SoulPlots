//! Which handlers the areas need.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, Once, OnceLock, PoisonError};

use soulkit_protect::{Action, Follow};
use soulkit_protect_server::{Contract, Wake, handler, movement};
use soulkit_server::grants::Grant;
use soulplots_core::outside::Authors;
use soulplots_core::view::View;

use crate::contract::Events;
use crate::handler::Topic;
use crate::rights::{self, Rights};
use crate::untouched::Untouched;
use crate::visit::{self, Visits};

/// What the WASM build needs to hear commands.
const COMMANDS: Grant = Grant {
    name: "commands.watch",
    without: "flag.without-commands",
};

/// What it needs for ground of the landscape around plots.
const LANDSCAPES: Grant = Grant {
    name: "worldgen.areas",
    without: "setup.without-landscapes",
};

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
    /// The console hears once that commands cannot be blocked.
    without_commands: Once,
    /// The same for works that need a landscape.
    without_landscapes: Once,
    events: Events,
    untouched: Untouched,
    /// The state other plugins know. It shares everything with the newest one.
    told: Mutex<View>,
    /// Which plugins have changed plots since then.
    authors: Mutex<Authors>,
}

impl Handlers {
    pub fn new(wake: Wake<Need>, rights: Rights, events: Events) -> Self {
        Self {
            wake,
            untouched: rights.untouched.clone(),
            contract: rights::contract(rights),
            visits: OnceLock::new(),
            without_commands: Once::new(),
            without_landscapes: Once::new(),
            events,
            told: Mutex::default(),
            authors: Mutex::default(),
        }
    }

    /// What tells other plugins.
    pub const fn events(&self) -> Events {
        self.events
    }

    /// Notes that a plugin has changed plots, in the step that does it.
    pub fn note(&self, plugin: &Arc<str>, before: &View, now: &mut View) {
        self.authors().note(plugin, before, now);
    }

    fn authors(&self) -> MutexGuard<'_, Authors> {
        self.authors.lock().unwrap_or_else(PoisonError::into_inner)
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
        self.untouched.follow();
        if let Some(visits) = self.visits.get() {
            movement::look(visits, now.needs().areas);
            if visit::Topic::Command.is_needed(now) && COMMANDS.is_missing() {
                let files = &visits.files;
                self.without_commands
                    .call_once(|| files.tell_missing(&COMMANDS));
            }
            let mut areas = now.loaded();
            if areas.any(|(_, area)| area.is_natural()) && LANDSCAPES.is_missing() {
                let files = &visits.files;
                self.without_landscapes
                    .call_once(|| files.tell_missing(&LANDSCAPES));
            }
        }
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        let by = self.authors().take(now);
        self.events.changed(&told, now, &by);
        told.clone_from(now);
    }
}

/// Whether handlers for this have something to do.
fn wants(view: &View, need: Need) -> bool {
    match need {
        Need::Shared(topic) => topic.actions().iter().any(|&action| view.asks(action)),
        Need::Own(topic) => topic.is_needed(view),
        Need::Movement(topic) => {
            let needs = view.needs();
            // No flag gives or blocks status effects.
            topic.is_needed(needs.refuses, needs.areas, false)
        }
        Need::Visit(topic) => topic.is_needed(view),
    }
}

#[cfg(test)]
mod tests {
    use soulkit_protect_server::Handlers as Taken;
    use soulkit_protect_server::handler::Topic as Shared;
    use soulplots_core::flag::{self, Flags, Value};
    use soulplots_core::grid::{Grid, PlotId};
    use soulplots_core::plot::Plot;
    use soulplots_core::set::Plots;
    use soulplots_core::view::{Area, PerChunk, WorldKey};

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
            Topic::Burst,
            Topic::Drops,
            Topic::InstaBreak,
            Topic::Invincible,
            Topic::KeepInventory,
            Topic::Caps,
            Topic::Caps,
            Topic::Chunks,
            Topic::Chunks,
            Topic::Chunks,
            Topic::Chunks,
            Topic::Untouched,
            Topic::Untouched,
        ];
        let flags = flags.map(Need::Own).to_vec();
        // Portals have flags of their own.
        let portals = [
            Shared::LightPortal,
            Shared::LightPortal,
            Shared::EnterPortal,
        ];
        let portals = portals.map(Need::Shared).to_vec();
        let push = vec![Need::Shared(Shared::Push)];
        assert_eq!(resting(&view), [push, portals.clone(), flags].concat());
        view.acting.needs_member = true;
        view.acting.chunks = Some(PerChunk {
            most_blocks: 1,
            most_beings: 1,
            is_still: false,
        });
        view.acting.skips_untouched = true;
        let area = view.area_mut(area).unwrap();
        Arc::make_mut(&mut area.rules).strict.pushing_vehicles = true;
        let mut plot = Plot::new(PlotId::new(0, 0), 1, 0);
        plot.flags = Flags::default();
        for flag in [
            flag::DISABLE_PHYSICS,
            flag::EXPLOSION,
            flag::TILE_DROP,
            flag::INSTABREAK,
            flag::INVINCIBLE,
            flag::KEEP_INVENTORY,
        ] {
            assert!(plot.flags.set(flag, Value::Switch(true)));
        }
        assert!(plot.flags.set(flag::MISC_CAP, Value::Whole(1)));
        area.plots.insert(plot).unwrap();
        assert_eq!(resting(&view), portals);
        view.unload(key.index);
        assert_eq!(resting(&view).len(), list.len());
    }
}
