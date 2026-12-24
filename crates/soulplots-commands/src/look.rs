//! How the parts of an answer look. Commands say what a part is, never how it looks; this is the
//! one place that ties the two together.

use soulkit::command::players::KnownPlayer;
use soulkit::message::{Click, Message, Tone};
use soulplots_core::view::View;

use crate::Asker;
use crate::access::Spot;

/// A plot, name, amount, permission or command inside a sentence.
pub fn value(value: impl Into<Message>) -> Message {
    value.into().tone(Tone::Value)
}

/// Something a command has changed.
pub fn done(line: Message) -> Message {
    line.tone(Tone::Done)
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

/// Runs a command at a click and says what that does.
pub fn runs(part: Message, command: impl Into<String>, explained: Message) -> Message {
    part.click(Click::Run(command.into())).hover(explained)
}

/// Writes a command at a click and says what it does.
pub fn writes(part: Message, command: impl Into<String>, explained: Message) -> Message {
    part.click(Click::Suggest(command.into())).hover(explained)
}

/// The name of a player who need not be in the game. Does not wait.
pub fn player(caller: Asker<'_>, id: u128) -> Message {
    let name = caller.player_name(id);
    KnownPlayer { id, name }.shown()
}

/// Names and values in a row, with commas between them.
pub fn list(parts: impl IntoIterator<Item = Message>) -> Message {
    let mut all = Vec::new();
    for part in parts {
        if !all.is_empty() {
            all.push(Message::text(", "));
        }
        all.push(value(part));
    }
    Message::join(all)
}
