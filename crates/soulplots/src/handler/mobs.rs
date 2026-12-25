//! Mobs that would walk out of their plot, and portals that fire lights.

use soulkit::pos::BlockPos;
use soulkit_server::sdk::abi::events::{gameplay_action, portal_kind};
use soulkit_server::sdk::event::{
    ActionEvent, EntityPathfind, Event as _, PortalCreate, PortalCreateEvent, SlimePathfind,
};
use soulkit_server::sdk::{Ctx, Location, Result};
use soulkit_server::worlds;
use soulplots_core::view::View;

use super::{Handlers, Topic};
use crate::plugin::SoulPlots;
use crate::rights::key;

/// So many blocks before the edge of its plot a slime turns back. It gets that far with a jump.
const JUMP: f64 = 4.0;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<EntityPathfind>(Topic::Paths, walk)?;
    handlers.add::<SlimePathfind>(Topic::Paths, hop)?;
    handlers.add::<PortalCreate>(Topic::Portal, light)
}

/// A mob plans no way to a block outside of its plot. Without a way it stays.
fn walk(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut ActionEvent<'_>) {
    let Ok(at) = ctx.entity(event.entity()).location() else {
        return;
    };
    let to = event.pos();
    let view = plugin.rights.state.read();
    if view.acting.keeps_mobs && leaves(&view, &at, BlockPos::new(to.x, to.y, to.z)) {
        event.cancel();
    }
}

/// Slimes plan no ways, they jump where they look.
fn hop(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut ActionEvent<'_>) {
    let action = event.action();
    if action == gameplay_action::SLIME_SWIM {
        return;
    }
    let Ok(at) = ctx.entity(event.entity()).location() else {
        return;
    };
    let view = plugin.rights.state.get();
    if !view.acting.keeps_mobs {
        return;
    }
    let is_out = |yaw: f64| leaves(&view, &at, ahead(&at, yaw));
    match action {
        gameplay_action::SLIME_TARGET => {
            let target = ctx.entity(event.other()).location();
            if target.is_ok_and(|target| leaves(&view, &at, worlds::block(target.pos))) {
                event.cancel();
            }
        }
        gameplay_action::SLIME_CHANGE_DIRECTION => {
            let yaw = event.amount();
            let turns = [0.0, 180.0, 90.0, 270.0].map(|turn| yaw + turn);
            if let Some(inside) = turns.into_iter().find(|&yaw| !is_out(yaw)) {
                event.set_amount(inside);
            }
        }
        _ if is_out(at.yaw.into()) => event.cancel(),
        _ => {}
    }
}

fn leaves(view: &View, at: &Location, to: BlockPos) -> bool {
    view.leaves(key(at.world), worlds::block(at.pos), to)
}

/// The block a jump in this direction may reach.
fn ahead(at: &Location, yaw: f64) -> BlockPos {
    let (sin, cos) = yaw.to_radians().sin_cos();
    let mut to = at.pos;
    to.x -= JUMP * sin;
    to.z += JUMP * cos;
    worlds::block(to)
}

/// Those of travellers belong to the shared protection, and the way out of the End to nobody. Who lit
/// the fire has been asked for it.
fn light(plugin: &SoulPlots, _: &Ctx<'_>, event: &mut PortalCreateEvent<'_>) {
    if !event.entity().is_nil() || event.kind() != portal_kind::NETHER {
        return;
    }
    let blocks = event
        .blocks()
        .iter()
        .map(|at| BlockPos::new(at.x, at.y, at.z));
    let blocks: Vec<_> = blocks.collect();
    let view = plugin.rights.state.read();
    if !view.may_hold_portal(key(event.world()), &blocks) {
        event.cancel();
    }
}
