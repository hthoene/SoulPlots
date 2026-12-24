//! Claiming a plot for a player.

use std::sync::Arc;

use soulkit::command::Outcome;
use soulkit::message::Message;
use soulplots_core::view::{AreaNo, WorkNo};

use super::by::{By, Rights, Sent};
use super::reply::{Refusal, Reply};
use crate::access::{self, Spot};
use crate::claim::{self, Getting, Size, Wish};
use crate::{Asker, merge, pay};

/// A plot for a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claim {
    /// Who gets it.
    pub player: u128,
    /// Which one.
    pub plots: Plots,
    /// Leaves limit and price away. Only then the player need not be in the game.
    pub is_free: bool,
}

/// Which plots somebody gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plots {
    /// This one.
    At(Spot),
    /// The next free ones in an area, joined if they are several.
    Next(AreaNo, Size),
}

/// Claims plots as `/plot claim` and `/plot auto` do, for `plugin`, and answers which one, of several
/// the lowest. Nobody is teleported. If the area joins what is claimed with the plots beside it,
/// that happens here as well; whether it does changes nothing about the claim.
pub fn claim(caller: Asker<'_>, plugin: &Arc<str>, claim: Claim) -> Result<Reply<Spot>, Refusal> {
    let Claim { player, .. } = claim;
    let by = By {
        plugin: Arc::clone(plugin),
        player: Some(player),
    };
    let rights = if claim.is_free {
        Rights::All
    } else {
        // Of nobody else the server knows how many plots they can have.
        if !caller.players().iter().any(|online| online.id == player) {
            return Err(Message::new("claim.offline").into());
        }
        Rights::Of(player)
    };
    let sent = Sent {
        caller,
        by: &by,
        rights,
    };
    match claim.plots {
        Plots::At(spot) => {
            let spot = access::spot(&sent, Some(spot))?;
            let (wish, change) = claim::one(&sent, player, spot, None)?;
            get(&sent, spot, &wish, change)
        }
        Plots::Next(area, size) => {
            if size.0.contains(&0) {
                return Err(Message::new("claim.not-size").into());
            }
            let (spot, wish, change) = claim::next(&sent, player, area, size, None)?;
            get(&sent, spot, &wish, change)
        }
    }
}

fn get(
    sent: &Sent<'_>,
    spot: Spot,
    wish: &Wish,
    change: impl Getting,
) -> Result<Reply<Spot>, Refusal> {
    let agreed = claim::agree(sent, wish)?;
    let player = wish.player;
    if agreed.deal.amount <= 0.0 {
        let (work, _) = agreed.make(sent, change)?;
        return Ok(joined(sent, spot, player, work));
    }
    Ok(sent.by.later(sent.rights, move |sent| {
        let make = || agreed.make(sent, change);
        let ((work, _), _) = pay::paid(sent, &agreed.deal, make)?;
        match joined(sent, spot, player, work) {
            Reply::Now(spot) => Ok(spot),
            Reply::Later(job) => job(sent.caller),
        }
    }))
}

/// Joins it with the player's plots beside it, if the area does that.
fn joined(sent: &Sent<'_>, spot: Spot, player: u128, work: Option<WorkNo>) -> Reply<Spot> {
    let nothing = Outcome::Reply(Vec::new());
    match merge::beside(sent, spot, player, work, nothing) {
        // Joining costs something, too.
        Outcome::Later(job) => sent.by.later(sent.rights, move |sent| {
            // The plot is claimed, whatever comes of this.
            let _ = job(sent);
            Ok(spot)
        }),
        _ => Reply::Now(spot),
    }
}
