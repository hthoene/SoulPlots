//! `/plot buy`: buys a plot that is for sale.

use soulkit::arguments;
use soulkit::command::{Before, Outcome};
use soulkit::message::Message;
use soulplots_core::flag::{self, Value};
use soulplots_core::grid::PlotId;
use soulplots_core::plot::Plot;
use soulplots_core::set::PlotNo;
use soulplots_core::view::Area;

use super::allowed::{self, Wish};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, Effect, PLOT, SoulPlots, begin, look, pay};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

/// What is sold.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Offer {
    seller: u128,
    price: f64,
    lots: usize,
}

pub const COMMAND: Command = Command::new(&["buy"], "soulplots.buy", |given, call| {
    let (caller, player) = (call.caller(), call.player()?);
    let spot = access::spot(caller, Input::read(given)?.plot)?;
    let area = access::area(&call.own().view, spot)?;
    let (_, offer) = offer(area, spot.id, player)?;
    if pay::prices(caller, area).is_none() {
        return Err(Message::new("claim.buy.no-economy").into());
    }
    let wish = Wish {
        player,
        area: spot.area,
        plot: spot.id,
        count: offer.lots,
        seller: Some((offer.seller, offer.price)),
        command: "buy",
        more: vec![("price", offer.price.to_string())],
    };
    allowed::obtain(
        caller,
        &wish,
        move |view| {
            let (number, now) = self::offer(access::area(view, spot)?, spot.id, player)?;
            if now != offer {
                return Err(Message::new("access.changed"));
            }
            let given = view.give(spot.area, number, player, Some(player));
            given.map_err(|why| begin::refused(&why, view, spot))?;
            let area = view.area_mut(spot.area).ok_or_else(access::no_area)?;
            let changed = area.plots.change(number, |plot| plot.flags.remove(flag::PRICE));
            changed.map_err(|why| access::refused(&why, area))
        },
        move |caller, (), more| {
            let id = begin::name(caller, spot);
            let bank = caller.own().server.bank();
            let price = bank.map_or_else(String::new, |bank| bank.shown(offer.price));
            let told = Message::new("claim.buy.sold")
                .arg(look::player(caller, player))
                .arg(id.clone())
                .arg(look::value(price));
            let mut online = caller.players().into_iter();
            let is_there = online.any(|online| online.id == offer.seller);
            let mut lines = vec![look::done(Message::new("claim.done").arg(id))];
            lines.extend(more);
            Ok(Outcome::Own(Effect::Tell {
                lines,
                others: is_there.then_some((offer.seller, told)).into_iter().collect(),
            }))
        },
    )
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("claim.buy");

/// What a plot is sold for, or why this player cannot buy it.
fn offer(area: &Area, id: PlotId, player: u128) -> Result<(PlotNo, Offer), Message> {
    let (number, plot) = access::at_rest(area, id)?;
    let named = |key: &'static str| Message::new(key).arg(look::value(id.to_string()));
    if plot.is_owner(player) {
        return Err(named("claim.yours"));
    }
    let price = match plot.flags.value(flag::PRICE) {
        Some(Value::Decimal(price)) if price.get() > 0.0 && !plot.is_of_server() => price.get(),
        _ => return Err(named("claim.buy.not-for-sale")),
    };
    let seller = only_owner(plot).ok_or_else(|| named("claim.buy.several"))?;
    let lots = plot.lots().len();
    Ok((
        number,
        Offer {
            seller,
            price,
            lots,
        },
    ))
}

fn only_owner(plot: &Plot) -> Option<u128> {
    let mut owners = plot.owners();
    owners.next().filter(|_| owners.next().is_none())
}
