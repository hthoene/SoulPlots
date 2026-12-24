//! The borders of the worlds. Only the tick of a world can ask for its border, and commands run in
//! any, so the borders are remembered and follow the server.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulkit_server::sdk::abi::worlds::BorderInfo;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, Owner, World, WorldHandle, scheduler};
use soulplots_core::grid::Plan;
use soulplots_core::view::WorldKey;

use crate::plugin::SoulPlots;
use crate::rights::key;

/// The blocks inside the border of each loaded world. Copies share them.
#[derive(Clone, Debug, Default)]
pub struct Borders(Arc<Mutex<HashMap<WorldKey, Plan>>>);

impl Borders {
    /// Has them follow the server. Belongs into `load`.
    pub fn follow(load: &mut Load<SoulPlots, Concurrent>) -> Result<()> {
        load.on::<event::BorderSizeChange>()
            .priority(Priority::MONITOR)
            .ignore_cancelled()
            .handle(|plugin, _, event| plugin.borders.read_soon(event.world()))?;
        load.on::<event::BorderSizeFinish>()
            .priority(Priority::MONITOR)
            .handle(|plugin, _, event| plugin.borders.read_soon(event.world()))?;
        load.on::<event::BorderCenterChange>()
            .priority(Priority::MONITOR)
            .ignore_cancelled()
            .handle(|plugin, _, event| plugin.borders.read_soon(event.world()))?;
        Ok(())
    }

    /// Reads those of all worlds that are loaded. Belongs into `enable`.
    pub fn enable(&self) -> Result<()> {
        World::all()?
            .into_iter()
            .try_for_each(|world| self.read_soon(world.0))
    }

    /// `None` in the moment before it is known.
    pub fn get(&self, world: WorldKey) -> Option<Plan> {
        self.all().get(&world).copied()
    }

    /// Reads one in the next tick of its world, when a change that was only announced has happened.
    pub fn read_soon(&self, world: WorldHandle) -> Result<()> {
        let borders = self.clone();
        scheduler::run_on(Owner::World(world), 1, move |ctx| {
            let border = ctx.world(world).border()?;
            borders.all().insert(key(world), inside(&border));
            Ok(())
        })?;
        Ok(())
    }

    /// Forgets one.
    pub fn unloaded(&self, world: WorldHandle) {
        self.all().remove(&key(world));
    }

    fn all(&self) -> MutexGuard<'_, HashMap<WorldKey, Plan>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The whole blocks inside. While a border moves, the smaller one counts: what is claimed has to
/// be inside afterwards, too.
fn inside(border: &BorderInfo) -> Plan {
    let half = border.diameter.min(border.target) / 2.0;
    let center = [border.center_x, border.center_z];
    #[allow(clippy::cast_possible_truncation, reason = "worlds end before that")]
    Plan {
        min: center.map(|center| (center - half).ceil() as i32),
        max: center.map(|center| (center + half).floor() as i32 - 1),
    }
}
