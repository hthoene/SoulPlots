//! What a player reads after a refusal.

use soulkit::message::{Message, Tone};

use super::Why;
use crate::rule::Deed;

impl Why {
    /// Why it may not be, and which permission is missing for it.
    pub fn text(self, deed: Option<Deed>) -> Message {
        let why = match self {
            Self::Closed => Message::new("refused.closed"),
            Self::Working(_) => Message::new("refused.working"),
            Self::Road => Message::new("refused.road"),
            Self::Unowned => Message::new("refused.unowned"),
            Self::Crosses => Message::new("refused.crosses"),
            Self::NotYours { .. } => Message::new("refused.other"),
            Self::OwnerAway(_) => Message::new("refused.owner-away"),
            Self::Denied(_) => Message::new("refused.denied"),
            Self::Done(_) => Message::new("refused.done"),
            Self::Flag(flag) => Message::new("refused.flag").arg(value(flag.name())),
            Self::Full(flag) => Message::new("refused.full").arg(value(flag.name())),
            Self::Area => Message::new("refused.area"),
            Self::Height => Message::new("refused.height"),
            Self::Bedrock => Message::new("refused.bedrock"),
        };
        let text = match self.pass(deed) {
            Some(pass) => {
                let missing = Message::new("refused.permission").arg(value(pass.node()));
                Message::join([why, Message::text(" "), missing])
            }
            None => why,
        };
        text.tone(Tone::Error)
    }
}

fn value(text: &str) -> Message {
    Message::text(text).tone(Tone::Value)
}
