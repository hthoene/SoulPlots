//! `/plot music`: the disc that plays on a plot, from a menu.

use soulkit::arguments;
use soulkit::command::kind::Kind;
use soulkit::command::{Before, Caller, Fault, Offers, Optional, Outcome};
use soulkit::message::Message;
use soulplots_core::flag::{self, Value};

use super::change_as;
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Button, Command, Effect, PLOT, SoulPlots, look};

/// For the plots of others.
const OTHER: &str = "soulplots.admin.music.other";
/// How the names of all discs begin.
const DISC: &str = "music_disc_";
/// Turns the music off, as the value of the flag would be without it.
const NONE: &str = "none";
/// What that looks like in the menu.
const NOTHING: &str = "minecraft:barrier";

/// A disc with or without the beginning all have.
#[derive(Debug)]
struct OneDisc;

impl Kind<SoulPlots> for OneDisc {
    type Value = Option<String>;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulPlots>) -> Result<Self::Value, Fault> {
        let typed = text.to_ascii_lowercase();
        if typed == NONE {
            return Ok(None);
        }
        let name = typed.strip_prefix("minecraft:").unwrap_or(&typed);
        let name = name.strip_prefix(DISC).unwrap_or(name);
        let mut discs = caller.own().server.discs().into_iter();
        let found = discs.find(|disc| short(disc) == name);
        let unknown = || Message::new("flag.music.unknown").arg(look::value(text));
        found.map(Some).ok_or_else(|| Fault::all(text, unknown()))
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let discs = caller.own().server.discs();
        for disc in &discs {
            offers.add(short(disc));
        }
        offers.add(NONE);
    }

    fn explain(&self) -> Message {
        Message::new("flag.music.disc")
    }
}

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        disc: Option<Option<String>> = Optional(OneDisc),
    }
}

pub const COMMAND: Command = Command::new(&["music"], "soulplots.music", |given, call| {
    let input = Input::read(given)?;
    let caller = call.caller();
    let spot = access::spot(caller, input.plot)?;
    access::manage(caller, spot, OTHER)?;
    if let Some(disc) = input.disc {
        return change_as(caller, spot, OTHER, &flag::MUSIC.into(), |_| {
            Ok(disc.map(|disc| Value::Text(disc.into())))
        });
    }
    call.player()?;
    let id = look::typed(&call.own().view, spot);
    let button = |item: String, name: Message, word: &str| Button {
        item,
        name,
        lore: Vec::new(),
        line: format!("/plot {id} music {word}"),
    };
    let discs = call.own().server.discs().into_iter();
    let discs = discs.map(|disc| {
        let name = short(&disc).replace('_', " ");
        button(format!("minecraft:{disc}"), look::value(name), short(&disc))
    });
    let nothing = Message::new("flag.music.none");
    let nothing = button(NOTHING.to_owned(), nothing, NONE);
    Ok(Outcome::Own(Effect::Menu {
        title: Message::new("flag.music.menu").arg(id.clone()),
        buttons: discs.chain([nothing]).collect(),
    }))
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("flag.music");

fn short(disc: &str) -> &str {
    disc.strip_prefix(DISC).unwrap_or(disc)
}
