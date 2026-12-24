//! The forcefield: strangers near somebody who belongs to a plot are pushed away.

use soulkit_server::sdk::abi::players::position_flag;
use soulkit_server::sdk::event::PlayersMovedEvent;
use soulkit_server::sdk::{Owner, Player, Uuid, Vec3, debug, scheduler};
use soulkit_server::worlds;
use soulplots_core::decide::Pass;
use soulplots_core::visit::{self, At, Side};

use super::Visits;
use crate::nodes;
use crate::rights::key;

/// Blocks per tick upwards, so that the ground does not hold anybody.
const LIFT: f64 = 0.2;

/// Looks around everybody who has moved in a plot with a forcefield.
pub(super) fn push(visits: &Visits, event: &PlayersMovedEvent<'_>) {
    let (view, settings) = (visits.view(), visits.files.settings());
    let world = key(event.world());
    let side = |player: Uuid, pos: Vec3| {
        let block = worlds::block(pos);
        visit::side(&view, At { world, block }, player.to_u128())
    };
    // Asked for only once somebody is in such a plot.
    let mut everybody = None;
    for one in event.moves() {
        let Some((here, own)) = side(one.player, one.to) else {
            continue;
        };
        let everybody = everybody.get_or_insert_with(|| Player::positions().unwrap_or_default());
        let is_there =
            |flags| flags & position_flag::SPECTATOR == 0 && flags & position_flag::ALIVE != 0;
        for other in everybody.iter().filter(|other| is_there(other.flags)) {
            if key(other.world) != world || other.player.to_u128() == one.player.to_u128() {
                continue;
            }
            let theirs = side(other.player, other.pos);
            if theirs.is_none_or(|(there, side)| there != here || side == own) {
                continue;
            }
            let (from, to, stranger) = match own {
                Side::Pushes => (one.to, other.pos, other.player),
                Side::IsPushed => (other.pos, one.to, one.player),
            };
            let [from, to] = [from, to].map(|at| [at.x, at.y, at.z]);
            if let Some(way) = visit::push(from, to, settings.forcefield.radius)
                && !nodes::may(stranger.to_u128(), Pass::Forcefield.node())
            {
                throw(
                    stranger,
                    way.map(|part| part * settings.forcefield.strength),
                );
            }
        }
    }
}

fn throw(player: Uuid, [x, z]: [f64; 2]) {
    let thrown = scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        ctx.entity(player).set_velocity(Vec3 { x, y: LIFT, z })
    });
    if let Err(error) = thrown {
        debug!("nobody is pushed: {error}");
    }
}
