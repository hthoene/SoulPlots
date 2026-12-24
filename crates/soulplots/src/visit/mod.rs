//! Players who come to plots, stay there and leave them. What may be and what holds says
//! [`soulplots_core::visit`]; here it happens.
//!
//! | File | For |
//! |---|---|
//! | `felt` | flying, music and the border, which SoulKit does not know |
//! | `ways` | bringing players out, back and home |
//! | `said` | greetings, titles, and what owners learn |
//! | `chat` | plot chat and blocked commands |
//! | `push` | the forcefield |

mod chat;
mod felt;
mod push;
mod said;
mod ways;

use std::sync::{Arc, OnceLock};

pub use felt::Felt;
use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit::pos::BlockPos;
use soulkit_protect::effect::Wants;
use soulkit_protect_server::movement::{self, Cause, Place, Step, Walks, Way};
use soulkit_protect_server::{Follows, Handlers, Kept, Told, Wake};
use soulkit_server::sdk::event::{
    PlayerChat, PlayerCommand, PlayerGameModeChange, PlayerJoin, PlayerRespawnLocation,
    PlayersMoved,
};
use soulkit_server::sdk::{Concurrent, Ctx, Load, Priority, Result, WorldHandle};
use soulkit_server::{PlayerData, Texts};
use soulplots_core::decide::{Pass, Why};
use soulplots_core::flag;
use soulplots_core::profile::{Personal, Profile};
use soulplots_core::view::View;
use soulplots_core::visit::{self, At, How, Stay};

use crate::contract::Events;
use crate::expiry::Expiry;
use crate::files::Files;
use crate::needs::Need;
use crate::nodes;
use crate::plugin::SoulPlots;
use crate::rights::{Rights, key};
use crate::travel::Travel;

/// Follows players. Copies share everything.
#[derive(Clone, Debug)]
pub struct Visits {
    pub rights: Rights,
    pub files: Files,
    pub players: PlayerData<Profile>,
    /// There as soon as commands have texts.
    pub travel: Arc<OnceLock<Travel>>,
    pub walks: Walks,
    pub expiry: Expiry,
    pub events: Events,
}

/// What a handler is for, besides those that follow steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// Plot chat.
    Chat,
    /// Commands that a plot blocks.
    Command,
    /// Players who are pushed away.
    Forcefield,
    /// A new game mode, which decides anew who flies.
    Mode,
    /// Where somebody comes back to life.
    Respawn,
}

impl Topic {
    /// Whether handlers for this have something to do.
    pub fn is_needed(self, view: &View) -> bool {
        let needs = view.needs();
        match self {
            Self::Chat => needs.areas,
            Self::Command => needs.flags.has(flag::BLOCKED_CMDS),
            Self::Forcefield => needs.flags.has(flag::FORCEFIELD),
            Self::Mode => needs.flags.has(flag::FLY),
            Self::Respawn => needs.refuses,
        }
    }
}

/// Subscribes to everything. Belongs into `load`, after the handlers shared with other plugins.
pub fn register(load: &mut Load<SoulPlots, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    movement::register(load, wake, |plugin: &SoulPlots| &plugin.visits)?;
    let mut handlers = Handlers::<SoulPlots, Need>::new(load, wake);
    // Others that mute somebody come first.
    let (chat, command) = (Need::Visit(Topic::Chat), Need::Visit(Topic::Command));
    handlers.add_at::<PlayerChat>(Priority::HIGH, chat, |plugin, ctx, event| {
        chat::speak(&plugin.visits, ctx, event);
    })?;
    handlers.add::<PlayerCommand>(command, |plugin, ctx, event| {
        chat::command(&plugin.visits, ctx, event);
    })?;
    let forcefield = load.on::<PlayersMoved>().handle(|plugin, _, event| {
        push::push(&plugin.visits, event);
        Ok(())
    })?;
    wake.add(Need::Visit(Topic::Forcefield), forcefield);
    // Also those the plugin sets, or the server warns that it does not hear of them.
    let on = load.on::<PlayerGameModeChange>();
    let on = on.priority(Priority::MONITOR).ignore_cancelled().nested();
    let mode = on.handle(|plugin, _, event| {
        movement::look_at(&plugin.visits, event.player().to_u128());
        Ok(())
    })?;
    wake.add(Need::Visit(Topic::Mode), mode);
    let on = load.on::<PlayerRespawnLocation>().priority(Priority::HIGH);
    let respawn = on.handle(|plugin, ctx, event| {
        plugin.visits.lead_away(ctx, event);
        Ok(())
    })?;
    wake.add(Need::Visit(Topic::Respawn), respawn);
    load.on::<PlayerJoin>().handle(|plugin, _, event| {
        let player = event.player().to_u128();
        plugin.visits.expiry.came(player);
        plugin.visits.arrive(player);
        Ok(())
    })?;
    wake.rest(|_| false);
    Ok(())
}

/// A place as the core names it.
pub const fn at(place: &Place) -> At {
    At {
        world: key(place.world),
        block: place.block,
    }
}

impl Visits {
    fn view(&self) -> Arc<View> {
        self.rights.state.get()
    }

    fn texts(&self) -> Option<&Texts> {
        self.travel.get().map(|travel| &*travel.texts)
    }

    /// Whether something is on for a player who is online.
    fn is_on(&self, player: u128, switch: Personal) -> bool {
        let profile = self.players.get(player);
        profile.map_or_else(|| switch.is_on_by_itself(), |profile| profile.is_on(switch))
    }

    /// Tells a player that something may not be.
    fn refuse(&self, player: u128, why: Message) {
        if let Some(texts) = self.texts() {
            texts.send(Sender::Player(player), vec![why.tone(Tone::Error)]);
        }
    }

    /// Whether the player may be here after a way on which nobody was asked, such as on a living
    /// mount. If nobody knows how they came, any way will do.
    fn enter_unasked(
        &self,
        ctx: &Ctx<'_>,
        player: u128,
        step: &Step,
    ) -> std::result::Result<(), Why> {
        let way = Way::Walk;
        match step.way {
            Way::Ride => self.enter(ctx, player, step),
            Way::Teleport(Cause::Other) => self
                .enter(ctx, player, step)
                .or_else(|_| self.enter(ctx, player, &Step { way, ..*step })),
            _ => Ok(()),
        }
    }

    fn stay(&self, player: u128, at: At) -> Stay {
        let has = |pass: Pass| nodes::may(player, pass.node());
        let sees_time = self.is_on(player, Personal::Time);
        visit::stay(&self.view(), at, player, sees_time, has)
    }
}

/// Whether a permission gets the player past this refusal.
pub fn passes(player: u128, why: Why) -> bool {
    let pass = why.pass_on_the_way();
    pass.is_some_and(|pass| nodes::may(player, pass.node()))
}

impl Follows for Visits {
    type Plugin = SoulPlots;

    fn kept(&self) -> &Kept<SoulPlots> {
        &self.rights.kept
    }

    fn walks(&self) -> &Walks {
        &self.walks
    }

    #[inline]
    fn is_same(&self, world: WorldHandle, from: BlockPos, to: BlockPos) -> bool {
        let at = |block| At {
            world: key(world),
            block,
        };
        at(from).is_alike(&at(to), &self.rights.state.read())
    }

    #[inline]
    fn enter(&self, _: &Ctx<'_>, player: u128, step: &Step) -> std::result::Result<(), Why> {
        let how = match step.way {
            // What is thrown or eaten counts like going there.
            Way::Walk | Way::Ride | Way::Teleport(Cause::Pearl | Cause::Fruit) => How::Step,
            Way::Teleport(Cause::Portal) => How::Portal,
            Way::Teleport(_) => How::Teleport,
            Way::Respawn => return Ok(()),
        };
        let from = step.from.as_ref().map(at);
        let entered = visit::enter(&self.rights.state.read(), from, at(&step.to), how, player);
        entered.or_else(|why| {
            if passes(player, why) {
                Ok(())
            } else {
                Err(why)
            }
        })
    }

    /// The text decides: the same one waits.
    fn tells(&self, _: &Step, _: Option<Told<Why>>) -> bool {
        true
    }

    fn tell(&self, _: &Ctx<'_>, player: u128, _: &Step, why: Why) {
        self.refuse(player, why.text_on_the_way());
    }

    fn wants(&self, player: u128, place: Place) -> Wants {
        self.stay(player, at(&place)).wants
    }

    fn crossed(&self, ctx: &Ctx<'_>, player: u128, step: &Step) {
        let is_new = step.way == Way::Respawn;
        if (is_new || step.from.is_none_or(|from| !from.is_beside(&step.to)))
            && let Some(online) = self.kept().players.get(player)
        {
            online.own.felt.forget_music();
        }
        if is_new && self.files.settings().teleport.on_death {
            self.go_home(ctx, player, "death");
        }
        if let Some(from) = step.from
            && let Err(why) = self.enter_unasked(ctx, player, step)
        {
            self.bring_back(player, &from, why);
        } else if self.may_stay(player, &step.to).is_ok() {
            self.greet(player, step);
            if self
                .files
                .settings()
                .enabled_components
                .plot_crossing_events
            {
                self.events.crossed(ctx, &self.view(), player, step);
            }
        }
    }

    fn stays(&self, ctx: &Ctx<'_>, player: u128, place: Option<Place>) {
        let Some(online) = self.kept().players.get(player) else {
            return;
        };
        let stay = place.map_or_else(Stay::default, |place| self.stay(player, at(&place)));
        online.own.felt.follow(ctx, player, &stay);
        if let Some(place) = place
            && let Err(plot) = self.may_stay(player, &place)
        {
            self.bring_out(player, &place, plot);
        }
    }
}
