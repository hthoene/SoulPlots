//! `/plot delete`: gives up a plot and everything on it.

use soulkit::arguments;
use soulkit::command::Before;
use soulkit::message::Message;
use soulplots_core::plot::Plot;
use soulplots_core::view::Area;

use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::pay::{self, Deal};
use crate::{Asker, Command, PLOT, SoulPlots, begin, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(
    &["delete", "dispose", "del"],
    "soulplots.delete",
    |given, call| {
        let caller = call.caller();
        let spot = access::spot(caller, Input::read(given)?.plot)?;
        let right = access::manage(caller, spot, "soulplots.admin.command.delete")?;
        let [sure, begun] = if access::area(&call.own().view, spot)?.is_wild() {
            ["claim.delete.sure-wild", "claim.delete.begun-wild"]
        } else {
            ["claim.delete.sure", "claim.delete.begun"]
        };
        let sure = Message::new(sure).arg(begin::name(caller, spot));
        begin::sure(caller, &call.agreement(), spot, sure)?;
        let trips = if call.own().settings.teleport.on_delete {
            begin::empty(caller, spot)?
        } else {
            Vec::new()
        };
        let area = access::area(&call.own().view, spot)?;
        let (_, plot) = access::owned(area, spot.id)?;
        let deals = proceeds(caller, spot, area, plot)?;
        pay::reward(
            caller,
            deals,
            move |caller| {
                begin::work(caller, spot, right, ("delete", &[]), |view, plot, by| {
                    view.delete(spot.area, plot, by)
                })
            },
            move |caller, more| {
                let id = begin::name(caller, spot);
                let line = look::done(Message::new(begun).arg(id));
                Ok(pay::with(begin::answer(line, trips), more))
            },
        )
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("claim.delete");

/// What the owners get for a plot: each one for their own parts of it.
fn proceeds(
    caller: Asker<'_>,
    spot: Spot,
    area: &Area,
    plot: &Plot,
) -> Result<Vec<Deal>, Message> {
    let Some(prices) = pay::prices(caller, area) else {
        return Ok(Vec::new());
    };
    let view = &caller.own().view;
    let deal = |owner: u128| {
        let has = view.plots_of(owner).filter(|(area, _)| *area == spot.area);
        let own = |plot: &Plot| plot.lots().iter().filter(|lot| lot.owner() == owner).count();
        let has = has.map(|(_, plot)| own(plot)).sum();
        let each = prices.sell.of(has).map_err(|_| Message::new("pay.no-price"))?;
        #[allow(clippy::cast_precision_loss, reason = "nobody has that many plots")]
        let amount = each * own(plot) as f64;
        Ok(Deal {
            from: None,
            to: Some(owner),
            amount,
            command: "delete",
            area: spot.area,
            plot: Some(spot.id),
        })
    };
    plot.owners().map(deal).collect()
}
