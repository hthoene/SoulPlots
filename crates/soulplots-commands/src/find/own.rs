//! The plots of a player in the order in which they are counted, and the right to go to one.

use soulkit::command::Failure;
use soulkit::command::run::Outcome;
use soulkit::message::Message;
use soulplots_core::flag;
use soulplots_core::plot::{Plot, Standing};
use soulplots_core::settings::Teleport;
use soulplots_core::view::{AreaNo, View};

use crate::access::{self, Spot};
use crate::kind::Which;
use crate::{Asker, Effect, Seen, SoulPlots, arrive, look};

/// Enters plots although denied there.
const DENIED: &str = "soulplots.admin.entry.denied";
/// Visits plots that take no strangers.
const UNTRUSTED: &str = "soulplots.admin.visit.untrusted";

/// The plots of a player, the oldest first, in one area or in all open ones. A merged one counts
/// once.
pub fn plots_of(seen: &Seen, player: u128, area: Option<AreaNo>) -> Vec<(Spot, &Plot)> {
    in_order(&seen.view, &seen.settings.teleport, player, area)
}

/// The same for whoever is no command.
pub fn in_order<'a>(
    view: &'a View,
    ways: &Teleport,
    player: u128,
    area: Option<AreaNo>,
) -> Vec<(Spot, &'a Plot)> {
    let is_meant = |(number, plot): &(AreaNo, &Plot)| {
        area.is_none_or(|area| area == *number)
            && view.area(*number).is_some_and(|area| area.is_open)
            && (ways.visit_merged_owners || plot.lots()[0].owner() == player)
    };
    let plots = view.plots_of(player).filter(is_meant);
    let mut plots: Vec<_> = plots
        .map(|(area, plot)| {
            (
                Spot {
                    area,
                    id: plot.id(),
                },
                plot,
            )
        })
        .collect();
    let world = |spot: Spot| {
        let area = view.area(spot.area);
        area.filter(|_| ways.per_world_visit)
            .map(|area| &area.world)
    };
    plots.sort_by_key(|(spot, plot)| (world(*spot), plot.claimed_ms, spot.area, spot.id));
    plots
}

/// One of these plots, or why there is none.
pub fn pick(
    plots: &[(Spot, &Plot)],
    which: Option<Which>,
    none: impl FnOnce() -> Message,
) -> Result<Spot, Message> {
    if plots.is_empty() {
        return Err(none());
    }
    let found = which.unwrap_or(Which::Number(1)).of(plots);
    let found = found.ok_or_else(|| Message::new("find.only").arg(look::value(plots.len())))?;
    Ok(found.0)
}

/// Whether a player may go to a plot, whoever owns it.
pub fn may_visit(caller: Asker<'_>, player: u128, spot: Spot) -> Result<(), Message> {
    let area = access::area(&caller.own().view, spot)?;
    let Ok((_, plot)) = access::owned(area, spot.id) else {
        return access::needs(caller, "soulplots.visit.unowned");
    };
    let standing = plot.standing(player);
    let id = || look::value(spot.id.to_string());
    if standing == Standing::Denied && !access::may(caller, DENIED) {
        return Err(Message::new("find.denied").arg(id()));
    }
    let takes_strangers = area.rules.flags.is_on(&plot.flags, flag::UNTRUSTED_VISIT);
    let is_stranger = matches!(standing, Standing::Guest | Standing::Denied);
    if is_stranger && !takes_strangers && !access::may(caller, UNTRUSTED) {
        return Err(Message::new("find.no-strangers").arg(id()));
    }
    access::needs(
        caller,
        match standing {
            Standing::Owner => "soulplots.visit.owned",
            Standing::Added | Standing::Trusted => "soulplots.visit.shared",
            Standing::Guest | Standing::Denied => "soulplots.visit.other",
        },
    )
}

/// Takes the sender to a plot if they may go there.
pub fn visit(caller: Asker<'_>, player: u128, spot: Spot) -> Result<Outcome<SoulPlots>, Failure> {
    may_visit(caller, player, spot)?;
    let area = access::area(&caller.own().view, spot)?;
    let to = arrive::home(area, spot.id, player);
    Ok(travel(caller, player, to, spot)?)
}

/// Takes the sender to a plot if no other plugin refuses it, and says so if that needs time.
pub fn travel(
    caller: Asker<'_>,
    player: u128,
    to: arrive::Goal,
    spot: Spot,
) -> Result<Outcome<SoulPlots>, Message> {
    Ok(sets_out(arrive::go(caller, player, to, spot, "command")?))
}

/// Takes the sender somewhere, and says so if that needs time.
pub fn sets_out(trip: arrive::Trip) -> Outcome<SoulPlots> {
    let mut lines = Vec::new();
    if trip.delay > 0 {
        lines.push(Message::new("find.stand-still").arg(look::value(trip.delay.to_string())));
    }
    let trips = vec![trip];
    Outcome::Own(Effect::Travel { lines, trips })
}
