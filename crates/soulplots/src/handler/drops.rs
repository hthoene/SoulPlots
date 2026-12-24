//! What breaking a block brings.

use soulkit::pos::BlockPos;
use soulkit_server::sdk::Result;
use soulkit_server::sdk::event::{BlockDamage, BlockDrop, Event as _};
use soulplots_core::flag;

use super::{Handlers, Topic};
use crate::rights::key;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<BlockDrop>(Topic::Drops, |plugin, _, event| {
        let at = event.pos();
        let view = plugin.rights.state.read();
        let here = view.here(key(event.world()), BlockPos::new(at.x, at.y, at.z));
        if here.is_some_and(|here| !view.is_on(here, flag::TILE_DROP)) {
            event.cancel();
        }
    })?;
    // Whether the player may break it is asked right afterwards.
    handlers.add::<BlockDamage>(Topic::InstaBreak, |plugin, _, event| {
        let at = event.pos();
        let view = plugin.rights.state.read();
        let here = view.here(key(event.world()), BlockPos::new(at.x, at.y, at.z));
        if here.is_some_and(|here| view.is_on(here, flag::INSTABREAK)) {
            event.set_insta_break(true);
        }
    })
}
