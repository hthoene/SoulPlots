//! Plots as the ones who answer the handlers of the shared protection.

use std::time::Instant;

use soulkit::command::Sender;
use soulkit_protect_server::{Answers as _, Kept, Protects, Refusal, Told};
use soulkit_server::sdk::{Ctx, WorldHandle};
use soulplots_core::decide::{Protection, Why};
use soulplots_core::rule;

use crate::plugin::SoulPlots;
use crate::said::Own;

impl Protects for SoulPlots {
    type Why = Why;
    type Ground<'a> = Protection<'a>;
    type Own = Own;

    fn kept(&self) -> &Kept<Self> {
        &self.rights.kept
    }

    #[inline]
    fn ground<R>(&self, world: WorldHandle, ask: impl FnOnce(&Protection<'_>) -> R) -> Option<R> {
        self.rights.ground(world, ask)
    }

    fn overrule(&self, player: u128, refusal: &Refusal<'_, Why>) -> bool {
        self.rights.overrule(player, refusal)
    }

    /// Over the road it disappears.
    fn drops_fallen(&self, _: &Refusal<'_, Why>) -> bool {
        false
    }

    /// The text decides, and there is none yet.
    fn tells(&self, _: &Refusal<'_, Why>, _: Option<Told<Why>>) -> bool {
        true
    }

    fn tell(&self, _: &Ctx<'_>, player: u128, refusal: &Refusal<'_, Why>) {
        let Some(online) = self.kept().players.get(player) else {
            return;
        };
        let text = refusal.why.text(rule::of(refusal.case.action).deed);
        if online.own.is_news(&text, Instant::now(), self.repeat_after) {
            self.kit.send(Sender::Player(player), vec![text]);
        }
    }
}
