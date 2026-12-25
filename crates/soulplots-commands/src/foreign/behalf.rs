//! Another plugin in the name of a player who has allowed it: the commands themselves, with the
//! permissions, limits and prices of that player, but without what only admins may.

use std::fmt;
use std::sync::Arc;

use soulkit::command::caller::{About, OnlinePlayer, Sender, View, WorldName};
use soulkit::command::players::{KnownPlayer, NoPlayer};
use soulkit::command::run::{go_on, run_in};
use soulkit::command::spec::all;
use soulkit::command::{Caller, Outcome};
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit::pos::BlockPos;

use super::reply::Refusal;
use crate::arrive::Trip;
use crate::{Asker, COMMANDS, Changer, Effect, PLOT, Seen, SoulPlots, access};

/// A question that has been answered can lead to another one, but not to many.
const MOST_ASKED: usize = 4;

/// A player for whom a plugin runs commands. For one command: the next one has to see what this one
/// has changed.
pub struct Behalf<'a> {
    caller: Asker<'a>,
    plugin: Arc<str>,
    player: u128,
    stands: Option<(String, BlockPos)>,
    own: Seen,
}

/// What a command has answered.
#[derive(Debug, Default)]
pub struct Said {
    /// To the player.
    pub lines: Vec<Message>,
    /// Who has to go where.
    pub trips: Vec<Trip>,
    /// To others.
    pub others: Vec<(u128, Message)>,
}

/// Why a command has done nothing.
#[derive(Debug)]
pub enum Stopped {
    /// Somebody has to agree to this first.
    Ask(Message),
    /// It is refused.
    Refused(Refusal),
}

impl fmt::Debug for Behalf<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Behalf")
            .field("player", &self.player)
            .finish_non_exhaustive()
    }
}

impl From<Message> for Stopped {
    fn from(why: Message) -> Self {
        Self::Refused(why.into())
    }
}

impl<'a> Behalf<'a> {
    /// The player, for whom `plugin` calls.
    pub fn new(caller: Asker<'a>, plugin: &Arc<str>, player: u128) -> Self {
        let seen = caller.own();
        let own = Seen {
            view: Arc::clone(&seen.view),
            settings: Arc::clone(&seen.settings),
            server: Arc::clone(&seen.server),
            by: Changer::Sender(Sender::Player(player)),
        };
        Self {
            caller,
            plugin: Arc::clone(plugin),
            player,
            stands: None,
            own,
        }
    }

    /// Commands about the area the player is in are about the one that has this block in the world
    /// with this id.
    #[must_use]
    pub fn standing(mut self, world: String, at: BlockPos) -> Self {
        self.stands = Some((world, at));
        self
    }

    /// Runs the command `name` of `/plot` with what stands in front of it and behind it. `is_agreed`:
    /// the player has agreed to what it would ask them. Waits for whatever it waits for, so only off
    /// the tick.
    pub fn run(&self, [before, name, behind]: [&str; 3], is_agreed: bool) -> Result<Said, Stopped> {
        // Otherwise there would be no such command for them.
        if let Some(command) = all(COMMANDS).find(|command| command.names.contains(&name)) {
            access::needs(self, command.permission)?;
        }
        let line = format!("{before} {name} {behind}");
        let mut outcome = run_in(COMMANDS, &PLOT, line.trim(), self);
        let mut asked = 0;
        loop {
            outcome = match outcome {
                Outcome::Reply(lines) => {
                    return Said {
                        lines,
                        ..Said::default()
                    }
                    .judged();
                }
                Outcome::Later(job) => go_on(job, self),
                Outcome::Own(Effect::Travel { lines, trips }) => {
                    return Ok(Said {
                        lines,
                        trips,
                        ..Said::default()
                    });
                }
                Outcome::Own(Effect::Tell { lines, others }) => {
                    return Ok(Said {
                        lines,
                        others,
                        ..Said::default()
                    });
                }
                Outcome::Ask(question) => {
                    let what = question.question().why().clone();
                    if question.question().asked().is_some() {
                        // Nobody else agrees through the player.
                        return Err(Message::new("merge.others-asked").into());
                    }
                    if !is_agreed || asked == MOST_ASKED {
                        return Err(Stopped::Ask(what));
                    }
                    asked += 1;
                    question.agreed(self)
                }
                // Menus and the like are nothing for a plugin.
                _ => return Err(Message::new("access.changed").into()),
            }
        }
    }
}

impl Said {
    fn judged(self) -> Result<Self, Stopped> {
        match self.lines.first() {
            Some(first) if first.tone == Tone::Error => Err(first.clone().into()),
            _ => Ok(self),
        }
    }
}

/// Whether a permission is only for admins, or gets past what holds for others. Joining with the plot
/// of somebody else is not among them, since they are asked.
fn is_withheld(node: &str) -> bool {
    if node == "soulplots.merge.other" {
        return false;
    }
    let last = node.rsplit('.').next();
    node.starts_with("soulplots.admin") || matches!(last, Some("other" | "bypass"))
}

impl Caller<SoulPlots> for Behalf<'_> {
    fn sender(&self) -> Sender {
        Sender::Player(self.player)
    }

    fn may(&self, node: &str) -> bool {
        !is_withheld(node) && self.own.server.may(self.player, node)
    }

    fn position(&self) -> Option<BlockPos> {
        self.stands.as_ref().map(|(_, at)| *at)
    }

    fn view(&self) -> Option<View> {
        None
    }

    fn world(&self) -> Option<String> {
        self.stands.as_ref().map(|(world, _)| world.clone())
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
        &self.own
    }

    fn about(&self) -> About {
        self.caller.about()
    }

    fn reload_texts(&self) -> Vec<Problem> {
        Vec::new()
    }

    /// Others are told who calls, too.
    fn is_refused(&self, event: &str, data: &[u8]) -> bool {
        let line = format!("by={}\n", self.plugin);
        self.caller
            .is_refused(event, &[data, line.as_bytes()].concat())
    }
}
