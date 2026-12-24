//! `/plot cluster leave`: takes oneself off somebody else's cluster. One's plots stay one's own.

use soulkit::arguments;
use soulkit::command::{Before, Optional};
use soulkit::message::Message;
use soulplots_core::outside;

use super::found::{self, OneCluster, Right};
use crate::access::Spot;
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        name: Option<String> = Optional(OneCluster),
    }
}

pub const COMMAND: Command = Command::new(
    &["cluster leave", "clusters leave"],
    "soulplots.cluster.leave",
    |given, call| {
        let (input, player) = (Input::read(given)?, call.player()?);
        let which = found::find(call.caller(), input.plot, input.name.as_deref())?;
        let more = [("players", outside::player(Some(player)))];
        let what = ("cluster-leave", &more[..]);
        which.change(call.caller(), Right::of_anybody(), what, |_, cluster| {
            if cluster.owner == player {
                return Err(Message::new("cluster.leave.owner"));
            }
            if !cluster.may_claim(player) {
                return Err(Message::new("cluster.leave.no-member").arg(which.shown()));
            }
            cluster.helpers.retain(|own| *own != player);
            cluster.invited.retain(|own| *own != player);
            Ok(())
        })?;
        let line = Message::new("cluster.leave.done").arg(which.shown());
        Ok(look::done(line).into())
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("cluster.leave");
