//! Who may come and go.

use super::at::{At, Ground};
use crate::decide::Why;
use crate::flag;
use crate::plot::Standing;
use crate::view::View;

/// How somebody gets to another place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// On foot, riding, or with something thrown or eaten, which counts like going there.
    Step,
    /// At once, because a command, a plugin or a spectator's menu says so.
    Teleport,
    /// Through a portal.
    Portal,
}

/// Whether a player may get from one place to the other. `from` is `None` if nobody knows it.
/// Moving inside a plot is never refused, not even to whoever is denied there: they are
/// [brought out](may_stay).
#[inline]
pub fn enter(view: &View, from: Option<At>, to: At, how: How, player: u128) -> Result<(), Why> {
    let there = Ground::of(view, &to);
    let here = from.and_then(|from| Ground::of(view, &from));
    if how == How::Portal && here.is_some_and(|here| here.is_on(flag::DENY_PORTAL_TRAVEL)) {
        return Err(Why::Flag(flag::DENY_PORTAL_TRAVEL));
    }
    if let Some(there) = &there {
        border(there, from, to)?;
    }
    if from.is_some() && here.map(|here| here.here) == there.map(|there| there.here) {
        return Ok(());
    }
    // A command gets out of everywhere, or nobody could ever help.
    if how != How::Teleport
        && let Some(here) = here
        && here.plot.is_some()
        && here.is_on(flag::DENY_EXIT)
        && here.standing(player) != Standing::Owner
    {
        return Err(Why::Flag(flag::DENY_EXIT));
    }
    let Some(there) = there else {
        return Ok(());
    };
    let is_from_elsewhere = here.is_none_or(|here| here.here.area != there.here.area);
    if !there.area.is_open && is_from_elsewhere {
        return Err(Why::Closed);
    }
    let Some((number, _)) = there.plot else {
        return Ok(());
    };
    let standing = there.standing(player);
    if standing == Standing::Denied {
        return Err(Why::Denied(number));
    }
    if how == How::Teleport
        && let Some(group) = there.choice(flag::DENY_TELEPORT)
        && is_in(standing, group)
    {
        return Err(Why::Flag(flag::DENY_TELEPORT));
    }
    Ok(())
}

/// Whether a player may stay where they are, however they got there.
pub fn may_stay(view: &View, at: At, player: u128) -> Result<(), Why> {
    let denied = Ground::of(view, &at).and_then(|here| {
        let (number, plot) = here.plot?;
        (plot.standing(player) == Standing::Denied).then_some(number)
    });
    denied.map_or(Ok(()), |plot| Err(Why::Denied(plot)))
}

/// Nobody goes beyond the border of an area, but whoever is outside may come back.
#[inline]
fn border(there: &Ground<'_>, from: Option<At>, to: At) -> Result<(), Why> {
    let Some(border) = there.area.border() else {
        return Ok(());
    };
    let away = |at: At| {
        // The border runs between -1 and 0 blocks alike.
        let along = |at: i32| if at < 0 { !at } else { at };
        along(at.block.x).max(along(at.block.z))
    };
    let was = from.filter(|from| from.world == to.world).map(away);
    if away(to) >= border && was.is_none_or(|was| away(to) > was) {
        Err(Why::Border)
    } else {
        Ok(())
    }
}

/// Whether somebody belongs to a group of the flag `deny-teleport`.
fn is_in(standing: Standing, group: &str) -> bool {
    use Standing::{Added, Denied, Guest, Owner, Trusted};
    match group {
        "members" => matches!(standing, Added | Trusted),
        "nonmembers" => matches!(standing, Guest | Denied),
        "trusted" => standing == Trusted,
        "nontrusted" => matches!(standing, Added | Guest | Denied),
        "nonowners" => standing != Owner,
        _ => false,
    }
}
