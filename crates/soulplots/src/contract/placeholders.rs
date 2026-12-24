//! The placeholders `%soulplots_…%`. They answer from any thread, from what is known already.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use soulkit::pos::BlockPos;
use soulkit_protect::{Action, Case, Subject, What, ask};
use soulkit_protect_server::{Answers as _, Refusal};
use soulkit_server::sdk::services::{self, ServicePriority};
use soulkit_server::sdk::{Owner, Player, Result, Uuid, World, WorldHandle, debug, scheduler};
use soulkit_server::{PlayerData, who, worlds};
use soulplots_core::outside::{Around, Asked, Placeholder};
use soulplots_core::profile::Profile;
use soulplots_core::settings::Settings;
use soulplots_core::view::{View, WorldKey};

use crate::files::Files;
use crate::rights::{Rights, key};
use crate::{around, nodes};

/// Our own prefix, and that of the plugin whose names these are. If another plugin offers the
/// second one, it goes first.
const NAMESPACES: [(&str, ServicePriority); 2] = [
    ("soulplots", ServicePriority::Normal),
    ("plotsquared", ServicePriority::Lowest),
];
/// Behind it stands how many plots a player can have.
const PLOTS: &str = "soulplots.plot";
/// After this time a biome is looked up again, because it can change under a player.
const FRESH: Duration = Duration::from_secs(5);

/// Belongs into `load`.
pub fn register(rights: &Rights, files: &Files, players: &PlayerData<Profile>) -> Result<()> {
    let asked_nodes = Arc::new(AtomicU32::new(0));
    for (namespace, priority) in NAMESPACES {
        let (rights, files, players) = (rights.clone(), files.clone(), players.clone());
        let asked_nodes = Arc::clone(&asked_nodes);
        let answer = move |player: Option<Uuid>, name: &str| {
            let settings = files.settings();
            if !settings.enabled_components.external_placeholders {
                return None;
            }
            let place = player.and_then(|uuid| Player::new(uuid).position().ok());
            let view = rights.state.get();
            let placeholder = Placeholder::find(name, view.foreign())?;
            let server = Known {
                player: player.map_or(0, Uuid::to_u128),
                at: place.map(|place| (place.world, worlds::block(place.pos))),
                view: &view,
                rights: &rights,
                settings: &settings,
                players: &players,
                asked_nodes: &asked_nodes,
            };
            let asked = Asked {
                view: &view,
                settings: &settings,
                player: player.map(Uuid::to_u128),
                at: server.at.map(|(world, at)| (key(world), at)),
                server: &server,
            };
            Some(placeholder.read(&asked))
        };
        services::register_placeholders(namespace, priority, answer)?;
    }
    Ok(())
}

/// What is known of one player without waiting.
struct Known<'a> {
    player: u128,
    at: Option<(WorldHandle, BlockPos)>,
    view: &'a View,
    rights: &'a Rights,
    settings: &'a Settings,
    players: &'a PlayerData<Profile>,
    /// Up to this number the server knows the permissions for plots.
    asked_nodes: &'a AtomicU32,
}

impl Around for Known<'_> {
    fn name(&self, player: u128) -> Option<String> {
        who::name(player)
    }

    fn may_build(&self) -> bool {
        let Some((world, at)) = self.at else {
            return false;
        };
        let subject = Subject::Player(self.player);
        let mut case = Case::new(Action::Place, What::Nothing);
        let answer = self.rights.ground(world, |ground| {
            ask::all(ground, &mut case, &[at], || subject)
        });
        let Some(Err(why)) = answer else {
            return true;
        };
        case.subject = subject;
        let refusal = Refusal {
            world,
            case: &case,
            places: &[at],
            why,
        };
        self.rights.overrule(self.player, &refusal)
    }

    fn most_plots(&self) -> Option<u32> {
        let most = self.settings.limit.max_plots;
        if !self.settings.op_permissions {
            // The server gives operators whatever it does not know.
            let known = self.asked_nodes.fetch_max(most, Ordering::Relaxed);
            for number in known + 1..=most {
                nodes::know(&format!("{PLOTS}.{number}"));
            }
            if known == 0 {
                nodes::know(&format!("{PLOTS}.*"));
            }
        }
        let has = |node: &str| nodes::may(self.player, node);
        if has(nodes::ADMIN) || has(&format!("{PLOTS}.*")) {
            return None;
        }
        let has = |number: &u32| has(&format!("{PLOTS}.{number}"));
        Some((1..=most).rev().find(has).unwrap_or(0))
    }

    fn grants(&self) -> u32 {
        self.players
            .get(self.player)
            .map_or(0, |profile| profile.grants)
    }

    fn biome(&self) -> Option<String> {
        let player = self.rights.kept.players.get(self.player)?;
        let (world, at) = self.at?;
        let player = Arc::new(player);
        let seen = player.own.biome.get(world, at);
        if !seen.is_fresh {
            let look = move |biome| player.own.biome.set(biome);
            // The answer comes with one of the next questions.
            if let Err(error) = look_up(world, at, look) {
                debug!("the biome of a player is not known: {error}");
            }
        }
        seen.name.map(|name| name.to_string())
    }

    fn world(&self) -> Option<String> {
        let (world, _) = self.at?;
        let areas = self.view.world(key(world)).unwrap_or_default();
        let area = areas.first().and_then(|area| self.view.area(*area));
        area.map(|area| area.world.to_string())
            .or_else(|| worlds::usual_name(World(world)))
    }
}

fn look_up(
    world: WorldHandle,
    at: BlockPos,
    then: impl FnOnce(Option<String>) + Send + 'static,
) -> Result<()> {
    let block = worlds::sdk_block(at);
    let look = move |ctx: &soulkit_server::sdk::Ctx<'_>| {
        then(around::biome(ctx, world, block));
        Ok(())
    };
    scheduler::run_on(Owner::of_block(world, block), 0, look).map(drop)
}

/// The biome a player was in when somebody asked last. Only the tick of its place can look it up.
#[derive(Debug, Default)]
pub struct LastBiome(Mutex<Option<Seen>>);

#[derive(Clone, Debug)]
struct Seen {
    world: WorldKey,
    /// Biomes are the same in cubes of four blocks.
    cube: [i32; 3],
    since: Instant,
    name: Option<Arc<str>>,
}

/// What is known of a biome.
struct Biome {
    name: Option<Arc<str>>,
    /// If not, whoever asks has to look it up. Others who ask meanwhile do not.
    is_fresh: bool,
}

impl LastBiome {
    fn get(&self, world: WorldHandle, at: BlockPos) -> Biome {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (world, cube) = (key(world), [at.x, at.y, at.z].map(|at| at >> 2));
        let now = Instant::now();
        let is_here = |seen: &&Seen| seen.world == world && seen.cube == cube;
        let is_fresh = |seen: &Seen| now.duration_since(seen.since) < FRESH;
        if let Some(seen) = seen.as_ref().filter(is_here).filter(|seen| is_fresh(seen)) {
            return Biome {
                name: seen.name.clone(),
                is_fresh: true,
            };
        }
        let name = seen.take().and_then(|seen| seen.name);
        *seen = Some(Seen {
            world,
            cube,
            since: now,
            name: name.clone(),
        });
        Biome {
            name,
            is_fresh: false,
        }
    }

    fn set(&self, name: Option<String>) {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(seen) = &mut *seen {
            seen.name = name.map(Into::into);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_biome_is_looked_up_once_for_each_place() {
        let world = WorldHandle {
            index: 0,
            generation: 0,
        };
        let last = LastBiome::default();
        let ask = |x| {
            let seen = last.get(world, BlockPos::new(x, 64, 0));
            (seen.name.map(|name| name.to_string()), seen.is_fresh)
        };
        assert_eq!(ask(0), (None, false));
        assert_eq!(ask(1), (None, true));
        last.set(Some("minecraft:plains".to_owned()));
        let plains = || Some("minecraft:plains".to_owned());
        assert_eq!(ask(3), (plains(), true));
        // Until the next one is known, the last one is shown.
        assert_eq!(ask(4), (plains(), false));
        last.set(None);
        assert_eq!(ask(5), (None, true));
    }
}
