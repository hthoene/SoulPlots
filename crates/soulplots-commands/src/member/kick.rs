//! `/plot kick`: brings players out of a plot; they may come back.

use soulkit::arguments;
use soulkit::command::caller::OnlinePlayer;
use soulkit::command::players::{Everyone, PlayerNames, SomePlayers};
use soulkit::command::{Before, Outcome, Required};
use soulkit::message::Message;

use super::listing::MOST;
use super::out;
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, Effect, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        players: PlayerNames = Required(SomePlayers(Everyone::Yes, MOST)),
    }
}

pub const COMMAND: Command = Command::new(&["kick", "k"], "soulplots.kick", |given, call| {
    let input = Input::read(given)?;
    let spot = access::spot(call.caller(), input.plot)?;
    let right = access::manage(call.caller(), spot, "soulplots.admin.command.kick")?;
    input.players.look_up(call.caller(), move |players, caller| {
        let view = &caller.own().view;
        let (_, plot) = right.check(access::area(view, spot)?, spot.id)?;
        let is_sender = |player: &OnlinePlayer| {
            caller.sender() == soulkit::command::caller::Sender::Player(player.id)
        };
        let is_named = |player: &OnlinePlayer| {
            let mut known = players.known.iter();
            known.any(|known| known.id == player.id) || players.everyone && !is_sender(player)
        };
        let id = Message::from(look::typed(view, spot));
        let (mut gone, mut stay, mut trips) = (Vec::new(), Vec::new(), Vec::new());
        for player in caller.players().into_iter().filter(is_named) {
            if !out::is_in(caller, spot, player.id) {
                continue;
            }
            let name = Message::text(&player.name);
            if plot.is_owner(player.id) || access::may_other(caller, player.id, out::ALWAYS_IN) {
                stay.push(name);
                continue;
            }
            let line = Message::new("member.kick.told").arg(id.clone());
            trips.push(out::bring_out(caller, spot, player.id, look::error(line))?);
            gone.push(name);
        }
        let mut lines = Vec::new();
        if !gone.is_empty() {
            let line = Message::new("member.kick.done").arg(Message::listed(gone)).arg(id);
            lines.push(line);
        }
        if !stay.is_empty() {
            let line = Message::new("member.kick.stays").arg(Message::listed(stay));
            lines.push(look::error(line));
        }
        if lines.is_empty() {
            return Err(Message::new("member.kick.nobody").into());
        }
        if trips.is_empty() {
            return Ok(lines.into());
        }
        Ok(Outcome::Own(Effect::Travel { lines, trips }))
    })
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("member.kick");
