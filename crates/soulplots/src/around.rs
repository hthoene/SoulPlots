//! The server as the commands see it.

use std::fmt;
use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulkit_server::sdk::{self, Key, OfflinePlayer, Owner, Player, Uuid, World, scheduler};
use soulkit_server::{Reply, worlds};
use soulplots_commands::{BiomeAnswer, Edit, Saved, Server};
use soulplots_core::flag::StateTable;
use soulplots_core::view::WorldKey;

use crate::areas::Areas;
use crate::generator::Grounds;
use crate::nodes;
use crate::rights::key;

/// Everything commands ask for.
#[derive(Clone)]
pub struct Around {
    pub areas: Areas,
    /// The ground of plot worlds, as soon as it is read.
    pub grounds: Arc<OnceLock<Arc<Grounds>>>,
    /// Whether operators have all permissions by themselves.
    pub op_permissions: bool,
}

impl fmt::Debug for Around {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Around")
            .field("areas", &self.areas)
            .finish_non_exhaustive()
    }
}

impl Server for Around {
    fn change(&self, edit: Edit<'_>) -> Result<(), Message> {
        self.areas.change(edit)
    }

    fn saved(&self, then: Saved) {
        self.areas.saved(then);
    }

    fn world(&self, id: &str) -> Option<WorldKey> {
        worlds::find(id).map(|world| key(world.0))
    }

    fn position(&self, player: u128) -> Option<(WorldKey, BlockPos)> {
        let at = Player::new(Uuid::from_u128(player)).position().ok()?;
        Some((key(at.world), worlds::block(at.pos)))
    }

    fn last_seen(&self, player: u128) -> Option<i64> {
        let times = OfflinePlayer::of(Uuid::from_u128(player)).play_times();
        let seen = times.ok().flatten()?.last_seen;
        (seen > 0).then_some(seen)
    }

    fn may(&self, player: u128, node: &str) -> bool {
        nodes::may(player, node)
    }

    fn know(&self, node: &str) {
        if !self.op_permissions {
            nodes::know(node);
        }
    }

    fn states(&self) -> Option<Arc<StateTable>> {
        self.grounds.get()?.states()
    }

    fn has_item(&self, name: &str) -> bool {
        let name = if name.contains(':') {
            name.to_owned()
        } else {
            format!("minecraft:{name}")
        };
        let items = sdk::registry_entries("minecraft:item");
        items.is_ok_and(|items| items.contains(&name))
    }

    fn now_ms(&self) -> i64 {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let since = since.unwrap_or_default().as_millis();
        i64::try_from(since).unwrap_or(i64::MAX)
    }
}

/// Answers with the biome of a block, if its chunk is loaded anyway.
pub fn tell_biome(world: &str, at: BlockPos, answer: BiomeAnswer, reply: Reply) -> sdk::Result<()> {
    let Ok(world) = World::find(world) else {
        reply.send(answer(None));
        return Ok(());
    };
    let at = worlds::sdk_block(at);
    scheduler::run_on(Owner::of_block(world.0, at), 0, move |ctx| {
        let world = ctx.world(world.0);
        let is_loaded = world.is_chunk_loaded(at.x >> 4, at.z >> 4).unwrap_or(false);
        let biome = is_loaded.then(|| world.biome(at).and_then(Key::name));
        reply.send(answer(biome.and_then(Result::ok)));
        Ok(())
    })?;
    Ok(())
}
