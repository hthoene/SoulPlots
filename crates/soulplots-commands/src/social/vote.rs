//! What `like` and `dislike` share.

use soulkit::command::kind::Choice;
use soulkit::command::run::{Answer, Call};
use soulkit::message::Message;

use super::{rating, score};
use crate::access::{self, Spot};
use crate::{SoulPlots, begin, look};

/// What can stand behind the command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vote {
    Next,
    Purge,
}

pub const VOTE: Choice<Vote> = Choice(&[(&["next"], Vote::Next), (&["purge"], Vote::Purge)]);

/// Rates a plot with the points at this place of [`score::LIKES`].
pub fn run(
    call: &Call<'_, SoulPlots>,
    plot: Option<Spot>,
    what: Option<Vote>,
    done: &'static str,
    which: usize,
) -> Answer<SoulPlots> {
    let (caller, player) = (call.caller(), call.player()?);
    if !call.own().settings.ratings.use_likes {
        return Err(Message::new("social.like.points").into());
    }
    if what == Some(Vote::Next) {
        return rating::next(call);
    }
    let spot = access::spot(caller, plot)?;
    if what == Some(Vote::Purge) {
        return rating::purge(caller, spot);
    }
    access::area(&call.own().view, spot)?;
    rating::give(caller, spot, player, &[score::LIKES[which]])?;
    Ok(look::done(Message::new(done).arg(begin::name(caller, spot))).into())
}
