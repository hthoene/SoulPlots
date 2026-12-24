//! `/plot comment`: writes something about a plot.

use soulkit::arguments;
use soulkit::command::kind::Words;
use soulkit::command::{Before, Required};
use soulkit::message::Message;
use soulplots_core::plot::{Comment, Inbox};

use super::inboxes::{Deed, INBOX, needs};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots, begin, look};

/// What the console is called.
const CONSOLE: &str = "Console";

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        inbox: Inbox = Required(INBOX),
        text: String = Required(Words),
    }
}

pub const COMMAND: Command =
    Command::new(&["comment", "msg"], "soulplots.comment", |given, call| {
        let input = Input::read(given)?;
        let caller = call.caller();
        let spot = access::spot(caller, input.plot)?;
        let seen = call.own();
        let (_, plot) = access::owned(access::area(&seen.view, spot)?, spot.id)?;
        needs(caller, plot, input.inbox, Deed::Write)?;
        let player = begin::who(caller);
        let name = player.and_then(|player| caller.player_name(player));
        let comment = Comment {
            inbox: input.inbox,
            player,
            name: name.as_deref().unwrap_or(CONSOLE).into(),
            at_ms: seen.server.now_ms(),
            text: input.text.into(),
        };
        let most = seen.settings.comments.max_per_box as usize;
        seen.change(|view| {
            let area = view.area_mut(spot.area).ok_or_else(access::no_area)?;
            let (number, _) = access::owned(area, spot.id)?;
            let changed = area.plots.change(number, |plot| {
                plot.edit_more(|more| more.comment(comment, most));
            });
            changed.map_err(|why| access::refused(&why, area))
        })?;
        let line = Message::new("social.comment.done").arg(begin::name(caller, spot));
        Ok(look::done(line).into())
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("social.comment");
