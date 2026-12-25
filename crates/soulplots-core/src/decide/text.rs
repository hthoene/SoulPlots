//! What a player reads after a refusal.

use soulkit::message::{Message, Tone};

use super::{Pass, Why};
use crate::rule::Deed;

impl Why {
    /// Why it may not be, and which permission is missing for it.
    pub fn text(self, deed: Option<Deed>) -> Message {
        self.say(self.pass(deed))
    }

    /// The same for whoever may not come or go.
    pub fn text_on_the_way(self) -> Message {
        self.say(self.pass_on_the_way())
    }

    fn say(self, pass: Option<Pass>) -> Message {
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
            Self::ChunkFull(setting) => Message::new("refused.chunk-full").arg(value(setting)),
            Self::Area => Message::new("refused.area"),
            Self::Border => Message::new("refused.border"),
            Self::Height => Message::new("refused.height"),
            Self::Bedrock => Message::new("refused.bedrock"),
        };
        let text = match pass {
            Some(pass) => {
                let missing = Message::new("refused.permission").arg(value(pass.node()));
                let missing = missing.tone(Tone::Quiet);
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
