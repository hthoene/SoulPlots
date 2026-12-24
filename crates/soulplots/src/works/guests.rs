//! Players where a work runs. They stay, but nothing they hold open may outlast the ground.

use souledit_core::common::state::{Fact, StateId};
use souledit_world::Tables;
use soulkit::pos::BlockPos;
use soulkit_server::sdk::{Ctx, Location, Player, Result, Vec3, WorldHandle};
use soulkit_server::worlds;
use soulplots_core::grid::{Grid, Plan};
use soulplots_core::work::{Place, Work};

use super::roads;
use crate::rights::key;

/// How far from its container a player can have a menu open, rounded up.
const ARM: i32 = 10;

/// The parts of the world a work changes.
pub fn plans(work: &Work, place: &Place, grid: &Grid) -> Vec<Plan> {
    match roads::part(work) {
        Some(part) => vec![*part],
        None if work.order.locks() => {
            let lots = place.lots.iter();
            lots.map(|&(id, _)| grid.whole_cell(id)).collect()
        }
        None => Vec::new(),
    }
}

/// The players within `far` blocks of some parts of a world.
fn near(parts: &[Plan], world: WorldHandle, far: i32) -> Result<Vec<Player>> {
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    let mut players = Player::positions()?;
    players.retain(|player| {
        let at = worlds::block(player.pos);
        let is_near = |low: i32, high: i32, at: i32| {
            (low.saturating_sub(far)..=high.saturating_add(far)).contains(&at)
        };
        let is_in = |plan: &Plan| {
            is_near(plan.min[0], plan.max[0], at.x) && is_near(plan.min[1], plan.max[1], at.z)
        };
        key(player.world) == key(world) && parts.iter().any(is_in)
    });
    Ok(players
        .iter()
        .map(|player| Player::new(player.player))
        .collect())
}

/// Closes the menus of all who could have a container there open. On the owner of the world.
pub fn close_menus(ctx: &Ctx<'_>, parts: &[Plan], world: WorldHandle) -> Result<()> {
    for player in near(parts, world, ARM)? {
        // Somebody who has left meanwhile has none open.
        let _ = ctx.player(player.uuid()).close_menu();
    }
    Ok(())
}

/// Lifts whoever stands in blocks up to the first place with room. On the owner of the world.
pub fn lift(ctx: &Ctx<'_>, parts: &[Plan], world: WorldHandle, tables: &Tables) -> Result<()> {
    let solid = tables.states.with_fact(Fact::Solid);
    let place = ctx.world(world);
    let is_free = |at: BlockPos| {
        let state = place.block(worlds::sdk_block(at)).ok();
        // Above the world there is room.
        state.is_none_or(|state| StateId::new(state.0).is_none_or(|state| !solid.contains(state)))
    };
    for player in near(parts, world, 0)? {
        let Ok(at) = ctx.entity(player.uuid()).location() else {
            continue;
        };
        let feet = worlds::block(at.pos);
        let has_room =
            |y: i32| is_free(feet.offset([0, y, 0])) && is_free(feet.offset([0, y + 1, 0]));
        if has_room(0) {
            continue;
        }
        if let Some(up) = (1..=4096).find(|&up| has_room(up)) {
            let pos = Vec3 {
                y: f64::from(feet.y + up),
                ..at.pos
            };
            player.move_to(&Location { pos, ..at })?;
        }
    }
    Ok(())
}
