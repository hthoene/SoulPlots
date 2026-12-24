//! `/plot near`: who else is on the plot.

use soulkit::message::Message;
use soulplots_core::view::Here;

use crate::{Command, PLOT, access, look};

pub const COMMAND: Command = Command::new(&["near"], "soulplots.near", |_, call| {
    let (caller, seen) = (call.caller(), call.own());
    let me = call.player()?;
    // Being on a road is a mistake here.
    access::spot(caller, None)?;
    let here = |player: u128| -> Option<Here> {
        let (world, at) = seen.server.position(player)?;
        seen.view.here(world, at)
    };
    let own = here(me);
    let others = caller.players().into_iter().filter(|other| {
        other.id != me && here(other.id) == own && !seen.server.is_hidden(other.id)
    });
    let names: Vec<_> = others.map(|other| Message::text(other.name)).collect();
    if names.is_empty() {
        return Ok(Message::new("find.near.nobody").into());
    }
    Ok(Message::new("find.near.others").arg(look::list(names)).into())
})
.within(&PLOT)
.player()
.text("find.near");
