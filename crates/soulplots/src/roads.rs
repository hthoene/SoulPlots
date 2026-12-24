//! Keeps roads clean: mobs, items and vehicles that the settings name go. Looked at is what is near
//! players, every few ticks; without such a setting there is no task at all.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use soulkit_protect::catalog::Harm;
use soulkit_server::sdk::abi::Aabb;
use soulkit_server::sdk::abi::entities::EntityInfo;
use soulkit_server::sdk::scheduler::TaskId;
use soulkit_server::sdk::{
    Ctx, ErrorCode, Key, Owner, Player, Result, Uuid, Vec3, WorldHandle, error, scheduler,
};
use soulkit_server::worlds;
use soulplots_core::set::Place;
use soulplots_core::view::{Litter, Spares, Thing, View, WorldKey};

use crate::rights::{Rights, key};

/// The side of the squares that are looked at, in blocks.
const TILE: i32 = 128;
/// Where the game can have beings at all.
const HEIGHT: [f64; 2] = [-1024.0, 1024.0];

/// See the module. Copies share it.
#[derive(Clone)]
pub struct Roads(Arc<Inner>);

struct Inner {
    rights: Rights,
    /// With the ticks between two looks.
    tasks: Mutex<HashMap<WorldKey, (TaskId, u64)>>,
}

impl fmt::Debug for Roads {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Roads").finish_non_exhaustive()
    }
}

impl Roads {
    pub fn new(rights: Rights) -> Self {
        Self(Arc::new(Inner {
            rights,
            tasks: Mutex::default(),
        }))
    }

    /// Settings or loaded worlds are others now.
    pub fn follow(&self) {
        let view = self.0.rights.state.get();
        let wanted: HashSet<WorldKey> = if view.acting.roads.is_any() {
            view.worlds().collect()
        } else {
            HashSet::new()
        };
        let period = view.acting.roads.every_ticks.into();
        let mut tasks = self.0.tasks.lock().unwrap_or_else(PoisonError::into_inner);
        tasks.retain(|world, (task, ticks)| {
            let is_wanted = wanted.contains(world) && *ticks == period;
            if !is_wanted {
                // It may have ended with its world.
                let _ = task.cancel();
            }
            is_wanted
        });
        for world in wanted {
            if tasks.contains_key(&world) {
                continue;
            }
            let handle = WorldHandle {
                index: world.index,
                generation: world.generation,
            };
            let rights = self.0.rights.clone();
            let clean = move |ctx: &Ctx<'_>| clean(&rights, ctx, handle);
            match scheduler::every(Owner::World(handle), period, period, clean) {
                Ok(task) => drop(tasks.insert(world, (task, period))),
                Err(error) => error!("the roads of a world stay as they are: {error}"),
            }
        }
    }
}

fn clean(rights: &Rights, ctx: &Ctx<'_>, world: WorldHandle) -> Result<()> {
    let view = rights.state.get();
    let litter = view.acting.roads;
    let item = Key::of("minecraft:item")?.raw();
    let catalog = rights.kept.catalog();
    for tile in tiles(rights, world) {
        for being in ctx.world(world).entities_in(tile, Key::NONE)? {
            let thing = match catalog.harm(being.kind) {
                Harm::Animal | Harm::Villager | Harm::Monster => Thing::Mob,
                Harm::Vehicle => Thing::Vehicle,
                Harm::Nothing if being.kind == item => Thing::Item,
                _ => continue,
            };
            let is_near = is_in(&tile, being.pos);
            if is_near
                && is_on_road(&view, world, &being)
                && goes(rights, litter, thing, ctx, &being)
            {
                // It may be gone by now.
                let _ = ctx.entity(being.uuid).remove();
            }
        }
    }
    Ok(())
}

/// The squares around the players of a world, each once.
fn tiles(rights: &Rights, world: WorldHandle) -> impl Iterator<Item = Aabb> {
    let mut tiles = HashSet::new();
    for player in rights.kept.players.all() {
        let Ok(at) = Player::new(Uuid::from_u128(player)).position() else {
            continue;
        };
        if key(at.world) != key(world) {
            continue;
        }
        let at = worlds::block(at.pos);
        let [x, z] = [at.x, at.z].map(|at| at.div_euclid(TILE));
        tiles.extend((-1..=1).flat_map(|by| (-1..=1).map(move |other| (x + by, z + other))));
    }
    let corner = |(x, z): (i32, i32), y| Vec3 {
        x: f64::from(x) * f64::from(TILE),
        y,
        z: f64::from(z) * f64::from(TILE),
    };
    tiles.into_iter().map(move |(x, z)| Aabb {
        min: corner((x, z), HEIGHT[0]),
        max: corner((x + 1, z + 1), HEIGHT[1]),
    })
}

/// The search also finds what only reaches into the box.
fn is_in(tile: &Aabb, at: Vec3) -> bool {
    (tile.min.x..tile.max.x).contains(&at.x) && (tile.min.z..tile.max.z).contains(&at.z)
}

fn is_on_road(view: &View, world: WorldHandle, being: &EntityInfo) -> bool {
    let here = view.here(key(world), worlds::block(being.pos));
    here.is_some_and(|here| {
        // Where nobody knows the plots, nobody knows the roads.
        here.place == Place::Road && view.area(here.area).is_some_and(|area| area.is_open)
    })
}

/// Whether a mob belongs to somebody: it has a name, is tame or on a leash, or carries a player.
pub fn is_dear(rights: &Rights, ctx: &Ctx<'_>, being: Uuid) -> bool {
    let spares = Spares {
        named: true,
        owned: true,
    };
    is_spared(ctx, being, spares) || carries_a_player(rights, ctx, being)
}

/// Whether it is removed. If the server does not say what saves it, it stays.
fn goes(rights: &Rights, litter: Litter, thing: Thing, ctx: &Ctx<'_>, being: &EntityInfo) -> bool {
    litter.takes(thing, |spares| is_spared(ctx, being.uuid, spares))
        && (thing == Thing::Item || !carries_a_player(rights, ctx, being.uuid))
}

fn is_spared(ctx: &Ctx<'_>, being: Uuid, spares: Spares) -> bool {
    let entity = ctx.entity(being);
    let is_nameless = || matches!(entity.name(), Err(e) if e.code() == ErrorCode::NotFound);
    // Of all mobs only some can be tame. The others have no such property.
    let is_tame = || entity.tamed().unwrap_or(false);
    let is_led = || entity.nbt().map_or(true, |data| data.contains("leash:"));
    (spares.named && !is_nameless()) || (spares.owned && (is_tame() || is_led()))
}

fn carries_a_player(rights: &Rights, ctx: &Ctx<'_>, being: Uuid) -> bool {
    let passengers = ctx.entity(being).passengers().unwrap_or_default();
    let players = &rights.kept.players;
    passengers
        .iter()
        .any(|one| players.is_online(one.to_u128()))
}
