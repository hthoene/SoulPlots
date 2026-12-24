//! Shooting and throwing, asked where the player stands and before the item is used up. What is hit
//! is asked again there.

use std::time::Duration;

use soulkit::pos::BlockPos;
use soulkit_protect::{Action, Case, Subject, What};
use soulkit_protect_server::{Answers as _, Protects as _, Refusal, refuse};
use soulkit_server::sdk::event::{EntityShootBow, Event, PlayerLaunchProjectile};
use soulkit_server::sdk::{Ctx, Result, Uuid};
use soulkit_server::worlds;
use soulplots_core::decide::Why;
use soulplots_core::rule::Deed;

use super::{Handlers, Topic, caps};
use crate::nodes;
use crate::plugin::SoulPlots;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<PlayerLaunchProjectile>(Topic::Throw, |plugin, ctx, event| {
        let kind = event.projectile();
        // It shows the way and hits nothing.
        if Some(kind) != plugin.memory.numbers.eye_of_ender {
            throw(plugin, ctx, event, event.player(), (Uuid::NIL, kind));
        }
    })?;
    handlers.add::<EntityShootBow>(Topic::Throw, |plugin, ctx, event| {
        let new = (event.projectile(), event.projectile_kind());
        throw(plugin, ctx, event, event.shooter(), new);
    })
}

fn throw<'e>(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    event: &mut impl Event<'e>,
    shooter: Uuid,
    (new, kind): (Uuid, u32),
) {
    let player = shooter.to_u128();
    if !plugin.kept().players.is_online(player) {
        return;
    }
    let Ok(at) = ctx.entity(shooter).location() else {
        return;
    };
    let is_wind_charge = Some(kind) == plugin.memory.numbers.wind_charge;
    let place = worlds::block(at.pos);
    let ask = |ground: &soulplots_core::decide::Protection<'_>| {
        ground.throws(player, is_wind_charge, place)
    };
    let refused = plugin.rights.ground(at.world, ask);
    let why = refused.and_then(|answer| answer.err().filter(|why| !may_all_the_same(player, *why)));
    let new = (new, plugin.kept().catalog().harm(kind));
    let why = why.or_else(|| caps::full(plugin, ctx, (at.world, place), new, Duration::ZERO));
    if let Some(why) = why {
        event.cancel();
        tell(plugin, ctx, (at.world, place), player, why);
    }
}

fn may_all_the_same(player: u128, why: Why) -> bool {
    why.pass(Some(Deed::Projectile)).is_some_and(|pass| {
        let others = pass.for_players();
        nodes::may(player, pass.node()) || others.is_some_and(|node| nodes::may(player, node))
    })
}

fn tell(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    (world, at): (soulkit_server::sdk::WorldHandle, BlockPos),
    player: u128,
    why: Why,
) {
    let mut case = Case::new(Action::BurstWind, What::Nothing);
    case.subject = Subject::Player(player);
    let refusal = Refusal {
        world,
        case: &case,
        places: &[at],
        why,
    };
    refuse::report(plugin, ctx, &refusal);
}
