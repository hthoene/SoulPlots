//! `/plot remove`: takes players out of all three lists.

use soulkit::arguments;
use soulkit::command::players::{Everyone, PlayerNames, SomePlayers};
use soulkit::command::{Before, Required};
use soulkit::message::Message;

use super::listing::{self, MOST};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        players: PlayerNames = Required(SomePlayers(Everyone::Yes, MOST)),
    }
}

pub const COMMAND: Command = Command::new(
    &["remove", "r", "untrust", "ut", "undeny", "ud", "unban"],
    "soulplots.remove",
    |given, call| {
        let input = Input::read(given)?;
        let spot = access::spot(call.caller(), input.plot)?;
        let right = access::manage(call.caller(), spot, "soulplots.admin.command.remove")?;
        input.players.look_up(call.caller(), move |players, caller| {
            let seen = caller.own();
            let (_, plot) = right.check(access::area(&seen.view, spot)?, spot.id)?;
            let mut named: Vec<_> = players.known.iter().map(|player| player.id).collect();
            named.retain(|player| plot.members.named(*player).is_some());
            let everybody = players.everyone && plot.members.everybody().is_some();
            listing::tell(caller, "remove", spot, everybody, named)?;
            let (gone, unknown) = seen.change_plot(spot, right, |plot| {
                let (mut gone, mut unknown) = (Vec::new(), Vec::new());
                if players.everyone {
                    let was_in = plot.members.everybody().is_some();
                    plot.members.set_everybody(None);
                    let names = if was_in { &mut gone } else { &mut unknown };
                    names.push(Message::text("*"));
                }
                for player in &players.known {
                    let was_in = plot.members.remove(player.id);
                    let names = if was_in { &mut gone } else { &mut unknown };
                    names.push(player.shown());
                }
                Ok((gone, unknown))
            })?;
            let mut lines = Vec::new();
            if !gone.is_empty() {
                let id = look::value(look::typed(&seen.view, spot));
                let line = Message::new("member.remove.done").arg(look::list(gone));
                lines.push(look::done(line.arg(id)));
            }
            if !unknown.is_empty() {
                let line = Message::new("member.remove.unknown").arg(look::list(unknown));
                lines.push(look::error(line));
            }
            Ok(lines.into())
        })
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("member.remove");
