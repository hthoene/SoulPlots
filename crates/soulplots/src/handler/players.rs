//! What happens to players, and what they do to others.

use soulkit_protect::catalog::{Harm, Kind};
use soulkit_protect::{Action, Being, Case, Subject, What};
use soulkit_protect_server::{Protects as _, refuse};
use soulkit_server::sdk::event::{
    EntityDamage, EntityDamageEvent, Event as _, InteractEntityEvent, PlayerAttackEntity,
    PlayerDeath, PlayerInteractEntity,
};
use soulkit_server::sdk::{Ctx, Result};
use soulkit_server::worlds;
use soulplots_core::flag;

use super::{Handlers, Topic};
use crate::plugin::SoulPlots;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<EntityDamage>(Topic::Invincible, hurt)?;
    handlers.add::<PlayerDeath>(Topic::KeepInventory, |plugin, ctx, event| {
        let at = ctx.entity(event.player()).location();
        if at.is_ok_and(|at| plugin.is_on(&at, flag::KEEP_INVENTORY) == Some(true)) {
            event.set_keep_inventory(true);
        }
    })?;
    handlers.add::<PlayerInteractEntity>(Topic::ClickPlayer, click)?;
    handlers.add::<PlayerAttackEntity>(Topic::HitInteraction, hit)
}

fn hurt(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut EntityDamageEvent<'_>) {
    let player = event.entity();
    if !plugin.kept().players.is_online(player.to_u128()) {
        return;
    }
    let (numbers, damage) = (&plugin.memory.numbers, Some(event.damage_type()));
    if damage == numbers.void || damage == numbers.kill {
        return;
    }
    let at = ctx.entity(player).location();
    if at.is_ok_and(|at| plugin.is_on(&at, flag::INVINCIBLE) == Some(true)) {
        event.cancel();
    }
}

/// Clicking a player does nothing by itself, so nobody is told that it was refused.
fn click(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut InteractEntityEvent<'_>) {
    let other = event.entity();
    if !plugin.kept().players.is_online(other.to_u128()) {
        return;
    }
    let being = ctx.entity(other);
    let (Ok(number), Ok(at)) = (being.kind(), being.location()) else {
        return;
    };
    let being = Being::new(&plugin.kept().catalog(), number.raw(), other.to_u128());
    if being.harm != Harm::Player {
        return;
    }
    let mut case = Case::new(Action::UseBeing, What::Being(being));
    let who = || Subject::Player(event.player().to_u128());
    let places = [worlds::block(at.pos)];
    if refuse::check(plugin, at.world, &mut case, &places, who).is_some() {
        event.cancel();
    }
}

/// An interaction entity feels a hit without being hurt. It counts like hitting a being that has no
/// flag of its own, such as a villager.
fn hit(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut InteractEntityEvent<'_>) {
    let (id, player) = (event.entity(), event.player());
    let being = ctx.entity(id);
    let Ok(number) = being.kind() else { return };
    let kind = plugin.kept().catalog().kind(number.raw());
    if kind != Kind::Interaction {
        return;
    }
    let Ok(at) = being.location() else { return };
    let being = Being::new(&plugin.kept().catalog(), number.raw(), id.to_u128());
    let case = Case::new(Action::HurtVillager, What::Being(being));
    let places = [worlds::block(at.pos)];
    refuse::player(plugin, ctx, event, at.world, case, &places, player);
}
