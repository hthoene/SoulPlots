//! `/plot toggle`: what players turn on and off for themselves.

use soulkit::arguments;
use soulkit::command::kind::Choice;
use soulkit::command::run::{Answer, Call};
use soulkit::command::{Optional, Outcome};
use soulkit::message::Message;
use soulplots_core::profile::Personal;

use crate::{Command, PLOT, SoulPlots, access, look};

const SWITCH: Choice<Personal> = Choice(&[
    (&["chat"], Personal::Chat),
    (&["chatspy"], Personal::ChatSpy),
    (&["clear-confirmation"], Personal::ClearConfirmation),
    (&["time"], Personal::Time),
    (&["titles"], Personal::Titles),
    (&["worldedit", "wea"], Personal::WorldEdit),
]);

arguments! {
    struct Input for SoulPlots {
        switch: Option<Personal> = Optional(SWITCH),
    }
}

pub const COMMAND: Command = Command::new(&["toggle"], "soulplots.toggle", |given, call| {
    let Some(switch) = Input::read(given)?.switch else {
        return overview(call);
    };
    turn(call, switch)
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("setting.toggle");

/// The permission for a switch.
const fn node(switch: Personal) -> &'static str {
    match switch {
        Personal::Chat => "soulplots.toggle.chat",
        Personal::ChatSpy => "soulplots.admin.command.chat",
        Personal::ClearConfirmation => "soulplots.admin.command.autoclear",
        Personal::Time => "soulplots.toggle.time",
        Personal::Titles => "soulplots.toggle.titles",
        Personal::WorldEdit => "soulplots.worldedit.bypass",
    }
}

/// Turns one over.
pub fn turn(call: &Call<'_, SoulPlots>, switch: Personal) -> Answer<SoulPlots> {
    let player = call.player()?;
    access::needs(call.caller(), node(switch))?;
    let mut is_on = None;
    let turn = &mut |profile: &mut soulplots_core::profile::Profile| {
        is_on = Some(profile.toggle(switch));
    };
    call.own().server.change_profile(player, turn);
    let is_on = is_on.ok_or_else(|| Message::new("setting.toggle.unread"))?;
    let line = Message::new("setting.toggle.done").arg(look::value(switch.name()));
    Ok(look::done(line.arg(state(is_on))).into())
}

/// The switches the sender has, to click on.
fn overview(call: &Call<'_, SoulPlots>) -> Answer<SoulPlots> {
    let profile = call.own().server.profile(call.player()?);
    let profile = profile.ok_or_else(|| Message::new("setting.toggle.unread"))?;
    let own = Personal::ALL.into_iter();
    let own = own.filter(|switch| access::may(call.caller(), node(*switch)));
    let lines = own.map(|switch| {
        let name = look::runs(
            look::value(switch.name()),
            format!("/plot toggle {}", switch.name()),
            Message::new("setting.toggle.turn"),
        );
        let line = Message::new("setting.toggle.line").arg(name);
        line.arg(state(profile.is_on(switch)))
    });
    let mut lines: Vec<_> = lines.collect();
    if lines.is_empty() {
        return Err(Message::new("access.no-permission").into());
    }
    lines.insert(0, Message::new("setting.toggle.title").heading());
    Ok(Outcome::Reply(lines))
}

fn state(is_on: bool) -> Message {
    look::value(Message::new(if is_on {
        "setting.toggle.on"
    } else {
        "setting.toggle.off"
    }))
}
