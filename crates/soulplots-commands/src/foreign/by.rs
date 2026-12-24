//! Another plugin in place of a sender.

use std::sync::Arc;

use soulkit::command::Caller;
use soulkit::command::caller::{About, OnlinePlayer, Sender, View, WorldName};
use soulkit::command::players::{KnownPlayer, NoPlayer};
use soulkit::files::Problem;
use soulkit::pos::BlockPos;

use super::reply::{Refusal, Reply};
use crate::{Asker, Seen, SoulPlots};

/// Who calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct By {
    /// The id of the plugin.
    pub plugin: Arc<str>,
    /// The player it does something for, if it names one. Others are told about them as about
    /// somebody who types.
    pub player: Option<u128>,
}

/// Whose permissions count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rights {
    /// Everything is permitted.
    All,
    /// Those of a player in the game.
    Of(u128),
}

/// The plugin as the functions of the commands see it.
pub(super) struct Sent<'a> {
    pub caller: Asker<'a>,
    pub by: &'a By,
    pub rights: Rights,
}

impl By {
    /// Goes on off the tick.
    pub(super) fn later<T>(
        &self,
        rights: Rights,
        job: impl FnOnce(&Sent<'_>) -> Result<T, Refusal> + Send + 'static,
    ) -> Reply<T> {
        let by = self.clone();
        Reply::Later(Box::new(move |caller| {
            job(&Sent {
                caller,
                by: &by,
                rights,
            })
        }))
    }
}

impl Caller<SoulPlots> for Sent<'_> {
    fn sender(&self) -> Sender {
        self.by.player.map_or(Sender::Console, Sender::Player)
    }

    fn may(&self, node: &str) -> bool {
        match self.rights {
            Rights::All => true,
            Rights::Of(player) => self.own().server.may(player, node),
        }
    }

    /// A plugin is nowhere, even if it names a player.
    fn position(&self) -> Option<BlockPos> {
        None
    }

    fn view(&self) -> Option<View> {
        None
    }

    fn world(&self) -> Option<String> {
        None
    }

    fn worlds(&self) -> Vec<WorldName> {
        self.caller.worlds()
    }

    fn players(&self) -> Vec<OnlinePlayer> {
        self.caller.players()
    }

    fn player(&self, name: &str) -> Option<OnlinePlayer> {
        self.caller.player(name)
    }

    fn find_player(&self, name: &str) -> Result<KnownPlayer, NoPlayer> {
        self.caller.find_player(name)
    }

    fn player_name(&self, id: u128) -> Option<String> {
        self.caller.player_name(id)
    }

    fn own(&self) -> &Seen {
        self.caller.own()
    }

    fn about(&self) -> About {
        self.caller.about()
    }

    fn reload_texts(&self) -> Vec<Problem> {
        self.caller.reload_texts()
    }

    /// Others are told who calls, too.
    fn is_refused(&self, event: &str, data: &[u8]) -> bool {
        let line = format!("by={}\n", self.by.plugin);
        self.caller
            .is_refused(event, &[data, line.as_bytes()].concat())
    }
}
