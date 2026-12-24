//! Explosions of what has come from another plot.
//!
//! The shared protection keeps an explosion inside the plot where it happens. But burning TNT flies,
//! and so does what a wither or a ghast shoots.

use soulkit_server::sdk::event::{EntityExplode, Event as _, ExplodeEvent};
use soulkit_server::sdk::{Ctx, Result};
use soulkit_server::worlds;

use super::{Handlers, Topic};
use crate::plugin::SoulPlots;
use crate::rights::key;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<EntityExplode>(Topic::Burst, explode)
}

/// It breaks and hurts nothing, whoever has lit it. Mobs belong to the plot they are in.
fn explode(plugin: &SoulPlots, ctx: &Ctx<'_>, event: &mut ExplodeEvent<'_>) {
    let source = event.source();
    if source.is_nil() {
        return;
    }
    let being = ctx.entity(source);
    let Ok(kind) = being.kind() else {
        return;
    };
    if plugin.rights.kept.catalog().harm(kind.raw()).is_alive() {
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
