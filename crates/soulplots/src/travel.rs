//! Taking players to plots without waiting for a chunk: it is requested, and the player stays where
//! they are until it is there.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Weak};

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit::pos::BlockPos;
use soulkit_protect_server::Kept;
use soulkit_server::sdk::abi::blocks::heightmap;
use soulkit_server::sdk::{
    Ctx, Location, Owner, Player, Result, Uuid, Vec3, World, raw, scheduler,
};
use soulkit_server::{Texts, worlds};
use soulplots_commands::arrive::{Goal, Trip};

use crate::needs::Handlers;
use crate::plugin::SoulPlots;

/// Ticks between two looks at somebody who has to stand still.
const LOOK: u32 = 5;
/// Blocks one can move without having moved.
const STILL: f64 = 0.3;
/// Ticks until a player who was sent somewhere has arrived, or somebody has refused it. The way to
/// another world can take some.
const WAY: u32 = 100;
/// The number of the next trip of anybody.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// The number of a player's latest trip. Older ones end when a new one begins.
#[derive(Debug, Default)]
pub struct Latest {
    number: AtomicU64,
    /// Whether they are being taken there just now, and do not wait any more.
    is_on_its_way: AtomicBool,
}

impl Latest {
    /// Whether the player is about to be somewhere else.
    pub fn is_on_its_way(&self) -> bool {
        self.is_on_its_way.load(Ordering::Relaxed)
    }
}

/// Takes players somewhere. Copies are the same.
#[derive(Clone, Debug)]
pub struct Travel {
    pub kept: Arc<Kept<SoulPlots>>,
    pub texts: Arc<Texts>,
    /// Not kept alive from here, because they have this.
    pub handlers: Weak<Handlers>,
}

/// A trip on its way.
struct Going {
    travel: Travel,
    number: u64,
    trip: Trip,
}

impl Travel {
    /// Lets a player go. The answer comes when they are there, or something is wrong.
    pub fn go(&self, trip: Trip) -> Result<()> {
        let Some(online) = self.kept.players.get(trip.player) else {
            return Ok(());
        };
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        online.own.trip.number.store(number, Ordering::Relaxed);
        let is_going = trip.delay == 0;
        let on_its_way = &online.own.trip.is_on_its_way;
        on_its_way.store(is_going, Ordering::Relaxed);
        let going = Going {
            travel: self.clone(),
            number,
            trip,
        };
        if going.trip.delay == 0 {
            return going.start();
        }
        let from = Player::new(Uuid::from_u128(going.trip.player)).position()?;
        let ticks = going.trip.delay.saturating_mul(20);
        going.wait(from.pos, ticks)
    }
}

impl Going {
    fn is_latest(&self) -> bool {
        let online = self.travel.kept.players.get(self.trip.player);
        online.is_some_and(|online| online.own.trip.number.load(Ordering::Relaxed) == self.number)
    }

    /// Notes whether the player is being taken there just now.
    fn is_on_its_way(&self, is_going: bool) {
        if let Some(online) = self.travel.kept.players.get(self.trip.player)
            && self.is_latest()
        {
            let on_its_way = &online.own.trip.is_on_its_way;
            on_its_way.store(is_going, Ordering::Relaxed);
        }
    }

    fn tell(&self, line: Message) {
        let to = Sender::Player(self.trip.player);
        self.travel.texts.send(to, vec![line]);
    }

    fn fail(&self, key: &'static str) {
        self.is_on_its_way(false);
        self.tell(Message::new(key).tone(Tone::Error));
    }

    /// Goes after so many ticks unless the player moves.
    fn wait(self, from: Vec3, ticks: u32) -> Result<()> {
        if ticks == 0 {
            return self.start();
        }
        let uuid = Uuid::from_u128(self.trip.player);
        let step = ticks.min(LOOK);
        scheduler::run_on(Owner::of_entity(uuid), step.into(), move |ctx| {
            if !self.is_latest() {
                return Ok(());
            }
            let now = ctx.entity(uuid).location()?.pos;
            let is_still = |a: f64, b: f64| (a - b).abs() < STILL;
            if is_still(now.x, from.x) && is_still(now.y, from.y) && is_still(now.z, from.z) {
                return self.wait(from, ticks - step);
            }
            self.fail("find.moved");
            Ok(())
        })?;
        Ok(())
    }

    fn start(self) -> Result<()> {
        self.is_on_its_way(true);
        let (Goal::Column { world, .. } | Goal::Spawn { world }) = &self.trip.to;
        let Ok(world) = World::find(world) else {
            self.fail("find.no-world");
            return Ok(());
        };
        let Goal::Column { at: [x, z], .. } = self.trip.to else {
            scheduler::run_on(Owner::World(world.0), 0, move |ctx| {
                let spawn = ctx.world(world.0).spawn_point()?;
                self.leave(spawn)
            })?;
            return Ok(());
        };
        let at = worlds::block(Vec3 { x, y: 0.0, z });
        world.request_chunk(at.x >> 4, at.z >> 4, true, move |ctx| {
            if !self.is_latest() {
                return Ok(());
            }
            let Some(to) = self.place(ctx, world, at) else {
                self.fail("find.no-ground");
                return Ok(());
            };
            self.leave(to)
        })
    }

    /// The place in a column that is there now.
    fn place(&self, ctx: &Ctx<'_>, world: World, column: BlockPos) -> Option<Location> {
        let Goal::Column {
            at: [x, z],
            height,
            yaw,
            pitch,
            ..
        } = self.trip.to
        else {
            return None;
        };
        let wanted = height.map(|y| worlds::block(Vec3 { x, y, z }).y);
        let found = find_height(
            &Column {
                ctx,
                world,
                at: column,
            },
            wanted,
        )?;
        let y = height
            .filter(|_| wanted == Some(found))
            .unwrap_or_else(|| found.into());
        Some(Location {
            world: world.0,
            pos: Vec3 { x, y, z },
            yaw,
            pitch,
        })
    }

    fn leave(self, to: Location) -> Result<()> {
        let player = Player::new(Uuid::from_u128(self.trip.player));
        if player.move_to(&to).is_err() {
            self.fail("find.failed");
            return Ok(());
        }
        self.arrive(to, WAY)
    }

    /// Tells the player as soon as they are there. The server says to nobody that a handler has
    /// refused it, so no answer comes then: whoever refuses tells the player why.
    fn arrive(self, to: Location, ticks: u32) -> Result<()> {
        let Some(left) = ticks.checked_sub(1) else {
            self.is_on_its_way(false);
            return Ok(());
        };
        let uuid = Uuid::from_u128(self.trip.player);
        scheduler::run_on(Owner::of_entity(uuid), 1, move |ctx| {
            if !self.is_latest() {
                return Ok(());
            }
            let now = ctx.entity(uuid).location()?;
            // They may have fallen or gone a little further by now.
            let near = |a: f64, b: f64| (a - b).abs() < 2.0;
            let is_there = World(now.world) == World(to.world)
                && near(now.pos.x, to.pos.x)
                && near(now.pos.y, to.pos.y)
                && near(now.pos.z, to.pos.z);
            if is_there {
                self.is_on_its_way(false);
                if let Some(handlers) = self.travel.handlers.upgrade() {
                    handlers.look_at(self.trip.player);
                }
                self.tell(self.trip.line.clone());
                return Ok(());
            }
            self.arrive(to, left)
        })?;
        Ok(())
    }
}

/// What is asked of a column.
trait Heights {
    /// The lowest and the highest block there can be.
    fn limits(&self) -> Option<[i32; 2]>;
    /// The first height above the highest block or fluid.
    fn top(&self) -> Option<i32>;
    /// Whether there is nothing at a height that one would stand in, burn in, or lie under.
    fn is_free(&self, y: i32) -> bool;
}

/// The height for somebody's feet: the wanted one if there is room and something below, or else the
/// nearest one to stand on. Without a wanted one, on top. `None` over the void.
fn find_height(column: &impl Heights, wanted: Option<i32>) -> Option<i32> {
    let [low, high] = column.limits()?;
    let top = column.top().filter(|&top| top > low)?;
    let has_room = |y: i32| column.is_free(y) && column.is_free(y + 1);
    if let Some(wanted) = wanted
        && wanted > low
        && has_room(wanted)
        // It may hang in the air, for those who fly, but not over the void.
        && (wanted >= top || (low..wanted).any(|y| !column.is_free(y)))
    {
        return Some(wanted);
    }
    let from = wanted.unwrap_or(top).clamp(low + 1, high + 1);
    let is_safe =
        |y: &i32| (low + 1..=high + 1).contains(y) && has_room(*y) && !column.is_free(*y - 1);
    let all = (0..=high - low + 1).flat_map(|away| [from + away, from - away]);
    all.into_iter().find(is_safe)
}

struct Column<'a> {
    ctx: &'a Ctx<'a>,
    world: World,
    at: BlockPos,
}

impl Heights for Column<'_> {
    fn limits(&self) -> Option<[i32; 2]> {
        let mut limits = None;
        let read = self.world.info(|about| {
            let height = i32::try_from(about.height).unwrap_or(i32::MAX);
            limits = Some([about.min_y, about.min_y.saturating_add(height - 1)]);
        });
        read.ok().and(limits)
    }

    fn top(&self) -> Option<i32> {
        let mut heights = [i32::MIN; 256];
        let (x, z) = (self.at.x >> 4, self.at.z >> 4);
        let which = heightmap::MOTION_BLOCKING;
        raw::blocks::heights(self.ctx, self.world.0, x, z, which, &mut heights).ok()?;
        let at = (self.at.z & 15) * 16 + (self.at.x & 15);
        heights.get(usize::try_from(at).ok()?).copied()
    }

    fn is_free(&self, y: i32) -> bool {
        let pos = worlds::sdk_block(BlockPos::new(self.at.x, y, self.at.z));
        let Ok(state) = self.ctx.world(self.world.0).block(pos) else {
            // Above and below the world there is nothing.
            return true;
        };
        let mut is_free = true;
        let shape = raw::blocks::state_shape(state.0, pos, &mut |_| is_free = false);
        let text = raw::blocks::state_text(state.0).unwrap_or_default();
        let is_bad = |bad: &&str| text.starts_with(*bad);
        let is_dangerous = ["minecraft:lava", "minecraft:fire", "minecraft:soul_fire"]
            .iter()
            .any(is_bad);
        shape.is_ok() && is_free && !is_dangerous
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Heights 0 to 19; what is not blank is a block.
    struct Drawn(&'static str);

    impl Heights for Drawn {
        fn limits(&self) -> Option<[i32; 2]> {
            Some([0, 19])
        }
        fn top(&self) -> Option<i32> {
            let filled = self.0.trim_end().len();
            Some(i32::try_from(filled).unwrap())
        }
        fn is_free(&self, y: i32) -> bool {
            let at = usize::try_from(y).ok();
            at.and_then(|at| self.0.as_bytes().get(at))
                .is_none_or(|&block| block == b' ')
        }
    }

    #[test]
    fn one_arrives_where_one_can_stand() {
        for (blocks, wanted, found) in [
            ("####", None, Some(4)),
            ("####", Some(4), Some(4)),
            // Inside of blocks, over the ground, and in a room too low.
            ("########", Some(5), Some(8)),
            ("####", Some(9), Some(9)),
            ("#### ####", Some(4), Some(9)),
            ("####  ###", Some(3), Some(4)),
            ("####  ########", Some(12), Some(14)),
            // Up to the highest block, and nothing at all.
            ("####################", None, Some(20)),
            ("", Some(5), None),
            ("", None, None),
        ] {
            assert_eq!(
                find_height(&Drawn(blocks), wanted),
                found,
                "{blocks} {wanted:?}"
            );
        }
    }
}
