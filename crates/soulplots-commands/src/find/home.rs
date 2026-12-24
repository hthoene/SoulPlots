//! `/plot home`: goes to one's own plot.

use soulkit::arguments;
use soulkit::command::caller::Sender;
use soulkit::command::kind::Kind;
use soulkit::command::{Caller, Fault, Offers, Optional};
use soulkit::message::Message;
use soulplots_core::view::AreaNo;

use super::own;
use crate::access;
use crate::kind::{OneArea, OneOfSeveral, OnePlot};
use crate::{Command, PLOT, SoulPlots, look};

/// One of the sender's plots: by number, name or id.
#[derive(Debug)]
struct OwnPlot;

impl Kind<SoulPlots> for OwnPlot {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        OneOfSeveral.suggest(caller, offers);
        let Sender::Player(player) = caller.sender() else {
            return;
        };
        for (_, plot) in caller.own().view.plots_of(player) {
            if let Some(name) = plot.alias() {
                offers.add(name);
            }
        }
        OnePlot.suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("find.kind.own")
    }
}

arguments! {
    struct Input for SoulPlots {
        area: Option<AreaNo> = Optional(OneArea),
        plot: Option<String> = Optional(OwnPlot),
    }
}

pub const COMMAND: Command = Command::new(&["home", "h"], "soulplots.home", |given, call| {
    let input = Input::read(given)?;
    let (caller, player) = (call.caller(), call.player()?);
    let plots = own::plots_of(call.own(), player, input.area);
    let none = || match input.area {
        Some(_) => Message::new("find.home.none-there"),
        None => Message::new("find.home.none").arg(look::runs(
            look::value("/plot auto"),
            "/plot auto",
            Message::new("find.home.get-one"),
        )),
    };
    let Some(text) = &input.plot else {
        return own::visit(caller, player, own::pick(&plots, None, none)?);
    };
    // A name can be a number with letters behind it, never a number alone.
    if let Ok(which) = OneOfSeveral.parse(text, caller) {
        return own::visit(caller, player, own::pick(&plots, Some(which), none)?);
    }
    let not_yours = || Message::new("find.home.not-yours").arg(look::value(&**text));
    let is_called = |name: &str| name.to_lowercase() == text.to_lowercase();
    let mut named = plots.iter();
    let named = named.find(|(_, plot)| plot.alias().is_some_and(is_called));
    let spot = match named {
        Some((spot, _)) => *spot,
        None if OnePlot::is_one(text) => {
            let spot = access::spot(caller, Some(OnePlot.parse(text, caller)?))?;
            let is_it = |(own, _): &&(access::Spot, _)| *own == spot;
            plots.iter().find(is_it).ok_or_else(not_yours)?.0
        }
        None => return Err(not_yours().into()),
    };
    own::visit(caller, player, spot)
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("find.home");

