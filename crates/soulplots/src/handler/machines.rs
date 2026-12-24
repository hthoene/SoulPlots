//! Redstone, updates of blocks and beacons.

use std::time::Duration;

use soulkit::pos::BlockPos;
use soulkit_server::sdk::event::{
    BeaconApplyEffect, BeaconApplyEvent, BlockPhysics, BlockRedstone, Event as _, PhysicsEvent,
    RedstoneEvent,
};
use soulkit_server::sdk::{self, Ctx, Player, Result, Uuid};
use soulkit_server::worlds;
use soulplots_core::flag;
use soulplots_core::view::{Here, View};

use super::{Handlers, Topic, here};
use crate::plugin::SoulPlots;
use crate::rights::key;

/// So long an answer to who is on a plot counts.
const VISITED: Duration = Duration::from_secs(1);

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<BlockRedstone>(Topic::Redstone, power)?;
    handlers.add::<BlockPhysics>(Topic::Physics, update)?;
    handlers.add::<BeaconApplyEffect>(Topic::Beacon, shine)
}

const fn block(at: sdk::BlockPos) -> BlockPos {
    BlockPos::new(at.x, at.y, at.z)
}

/// Pistons that need no power are stopped by the rule for pushing.
fn power(plugin: &SoulPlots, _: &Ctx<'_>, event: &mut RedstoneEvent<'_>) {
    if event.new_power() == 0 {
        return;
    }
    let view = plugin.rights.state.get();
    let Some(here) = view.here(key(event.world()), block(event.pos())) else {
        return;
    };
    let players = &plugin.rights.kept.players;
    let online = |player| players.is_online(player);
    if !view.has_power(here, &online, || is_visited(plugin, &view, here)) {
        event.set_new_power(0);
    }
}

/// Whether a player is on the plot, as found out within the last second.
fn is_visited(plugin: &SoulPlots, view: &View, there: Here) -> bool {
    let visited = &plugin.memory.visited;
    visited.get(there, VISITED).unwrap_or_else(|| {
        let players = plugin.rights.kept.players.all();
        let is_there = players.into_iter().any(|player| {
            let at = Player::new(Uuid::from_u128(player)).position();
            at.is_ok_and(|at| view.here(key(at.world), worlds::block(at.pos)) == Some(there))
        });
        visited.put(there, is_there);
        is_there
    })
}

fn update(plugin: &SoulPlots, _: &Ctx<'_>, event: &mut PhysicsEvent<'_>) {
    let view = plugin.rights.state.read();
    let here = view.here(key(event.world()), block(event.pos()));
    if here.is_some_and(|here| view.acting.is_still() || view.is_on(here, flag::DISABLE_PHYSICS)) {
        event.cancel();
    }
}

/// A beacon acts where both itself and the player are in a plot that has them on.
fn shine(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut BeaconApplyEvent<'_>) {
    let Ok(at) = ctx.entity(event.player()).location() else {
        return;
    };
    let view = plugin.rights.state.read();
    let beacon = view.here(key(event.world()), block(event.pos()));
    let player = here(&view, &at);
    let is_off =
        |place: Option<Here>| place.is_some_and(|here| !view.is_on(here, flag::BEACON_EFFECTS));
    let is_over = view.acting.keeps_beacons && beacon != player;
    if is_over || is_off(beacon) || is_off(player) {
        event.cancel();
    }
}
