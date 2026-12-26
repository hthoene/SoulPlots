//! Answers for other plugins, and why something is not done.

use soulkit::message::{Content, Message};

use crate::Asker;

/// The answer to a call.
pub enum Reply<T> {
    /// It is done.
    Now(T),
    /// It waits for a file, so the rest has to run off the tick. Nothing has changed yet, or what has
    /// is done completely.
    Later(Job<T>),
}

/// The rest of a call. The caller may be another one, but has to see the same server.
pub type Job<T> = Box<dyn FnOnce(Asker<'_>) -> Result<T, Refusal> + Send>;

/// Why nothing was done. Nothing has changed then.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    /// The reason for the plugin.
    pub word: Word,
    /// The same for a log, or for the player it is about.
    pub text: Message,
    /// The field of the call that is to blame, if it is one.
    pub field: Option<Box<str>>,
}

impl Refusal {
    /// Whether somebody lacks a permission, or the plot is not theirs.
    pub fn is_about_rights(&self) -> bool {
        fn is_it(text: &Message) -> bool {
            match &text.content {
                Content::Key(key, _) => matches!(&**key, "access.missing" | "access.not-yours"),
                Content::Parts(parts) => parts.iter().any(is_it),
                _ => false,
            }
        }
        is_it(&self.text)
    }

    /// This field is to blame.
    pub(super) fn of(field: impl Into<Box<str>>, text: Message) -> Self {
        let field = Some(field.into());
        Self {
            field,
            ..text.into()
        }
    }
}

/// The reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Word {
    /// There is no such area, plot, flag, biome or file, or nobody owns the plot.
    NotFound,
    /// The plot has an owner already, or another one has the name.
    Exists,
    /// The blocks of the server are not read yet.
    NotReady,
    /// A value cannot be read; the text says which.
    Unreadable,
    /// The plots cannot be read, so nobody can change anything.
    Closed,
    /// The player can have no more plots.
    Limit,
    /// The player has too little money, or nobody takes it.
    NoMoney,
    /// Another plugin refuses it.
    RefusedByPlugin,
    /// The player has to be in the game for this.
    Offline,
    /// Work is running on the plot.
    Busy,
    /// The cluster around the plot is closed to the player.
    NotInvited,
    /// There is no free place in the area.
    NoRoom,
    /// The plot has changed during the call. The same call again can succeed.
    Changed,
    /// It is not possible here; the text says why.
    Unfit,
    /// Something went wrong on the server; the text says what.
    Failed,
}

impl Word {
    /// How it is written in an answer.
    pub const fn name(self) -> &'static str {
        match self {
            Self::NotFound => "not-found",
            Self::Exists => "exists",
            Self::NotReady => "not-ready",
            Self::Unreadable => "unreadable",
            Self::Closed => "closed",
            Self::Limit => "limit",
            Self::NoMoney => "no-money",
            Self::RefusedByPlugin => "refused-by-plugin",
            Self::Offline => "offline",
            Self::Busy => "busy",
            Self::NotInvited => "not-invited",
            Self::NoRoom => "no-room",
            Self::Changed => "changed",
            Self::Unfit => "unfit",
            Self::Failed => "failed",
        }
    }

    /// The reason behind what a command would say.
    fn of(text: &Message) -> Self {
        let key = match &text.content {
            Content::Key(key, _) => &**key,
            Content::Parts(parts) => {
                // Money that cannot go back stands behind the reason and is worse.
                let mut words = parts.iter().filter(|part| is_key(part)).map(Self::of);
                let first = words.next().unwrap_or(Self::Failed);
                return if words.any(|word| word == Self::Failed) {
                    Self::Failed
                } else {
                    first
                };
            }
            _ => return Self::Failed,
        };
        match key {
            "access.no-area"
            | "access.no-such-plot"
            | "access.unowned"
            | "flag.unknown"
            | "ground.setbiome.unknown"
            | "file.gone"
            | "file.paste.unusable" => Self::NotFound,
            "access.taken" | "access.name-taken" | "claim.taken" | "claim.yours"
            | "claim.of-server" => Self::Exists,
            "flag.no-blocks" | "ground.no-names" => Self::NotReady,
            "flag.wrong"
            | "flag.too-many"
            | "flag.unknown-block"
            | "flag.unknown-tag"
            | "flag.unknown-item"
            | "flag.everything"
            | "ground.set.no-blocks"
            | "setting.alias.length"
            | "setting.alias.space"
            | "setting.alias.reserved" => Self::Unreadable,
            "access.closed" => Self::Closed,
            "claim.no-number" | "claim.too-many" | "claim.too-large" | "access.no-permission" => {
                Self::Limit
            }
            "pay.too-poor" | "pay.no-economy" => Self::NoMoney,
            "access.refused-by-plugin" => Self::RefusedByPlugin,
            "claim.offline" => Self::Offline,
            "access.busy" | "access.working" => Self::Busy,
            "claim.cluster" => Self::NotInvited,
            "claim.none-left" | "claim.none-within" => Self::NoRoom,
            "access.changed" => Self::Changed,
            "pay.failed" | "pay.no-price" | "pay.not-noted" | "pay.not-back" | "access.full" => {
                Self::Failed
            }
            _ => Self::Unfit,
        }
    }
}

const fn is_key(text: &Message) -> bool {
    matches!(text.content, Content::Key(..))
}

impl From<Message> for Refusal {
    fn from(text: Message) -> Self {
        Self {
            word: Word::of(&text),
            text,
            field: None,
        }
    }
}

impl<T> std::fmt::Debug for Reply<T>
where
    T: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Now(what) => f.debug_tuple("Now").field(what).finish(),
            Self::Later(_) => f.write_str("Later"),
        }
    }
}
