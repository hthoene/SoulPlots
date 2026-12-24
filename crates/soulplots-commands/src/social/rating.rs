//! Rating a plot, which `rate`, `like` and `dislike` share.

use soulkit::command::run::{Answer, Call};
use soulkit::command::{Failure, Outcome};
use soulkit::message::Message;
use soulplots_core::flag;
use soulplots_core::plot::{Plot, Rating, Standing};
use soulplots_core::view::Area;

use super::score;
use crate::access::{self, Spot};
use crate::find::own;
use crate::{Asker, SoulPlots, arrive, ask, look};

/// Deletes the ratings of a plot.
const PURGE: &str = "soulplots.admin.command.rate";

/// An error if a player cannot rate a plot.
pub fn check(caller: Asker<'_>, area: &Area, spot: Spot, player: u128) -> Result<(), Message> {
    let (_, plot) = access::owned(area, spot.id)?;
    let id = || look::value(spot.id.to_string());
    if plot.is_owner(player) {
        return Err(Message::new("social.rate.own"));
    }
    if caller.own().settings.done.required_for_ratings && !plot.flags.has(flag::DONE) {
        return Err(Message::new("social.rate.not-done").arg(id()));
    }
    if has_rated(plot, player) {
        return Err(Message::new("social.rate.already").arg(id()));
    }
    Ok(())
}

fn has_rated(plot: &Plot, player: u128) -> bool {
    let ratings = plot.more().map_or(&[][..], |more| &more.ratings);
    ratings.iter().any(|rating| rating.player == player)
}

/// Puts a rating down, once and for good.
pub fn give(caller: Asker<'_>, spot: Spot, player: u128, points: &[u8]) -> Result<(), Failure> {
    let rating = Rating {
        player,
        points: points.into(),
    };
    check(
        caller,
        access::area(&caller.own().view, spot)?,
        spot,
        player,
    )?;
    let shown: Vec<_> = points.iter().map(ToString::to_string).collect();
    ask::others(caller, "rate", spot, &[("points", shown.join(","))])?;
    caller.own().change(|view| {
        check(caller, access::area(view, spot)?, spot, player)?;
        let area = view.area_mut(spot.area).ok_or_else(access::no_area)?;
        let (number, _) = access::owned(area, spot.id)?;
        let edit = |plot: &mut Plot| plot.edit_more(|more| more.ratings.push(rating));
        let changed = area.plots.change(number, edit);
        changed.map_err(|why| access::refused(&why, area))
    })?;
    Ok(())
}

/// Deletes all ratings of a plot.
pub fn purge(caller: Asker<'_>, spot: Spot) -> Answer<SoulPlots> {
    access::needs(caller, PURGE)?;
    caller.own().change(|view| {
        let area = view.area_mut(spot.area).ok_or_else(access::no_area)?;
        let (number, plot) = access::owned(area, spot.id)?;
        if !score::is_rated(plot) {
            return Err(Message::new("social.rate.none"));
        }
        let edit = |plot: &mut Plot| plot.edit_more(|more| more.ratings.clear());
        let changed = area.plots.change(number, edit);
        changed.map_err(|why| access::refused(&why, area))
    })?;
    let id = look::value(look::typed(&caller.own().view, spot));
    Ok(look::done(Message::new("social.rate.purged").arg(id)).into())
}

/// Leads to a plot the player has not rated yet, the best ones first. Whoever stands on one of them
/// gets the one behind it.
pub fn next(call: &Call<'_, SoulPlots>) -> Answer<SoulPlots> {
    let player = call.player()?;
    let here = access::spot(call.caller(), None).ok();
    // Looks at every plot there is.
    Ok(Outcome::later(move |caller: Asker<'_>| {
        let view = &caller.own().view;
        let mut found: Vec<(Spot, Option<&Plot>)> = Vec::new();
        for (number, area) in view.areas().filter(|(_, area)| area.is_open) {
            for (_, plot) in area.plots.iter() {
                let id = plot.id();
                let spot = Spot { area: number, id };
                let is_open = plot.standing(player) != Standing::Denied
                    && area.rules.flags.is_on(&plot.flags, flag::UNTRUSTED_VISIT);
                if is_open && check(caller, area, spot, player).is_ok() {
                    found.push((spot, Some(plot)));
                }
            }
        }
        found.sort_by_key(|(spot, plot)| (plot.map(|plot| plot.claimed_ms), spot.area, spot.id));
        score::best_first(&mut found);
        let place = found.iter().position(|(spot, _)| Some(*spot) == here);
        let next = place.map_or(0, |place| (place + 1) % found.len());
        let next = found.get(next).filter(|(spot, _)| Some(*spot) != here);
        let (spot, _) = next.ok_or_else(|| Message::new("social.rate.no-more"))?;
        let area = access::area(view, *spot)?;
        let to = arrive::home(area, spot.id, player);
        Ok(own::travel(caller, player, to, *spot)?)
    }))
}
