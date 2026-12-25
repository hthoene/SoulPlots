//! Explosions of what has come from another plot.
//!
//! The shared protection keeps an explosion inside the plot where it happens. But burning TNT flies,
//! so does what a wither or a ghast shoots, and a lit creeper can be brought.

use soulkit_protect::{Action, Being, Blast, Case, Subject, What};
use soulkit_protect_server::{Protects as _, behind, refuse};
use soulkit_server::sdk::event::{EntityExplode, Event as _, ExplodeEvent};
use soulkit_server::sdk::{Ctx, Result, Uuid};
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
        if blast == Blast::Creeper && is_smuggled(plugin, ctx, event, (source, kind)) {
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

fn is_smuggled(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    event: &ExplodeEvent<'_>,
    (creeper, kind): (Uuid, u32),
) -> bool {
    let world = event.world();
    let who @ Subject::Player(_) = behind::being(plugin, ctx, world, creeper) else {
        return false;
    };
    let being = Being::new(&plugin.kept().catalog(), kind, creeper.to_u128());
    let mut case = Case::new(Action::LightCreeper, What::Being(being));
    let places = [worlds::block(event.center())];
    refuse::check(plugin, world, &mut case, &places, || who).is_some()
}
