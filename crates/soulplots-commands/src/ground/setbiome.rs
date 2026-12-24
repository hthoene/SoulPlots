//! `/plot setbiome`: gives a plot another biome.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::kind::Kind;
use soulkit::command::{Before, Caller, Fault, Offers, Optional};
use soulkit::message::Message;
use soulplots_core::view::WorkNo;
use soulplots_core::work::Ordered;

use crate::access::{self, Right, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, begin, look};

/// A biome by its name.
#[derive(Debug)]
struct OneBiome;

/// The names of all biomes, those of the game without `minecraft:`.
fn names(caller: Asker<'_>) -> Vec<String> {
    let tables = caller.own().server.tables();
    let short = |name: &str| name.strip_prefix("minecraft:").unwrap_or(name).to_owned();
    let names = tables.map(|tables| tables.biomes.names().iter().map(|name| short(name)).collect());
    let mut names: Vec<_> = names.unwrap_or_default();
    names.sort_unstable();
    names
}

/// The name of a biome as it is kept, if there is one like this.
fn known(caller: Asker<'_>, text: &str) -> Result<String, Message> {
    let name = text.to_ascii_lowercase();
    let tables = caller.own().server.tables();
    let is_known = tables.is_some_and(|tables| tables.biomes.find(&name).is_some());
    let unknown = || Message::new("ground.setbiome.unknown").arg(look::value(text));
    is_known.then_some(name).ok_or_else(unknown)
}

impl Kind<SoulPlots> for OneBiome {
    type Value = String;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        known(caller, text).map_err(|why| Fault::all(text, why))
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        for name in names(caller) {
            offers.add(&name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("ground.kind.biome")
    }
}

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        biome: Option<String> = Optional(OneBiome),
    }
}

pub const COMMAND: Command = Command::new(
    &["setbiome", "biome", "sb", "setb", "b", "set biome"],
    "soulplots.set.biome",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let Some(biome) = input.biome else {
            let names = look::list(names(caller).into_iter().map(Message::text));
            return Ok(Message::new("ground.setbiome.all").arg(names).into());
        };
        let spot = access::spot(caller, input.plot)?;
        let right = access::manage(caller, spot, "soulplots.admin.command.setbiome")?;
        set_biome(caller, spot, right, &biome, None)?;
        let line = Message::new("ground.setbiome.begun").arg(begin::name(caller, spot));
        Ok(look::done(line.arg(look::value(biome))).into())
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("ground.setbiome");

/// Begins it, if there is such a biome and other plugins allow it.
pub fn set_biome(
    caller: Asker<'_>,
    spot: Spot,
    right: Right,
    biome: &str,
    order: Option<&Arc<Ordered>>,
) -> Result<WorkNo, Message> {
    let biome = known(caller, biome)?;
    let more = [("biome", biome.clone())];
    let what = ("biome", &more[..]);
    begin::ordered(caller, spot, right, what, order, |view, plot, by| {
        view.set_biome(spot.area, plot, &biome, by)
    })
}
