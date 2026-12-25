//! How the parts of an answer look. Commands say what a part is, never how it looks; this is the
//! one place that ties the two together.

use soulkit::command::players::KnownPlayer;
use soulkit::message::{Click, Message, Tone};
use soulplots_core::view::View;

use crate::Asker;
use crate::access::Spot;

/// A value that stands alone. As an argument of a text it is one by itself.
pub fn value(value: impl Into<Message>) -> Message {
    value.into().tone(Tone::Value)
}

/// Something that did not work although the rest did.
pub fn error(line: Message) -> Message {
    line.tone(Tone::Error)
}

/// The id of a plot as one would type it: with its area if there are several.
pub fn typed(view: &View, spot: Spot) -> String {
    let is_only = view.areas().nth(1).is_none();
    match view.area(spot.area) {
        Some(area) if !is_only => format!("{};{}", area.name, spot.id),
        _ => spot.id.to_string(),
    }
}

/// Runs a command that only shows something or takes one there, at a click, and says what it does.
pub fn runs(part: impl Into<Message>, command: impl Into<String>, explained: Message) -> Message {
    let part = part
        .into()
        .tone(Tone::Accent)
        .click(Click::Run(command.into()));
    part.hover(explained)
}

/// Writes a command into the chat field at a click and says what it does.
pub fn writes(part: impl Into<Message>, command: impl Into<String>, explained: Message) -> Message {
    let part = part
        .into()
        .tone(Tone::Accent)
        .click(Click::Suggest(command.into()));
    part.hover(explained)
}

/// The name of a player who need not be in the game. Does not wait.
pub fn player(caller: Asker<'_>, id: u128) -> Message {
    let name = caller.player_name(id);
    KnownPlayer { id, name }.shown()
}
