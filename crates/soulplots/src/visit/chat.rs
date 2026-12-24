//! Plot chat, and commands that a plot blocks.

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_protect_server::Follows as _;
use soulkit_server::sdk::event::{Event as _, PlayerTextEvent};
use soulkit_server::sdk::{Ctx, Player, Uuid};
use soulkit_server::worlds;
use soulplots_core::profile::Personal;
use soulplots_core::visit::{self, ANY_COMMAND, At, FREE_CHAT};

use super::Visits;
use super::said::name;
use crate::nodes;
use crate::rights::key;

/// Says a line only to those in the same plot, if that is how its player talks.
pub(super) fn speak(visits: &Visits, ctx: &Ctx<'_>, event: &mut PlayerTextEvent<'_>) {
    let player = event.player().to_u128();
    let Some(at) = now(ctx, event.player()) else {
        return;
    };
    let view = visits.view();
    let wants = visits.rights.is_on(player, Personal::Chat);
    let is_free = || nodes::may(player, FREE_CHAT);
    let Some((here, plot)) = visit::room(&view, at, wants, is_free) else {
        return;
    };
    let Some(texts) = visits.texts() else {
        return;
    };
    let line = |key: &'static str| {
        let who = Message::text(event.name()).tone(Tone::Value);
        let line = Message::new(key).arg(name(plot)).arg(who);
        line.arg(Message::text(event.text()))
    };
    let [said, spied] = ["arrival.chat.said", "arrival.chat.spied"].map(line);
    let to = event.recipients();
    let hears: Vec<bool> = event.receives().iter().map(|hears| *hears != 0).collect();
    for (&to, _) in to.iter().zip(hears).filter(|(_, hears)| *hears) {
        let line = if is_in(&view, to, here) {
            &said
        } else if visits.rights.is_on(to.to_u128(), Personal::ChatSpy) {
            &spied
        } else {
            continue;
        };
        // Fails only when the player has left.
        let _ = Player::new(to).send(texts.text(line, Some(to)));
    }
    if visits.files.settings().chat.log_plotchat_to_console {
        texts.send(Sender::Console, vec![spied]);
    }
    event.cancel();
}

/// Whether a player was at this place at the end of the last tick.
fn is_in(
    view: &soulplots_core::view::View,
    player: Uuid,
    here: soulplots_core::view::Here,
) -> bool {
    let at = Player::new(player).position();
    at.is_ok_and(|at| view.here(key(at.world), worlds::block(at.pos)) == Some(here))
}

/// Keeps strangers from commands the plot they are on blocks.
pub(super) fn command(visits: &Visits, ctx: &Ctx<'_>, event: &mut PlayerTextEvent<'_>) {
    let Some(at) = now(ctx, event.player()) else {
        return;
    };
    let (player, typed) = (event.player().to_u128(), event.text());
    let players = &visits.kept().players;
    let online = |player| players.is_online(player);
    let first = typed.split_whitespace().next().unwrap_or_default();
    // Which other names somebody else's command has, the server does not say.
    let names = soulplots_commands::names_of(first);
    let is_blocked = visit::is_blocked(&visits.view(), at, player, typed, names, &online);
    if !is_blocked || nodes::may(player, ANY_COMMAND) {
        return;
    }
    event.cancel();
    let command = Message::text(format!("/{first}")).tone(Tone::Value);
    visits.refuse(player, Message::new("arrival.command").arg(command));
}

fn now(ctx: &Ctx<'_>, player: Uuid) -> Option<At> {
    let at = ctx.entity(player).location().ok()?;
    Some(At {
        world: key(at.world),
        block: worlds::block(at.pos),
    })
}
