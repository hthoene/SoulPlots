//! `/plot claim`: takes a plot nobody owns.

use soulkit::arguments;
use soulkit::command::{Before, Optional};
use soulkit::message::Message;
use soulplots_core::plot::Plot;
use soulplots_core::view::View;

use super::allowed::{self, Getting, Wish};
use super::done;
use super::schematic::{self, OneOfArea};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, begin, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        schematic: Option<String> = Optional(OneOfArea),
    }
}

pub const COMMAND: Command = Command::new(&["claim", "c"], "soulplots.claim", |given, call| {
    let caller = call.caller();
    let player = call.player()?;
    let input = Input::read(given)?;
    let spot = access::spot(caller, input.plot)?;
    let (wish, change) = one(caller, player, spot, input.schematic.as_deref())?;
    let cause = call.own().settings.teleport.on_claim.then_some("claim");
    allowed::obtain(caller, &wish, change, move |caller, work, more| {
        done(caller, player, (spot, work), cause, more)
    })
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("claim.claim");

/// What a player wishes who claims this plot, and the change that gives it to them, if nothing but
/// limit, money and other plugins can keep them from it.
pub fn one(
    caller: Asker<'_>,
    player: u128,
    spot: Spot,
    schematic: Option<&str>,
) -> Result<(Wish, impl Getting + use<>), Message> {
    let seen = caller.own();
    let area = access::area(&seen.view, spot)?;
    let id = Message::from(spot.id.to_string());
    if let Ok((_, plot)) = access::owned(area, spot.id) {
        return Err(if plot.is_owner(player) {
            Message::new("claim.yours").arg(id)
        } else if plot.is_of_server() {
            Message::new("claim.of-server").arg(id)
        } else {
            let owners = Message::listed(plot.owners().map(|owner| look::player(caller, owner)));
            Message::new("claim.taken").arg(id).arg(owners)
        });
    }
    if !allowed::within_border(caller, spot.area)?.has(spot.id) {
        return Err(Message::new("claim.beyond").arg(id));
    }
    allowed::is_invited(&seen.view, spot, player)?;
    let schematic = schematic::chosen(caller, spot.area, schematic)?;
    let asked = begin::asked(caller);
    let plot = Plot::new(spot.id, player, seen.server.now_ms());
    let wish = Wish {
        player,
        area: spot.area,
        plot: spot.id,
        count: 1,
        seller: None,
        command: "claim",
        more: schematic
            .clone()
            .map(|name| ("schematic", name))
            .into_iter()
            .collect(),
    };
    let change = move |view: &mut View| {
        allowed::is_invited(view, spot, player)?;
        allowed::insert(view, spot, plot, Some(player))?;
        schematic::put(view, spot, schematic.as_deref(), asked)
    };
    Ok((wish, change))
}
