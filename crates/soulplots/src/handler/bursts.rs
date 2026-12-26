//! Explosions of what has come from another plot.
//!
//! The shared protection keeps an explosion inside the plot where it happens. But burning TNT flies,
//! so does what a wither or a ghast shoots, and a lit creeper can be brought.

use soulkit_protect::{Action, Being, Blast, Case, Subject, What};
use soulkit_protect_server::{Protects as _, refuse};
use soulkit_server::sdk::abi::entities::prop;
use soulkit_server::sdk::event::{EntityExplode, Event as _, ExplodeEvent};
use soulkit_server::sdk::{Ctx, Result, Uuid, Value};
use soulkit_server::worlds;

use super::{Handlers, Topic};
use crate::plugin::SoulPlots;
use crate::rights::key;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<EntityExplode>(Topic::Burst, explode)
}

/// It breaks and hurts nothing, whoever has lit it. Mobs belong to the plot they are in, but a
/// creeper somebody has lit explodes only where they may light one.
fn explode(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut ExplodeEvent<'_>) {
    let source = event.source();
    if source.is_nil() {
        return;
    }
    let being = ctx.entity(source);
    let Ok(kind) = being.kind() else {
        return;
    };
    let kind = kind.raw();
    let catalog = plugin.rights.kept.catalog();
    let (is_alive, blast) = (catalog.harm(kind).is_alive(), catalog.blast(kind));
    drop(catalog);
    if is_alive {
        if blast == Blast::Creeper
            && let Ok(Value::Uuid(player)) = being.get(prop::CREEPER_IGNITER)
            && !player.is_nil()
            && !may_light(plugin, event, (source, kind), player)
        {
            event.cancel();
        }
        return;
    }
    let Ok(Some(origin)) = being.origin() else {
        return;
    };
    let [from, to] = [origin, event.center()].map(worlds::block);
    let view = plugin.rights.state.read();
    if view.is_apart(key(event.world()), from, to) {
        event.cancel();
    }
}

/// Whether this player may light a creeper where it explodes.
fn may_light(
    plugin: &SoulPlots,
    event: &ExplodeEvent<'_>,
    (creeper, kind): (Uuid, u32),
    player: Uuid,
) -> bool {
    let being = Being::new(&plugin.kept().catalog(), kind, creeper.to_u128());
    let mut case = Case::new(Action::LightCreeper, What::Being(being));
    let places = [worlds::block(event.center())];
    let who = || Subject::Player(player.to_u128());
    refuse::check(plugin, event.world(), &mut case, &places, who).is_none()
}
