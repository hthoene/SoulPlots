//! `/plot grant`: gives players plots beyond their limit.

use soulkit::arguments;
use soulkit::command::kind::Choice;
use soulkit::command::players::{Everyone, KnownPlayer, PlayerNames, SomePlayers};
use soulkit::command::{Optional, Outcome, Required};
use soulkit::message::Message;

use crate::{Asker, Command, PLOT, SoulPlots, access, begin, look};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Check,
    Add,
}

const WHAT: Choice<What> = Choice(&[(&["check"], What::Check), (&["add"], What::Add)]);

arguments! {
    struct Input for SoulPlots {
        what: What = Required(WHAT),
        player: Option<PlayerNames> = Optional(SomePlayers(Everyone::No, 1)),
    }
}

pub const COMMAND: Command = Command::new(&["grant"], "soulplots.grant", |given, call| {
    let input = Input::read(given)?;
    let (caller, what) = (call.caller(), input.what);
    access::needs(
        caller,
        match what {
            What::Check => "soulplots.grant.check",
            What::Add => "soulplots.grant.add",
        },
    )?;
    let Some(player) = input.player else {
        let id = call.player()?;
        let name = caller.player_name(id);
        return Ok(later(what, KnownPlayer { id, name }));
    };
    player.look_up(caller, move |players, _| {
        let player = players.known.into_iter().next();
        let player = player.ok_or_else(|| Message::new("access.changed"))?;
        Ok(later(what, player))
    })
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("claim.grant");

/// The player need not be in the game, so files are touched.
fn later(what: What, player: KnownPlayer) -> Outcome<SoulPlots> {
    Outcome::later(move |caller| Ok(run(caller, what, &player)?.into()))
}

fn run(caller: Asker<'_>, what: What, player: &KnownPlayer) -> Result<Vec<Message>, Message> {
    let server = &caller.own().server;
    let unread = || Message::new("claim.grant.unread").arg(player.shown());
    let mut lines = Vec::new();
    if what == What::Add {
        let add = &mut |profile: &mut soulplots_core::profile::Profile| {
            profile.grants = profile.grants.saturating_add(1);
        };
        if !server.change_any_profile(player.id, add) {
            return Err(unread());
        }
        let line = Message::new("claim.grant.added").arg(player.shown());
        lines.push(look::done(line));
    }
    let profile = server.any_profile(player.id).ok_or_else(unread)?;
    let line = if begin::who(caller) == Some(player.id) {
        Message::new("claim.grant.yours")
    } else {
        Message::new("claim.grant.has").arg(player.shown())
    };
    lines.push(line.arg(look::value(profile.grants)));
    Ok(lines)
}
