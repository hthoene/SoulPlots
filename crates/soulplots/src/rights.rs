//! What players may do on plots, and which permissions get past a refusal.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulkit::pos::BlockPos;
use soulkit_protect::{Action, Case, State, ask};
use soulkit_protect_server::contract::{self, Answers, Contract, Edit, Parts, Yes};
use soulkit_protect_server::{Kept, Refusal};
use soulkit_server::PlayerData;
use soulkit_server::sdk::WorldHandle;
use soulkit_server::sdk::services::ServicePriority;
use soulplots_core::decide::{Protection, Reach, Tool, Why};
use soulplots_core::profile::{Personal, Profile};
use soulplots_core::rule;
use soulplots_core::view::{View, WorldKey};
use soulplots_core::visit::{self, At, How};

use crate::nodes;
use crate::plugin::SoulPlots;
use crate::untouched::Untouched;

/// The plots, who is online and what is kept of players. Copies share all of it.
#[derive(Clone, Debug)]
pub struct Rights {
    pub state: Arc<State<View>>,
    pub kept: Arc<Kept<SoulPlots>>,
    pub players: PlayerData<Profile>,
    /// The chunks that are not saved.
    pub untouched: Untouched,
}

impl Rights {
    /// Whether something is on for a player who is online.
    pub fn is_on(&self, player: u128, switch: Personal) -> bool {
        let profile = self.players.get(player);
        profile.map_or_else(|| switch.is_on_by_itself(), |profile| profile.is_on(switch))
    }

    /// Whether the player gets past this refusal of an action.
    fn passes(&self, player: u128, action: Action, why: Why) -> bool {
        if let Why::Working(_) = why {
            let player = self.kept.players.get(player);
            return player.is_some_and(|player| player.own.is_unsafe.load(Ordering::Relaxed));
        }
        let pass = why.pass(rule::of(action).deed);
        pass.is_some_and(|pass| nodes::may(player, pass.node()))
    }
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
        let passes = |why| self.passes(player, refusal.case.action, why);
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
    fn edit(&self, edit: &Edit, parts: Option<Parts<'_>>) -> contract::Area {
        let is_unbound =
            |player| self.is_on(player, Personal::WorldEdit) && nodes::may(player, nodes::ANY_EDIT);
        let tool = Tool {
            player: edit.player,
            action: edit.action,
            is_unbound: edit.player.is_some_and(is_unbound),
        };
        let passes = |why| {
            let player = edit.player;
            player.is_some_and(|player| self.passes(player, edit.action, why))
        };
        let reach = self.ground(edit.world, |ground| match parts {
            None => ground.reach(tool, &edit.within, &passes, None),
            Some(parts) => {
                let mut refuse = |piece| parts(piece, Some(false));
                ground.reach(tool, &edit.within, &passes, Some(&mut refuse))
            }
        });
        if matches!(reach, Some(Reach::All | Reach::Some)) {
            self.untouched.touch_box(edit.world, &edit.within);
        }
        match reach {
            None => contract::Area::Open,
            Some(Reach::All) => contract::Area::Allowed,
            Some(Reach::Nothing) => contract::Area::Refused,
            Some(Reach::Some) => contract::Area::Mixed,
        }
    }
}
