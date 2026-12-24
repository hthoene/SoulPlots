//! What players may do on plots, and which permissions get past a refusal.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulkit::pos::BlockPos;
use soulkit_protect::{Case, State, ask};
use soulkit_protect_server::contract::{Answers, Contract, Yes};
use soulkit_protect_server::{Kept, Refusal};
use soulkit_server::sdk::WorldHandle;
use soulkit_server::sdk::services::ServicePriority;
use soulplots_core::decide::{Protection, Why};
use soulplots_core::rule;
use soulplots_core::view::{View, WorldKey};
use soulplots_core::visit::{self, At, How};

use crate::nodes;
use crate::plugin::SoulPlots;

/// The plots, and who is online. Copies share both.
#[derive(Clone, Debug)]
pub struct Rights {
    pub state: Arc<State<View>>,
    pub kept: Arc<Kept<SoulPlots>>,
}

/// The world as the core names it.
pub const fn key(world: WorldHandle) -> WorldKey {
    WorldKey {
        index: world.index,
        generation: world.generation,
    }
}

/// What answers other plugins as long as there are plots. It only ever refuses and stands above
/// all others, or a region that permits something would open the plots below it.
pub const fn contract(rights: Rights) -> Contract<Rights> {
    Contract::new(rights, ServicePriority::Highest, Yes::NoOpinion)
}

impl Answers for Rights {
    type Plugin = SoulPlots;

    fn kept(&self) -> &Kept<SoulPlots> {
        &self.kept
    }

    #[inline]
    fn ground<R>(&self, world: WorldHandle, ask: impl FnOnce(&Protection<'_>) -> R) -> Option<R> {
        let view = self.state.read();
        let players = &self.kept.players;
        let online = |player| players.is_online(player);
        Protection::new(&view, key(world), &online).map(|protection| ask(&protection))
    }

    /// Whoever may do it on the road may not do it on the plot beside it: with several places each
    /// one needs its own permission.
    fn overrule(&self, player: u128, refusal: &Refusal<'_, Why>) -> bool {
        let is_unsafe = || {
            let player = self.kept.players.get(player);
            player.is_some_and(|player| player.own.is_unsafe.load(Ordering::Relaxed))
        };
        let passes = |why: Why| {
            if let Why::Working(_) = why {
                return is_unsafe();
            }
            let pass = why.pass(rule::of(refusal.case.action).deed);
            pass.is_some_and(|pass| nodes::may(player, pass.node()))
        };
        let is_refused = |at: &BlockPos| {
            let mut case: Case = *refusal.case;
            let ask = |ground: &Protection<'_>| {
                ask::all(ground, &mut case, &[*at], || refusal.case.subject)
            };
            self.ground(refusal.world, ask)?.err()
        };
        passes(refusal.why)
            && (refusal.places.len() < 2
                || refusal.places.iter().filter_map(is_refused).all(passes))
    }

    /// From wherever: what a plot says to those who leave it is not asked.
    fn may_enter(&self, player: u128, world: WorldHandle, at: BlockPos) -> bool {
        let to = At {
            world: key(world),
            block: at,
        };
        let entered = visit::enter(&self.state.read(), None, to, How::Step, player);
        entered.map_or_else(|why| crate::visit::passes(player, why), |()| true)
    }
}
