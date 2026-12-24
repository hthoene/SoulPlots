//! `/plot visit`: goes to a plot, by its id, its name, or that of its owner.

use soulkit::arguments;
use soulkit::command::caller::Sender;
use soulkit::command::kind::Kind;
use soulkit::command::players::NoPlayer;
use soulkit::command::{Caller, Fault, Offers, Optional, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::plot::Plot;
use soulplots_core::view::AreaNo;

use super::own;
use crate::access::{self, Spot};
use crate::kind::{OneArea, OneOfSeveral, OnePlot, Which};
use crate::{Asker, Command, PLOT, SoulPlots, look};

/// A plot by its id or name, or a player.
#[derive(Debug)]
struct Whither;

impl Kind<SoulPlots> for Whither {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        for player in caller.players() {
            offers.add(&player.name);
        }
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
        Message::new("find.kind.whither")
    }
}

arguments! {
    struct Input for SoulPlots {
        plot: String = Required(Whither),
        area: Option<AreaNo> = Optional(OneArea),
        number: Option<Which> = Optional(OneOfSeveral),
    }
}

pub const COMMAND: Command = Command::new(
    &["visit", "v", "tp", "teleport", "goto", "warp"],
    "soulplots.visit",
    |given, call| {
        let input = Input::read(given)?;
        let (caller, player) = (call.caller(), call.player()?);
        let (area, number) = (input.area, input.number);
        if let Some(spot) = by_plot(caller, &input.plot, area)? {
            return own::visit(caller, player, spot);
        }
        if let Some(owner) = caller.player(&input.plot) {
            return visit_one_of(caller, player, (owner.id, &owner.name), area, number);
        }
        Ok(Outcome::later(move |caller| {
            let found = caller.find_player(&input.plot);
            let owner = found.map_err(|why| {
                let key = match why {
                    NoPlayer::Unknown => "find.visit.unknown",
                    NoPlayer::NoAnswer => "find.visit.no-answer",
                };
                Message::new(key).arg(look::value(&*input.plot))
            })?;
            visit_one_of(caller, player, (owner.id, &input.plot), area, number)
        }))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("find.visit");

/// A plot by its id or name; `None` if it can only be a player.
fn by_plot(
    caller: Asker<'_>,
    text: &str,
    area: Option<AreaNo>,
) -> Result<Option<Spot>, Message> {
    let view = &caller.own().view;
    if OnePlot::is_one(text) {
        let spot = match area.and_then(|area| view.area(area)) {
            Some(area) => OnePlot.parse(&format!("{};{text}", area.name), caller),
            None => OnePlot.parse(text, caller),
        };
        let spot = spot.map_err(|fault| fault.what)?;
        return access::spot(caller, Some(spot)).map(Some);
    }
    let here = area.or_else(|| access::area_here(caller));
    let others = view.areas().map(|(number, _)| number);
    let others = others.filter(|other| area.is_none() && Some(*other) != here);
    Ok(here.into_iter().chain(others).find_map(|area| {
        let plots = &view.area(area)?.plots;
        let id = plots.named(text).and_then(|plot| plots.get(plot))?.id();
        Some(Spot { area, id })
    }))
}

fn visit_one_of(
    caller: Asker<'_>,
    player: u128,
    (owner, name): (u128, &str),
    area: Option<AreaNo>,
    number: Option<Which>,
) -> soulkit::command::run::Answer<SoulPlots> {
    let plots: Vec<(Spot, &Plot)> = own::plots_of(caller.own(), owner, area);
    let none = || Message::new("find.visit.none").arg(look::value(name));
    let spot = own::pick(&plots, number, none)?;
    own::visit(caller, player, spot)
}
