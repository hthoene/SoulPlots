//! The events only SoulPlots needs, one file per topic: event in, question to the core, answer out.
//! Those it shares with other plugins are in `soulkit-protect-server`.

mod bursts;
pub mod caps;
mod chunks;
mod drops;
mod lately;
mod machines;
mod mobs;
mod players;
mod throwing;

pub use lately::Lately;

use soulkit_protect_server::Wake;
use soulkit_server::sdk::{Concurrent, Key, Load, Location, Result};
use soulkit_server::worlds;
use soulplots_core::caps::{Beings, Caps};
use soulplots_core::flag::{self, Flag};
use soulplots_core::view::{Here, View};

use crate::needs::Need;
use crate::plugin::SoulPlots;
use crate::rights::key;
use crate::untouched;

/// What a handler is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// The power of redstone.
    Redstone,
    /// Blocks that react to a change beside them.
    Physics,
    /// What beacons do to players.
    Beacon,
    /// What broken blocks drop.
    Drops,
    /// Blocks that break at once.
    InstaBreak,
    /// Players who cannot be hurt.
    Invincible,
    /// Players who lose nothing on dying.
    KeepInventory,
    /// Beings beyond what a plot may hold.
    Caps,
    /// What a chunk may hold.
    Chunks,
    /// The paths mobs plan.
    Paths,
    /// Players who shoot and throw.
    Throw,
    /// Players who click others.
    ClickPlayer,
    /// Players who hit what only waits for it.
    HitInteraction,
    /// Portals that fire lights.
    Portal,
    /// What explodes in another plot than it was lit in.
    Burst,
    /// Chunks nobody needs and nobody has changed.
    Untouched,
}

/// Subscribes to all of them. They rest until something needs them. One that rests is called all the
/// same while another handler of its event is awake, so each asks its flags and settings itself.
pub fn register(load: &mut Load<SoulPlots, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    add_all(&mut Handlers::new(load, wake))?;
    wake.rest(|_| false);
    Ok(())
}

/// All of them; [`register`] takes them in.
pub fn add_all(handlers: &mut Handlers<'_>) -> Result<()> {
    machines::register(handlers)?;
    bursts::register(handlers)?;
    drops::register(handlers)?;
    players::register(handlers)?;
    caps::register(handlers)?;
    chunks::register(handlers)?;
    mobs::register(handlers)?;
    throwing::register(handlers)?;
    untouched::register(handlers)
}

/// Where the topics register their handlers.
pub type Handlers<'a> = soulkit_protect_server::Handlers<'a, SoulPlots, Need>;

impl Topic {
    /// Whether handlers for this have something to do.
    pub fn is_needed(self, view: &View) -> bool {
        let needs = view.needs();
        let has = |flag: Flag| needs.flags.has(flag);
        needs.areas
            && match self {
                Self::Redstone => {
                    has(flag::REDSTONE) || view.acting.needs_member || view.acting.needs_visitor
                }
                Self::Physics => view.acting.is_still() || has(flag::DISABLE_PHYSICS),
                Self::Beacon => view.acting.keeps_beacons || has(flag::BEACON_EFFECTS),
                Self::Drops => has(flag::TILE_DROP),
                Self::InstaBreak => has(flag::INSTABREAK),
                Self::Invincible => has(flag::INVINCIBLE),
                Self::KeepInventory => has(flag::KEEP_INVENTORY),
                Self::Caps => Caps::is_set(&needs.flags),
                Self::Chunks => view.acting.chunks.is_some(),
                Self::Untouched => view.acting.skips_untouched,
                Self::Paths => view.acting.keeps_mobs,
                Self::Burst => has(flag::EXPLOSION) || has(flag::PVE),
                Self::Throw | Self::ClickPlayer | Self::HitInteraction | Self::Portal => true,
            }
    }
}

/// What the handlers remember from one event to the next.
#[derive(Debug)]
pub struct Memory {
    /// How many beings are on a plot.
    beings: Lately<Here, Beings>,
    /// Whether a player is on a plot.
    visited: Lately<Here, bool>,
    /// How much is in a chunk.
    chunks: chunks::Counts,
    numbers: Numbers,
}

/// The server's numbers for kinds of beings and damage.
#[derive(Debug)]
struct Numbers {
    eye_of_ender: Option<u32>,
    wind_charge: Option<u32>,
    /// What no flag keeps from a player, or they would fall for ever.
    void: Option<u32>,
    kill: Option<u32>,
}

impl Memory {
    /// Empty. Asks the server for its numbers.
    pub fn new() -> Self {
        let number = |name: &str| Key::of(name).ok().map(Key::raw);
        Self {
            beings: Lately::default(),
            visited: Lately::default(),
            chunks: chunks::Counts::default(),
            numbers: Numbers {
                eye_of_ender: number("minecraft:eye_of_ender"),
                wind_charge: number("minecraft:wind_charge"),
                void: number("minecraft:out_of_world"),
                kill: number("minecraft:generic_kill"),
            },
        }
    }
}

/// Where in a plot or on which road a location is.
fn here(view: &View, at: &Location) -> Option<Here> {
    view.here(key(at.world), worlds::block(at.pos))
}

impl SoulPlots {
    /// Whether a flag is on at a location; `None` outside of all areas.
    fn is_on(&self, at: &Location, flag: Flag) -> Option<bool> {
        let view = self.rights.state.read();
        Some(view.is_on(here(&view, at)?, flag))
    }
}
