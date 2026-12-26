//! The server around a call, as the functions of the commands see it. Whose rights count and who is
//! asked for says [`soulplots_commands::foreign`].

use std::cell::OnceCell;
use std::sync::{Arc, OnceLock};

use soulkit::command::Caller;
use soulkit::command::caller::{About, OnlinePlayer, Sender, View, WorldName};
use soulkit::command::players::{KnownPlayer, NoPlayer};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulkit_api::Refused;
use soulkit_server::sdk::{Ctx, Error, Result, error, scheduler};
use soulkit_server::{Texts, who, worlds};
use soulplots_commands::arrive::Trip;
use soulplots_commands::foreign::{Job, Refusal};
use soulplots_commands::{Changer, Seen, Server, SoulPlots as Commands};
use soulplots_core::view;

use crate::contract::Events;
use crate::files::Files;
use crate::plugin::SoulPlots;
use crate::travel::Travel;

/// A call of another plugin, or what is left of one in the background.
pub struct Call<'a> {
    pub around: Around,
    ctx: Option<&'a Ctx<'a>>,
    own: OnceCell<Seen>,
}

/// What a call needs of this plugin.
#[derive(Clone)]
pub struct Around {
    /// The plugin that calls.
    pub by: Arc<str>,
    pub travel: Arc<OnceLock<Travel>>,
    files: Files,
    server: Arc<dyn Server>,
    texts: Arc<Texts>,
    events: Events,
}

impl<'a> Call<'a> {
    /// Of the plugin `by`, with the context of the call.
    pub fn new(plugin: &SoulPlots, ctx: Option<&'a Ctx<'a>>, by: &str) -> Self {
        Around::of(plugin, by).call(ctx)
    }
    /// The plots as this call sees them.
    pub fn view(&self) -> Arc<view::View> {
        Arc::clone(&self.own().view)
    }

    /// Brings players away from a plot that has just changed.
    pub fn bring_away(&self, trips: Vec<Trip>) {
        let Some(travel) = self.around.travel.get() else {
            return;
        };
        for trip in trips {
            travel.go(trip);
        }
    }

    /// Tells players something.
    pub fn tell(&self, lines: Vec<(u128, Message)>) {
        for (player, line) in lines {
            self.around.texts.send(Sender::Player(player), vec![line]);
        }
    }

    /// Why nothing was done, for the plugin that calls.
    pub fn refused(&self, refusal: &Refusal) -> Refused {
        let refused = Refused::new(refusal.word.name().into(), self.text(&refusal.text));
        match &refusal.field {
            Some(field) => refused.with("field", field.to_string()),
            None => refused,
        }
    }

    /// A text for a log.
    pub fn text(&self, text: &Message) -> String {
        self.around.texts.plain(text)
    }
}

impl Around {
    /// For the plugin `by`.
    pub fn of(plugin: &SoulPlots, by: &str) -> Self {
        Self {
            by: by.into(),
            travel: Arc::clone(&plugin.visits.travel),
            files: plugin.areas.files().clone(),
            server: plugin.server.clone(),
            texts: Arc::clone(plugin.kit.texts()),
            events: plugin.visits.events,
        }
    }

    /// The same for another plugin, without the context of a call.
    pub fn with(&self, by: &str) -> Call<'static> {
        let by = by.into();
        Self { by, ..self.clone() }.call(None)
    }

    pub const fn files(&self) -> &Files {
        &self.files
    }

    const fn call<'a>(self, ctx: Option<&'a Ctx<'a>>) -> Call<'a> {
        Call {
            around: self,
            ctx,
            own: OnceCell::new(),
        }
    }

    /// Does the rest of a call off the tick, which nobody waits for any more.
    pub fn go_on<T: 'static>(self, job: Job<T>) -> Result<()> {
        self.go_on_with(job, |call, done| {
            if let Err(refused) = done {
                let by = &call.around.by;
                error!("what the plugin {by} wanted has failed: {refused}");
            }
        })
    }

    /// The same, and `then` says what follows.
    pub fn go_on_with<T: 'static>(
        self,
        job: Job<T>,
        then: impl FnOnce(&Call<'_>, std::result::Result<T, Refused>) + Send + 'static,
    ) -> Result<()> {
        scheduler::run_async(move || {
            let call = self.call(None);
            let done = job(&call).map_err(|refusal| call.refused(&refusal));
            then(&call, done);
        })?;
        Ok(())
    }
}

impl Caller<Commands> for Call<'_> {
    fn sender(&self) -> Sender {
        Sender::Console
    }

    fn may(&self, _: &str) -> bool {
        true
    }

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
        worlds::all()
    }

    fn players(&self) -> Vec<OnlinePlayer> {
        who::online()
    }

    fn player(&self, name: &str) -> Option<OnlinePlayer> {
        who::find(name)
    }

    fn find_player(&self, name: &str) -> std::result::Result<KnownPlayer, NoPlayer> {
        who::known(name)
    }

    fn player_name(&self, id: u128) -> Option<String> {
        who::name(id)
    }

    fn own(&self) -> &Seen {
        let Around { files, server, .. } = &self.around;
        self.own.get_or_init(|| {
            Seen::new(
                files.plots(),
                files.settings(),
                Arc::clone(server),
                Changer::Plugin(Arc::clone(&self.around.by)),
            )
        })
    }

    fn about(&self) -> About {
        who::about("soulplots")
    }

    fn reload_texts(&self) -> Vec<Problem> {
        Vec::new()
    }

    fn is_refused(&self, _: &str, data: &[u8]) -> bool {
        // The only event the functions of the commands ask with.
        let ask = self.around.events.ask();
        let lines = str::from_utf8(data).map_err(|error| Error::msg(error.to_string()));
        let refused = lines.and_then(|lines| ask.ask(self.ctx, lines));
        refused.unwrap_or_else(|error| {
            error!("other plugins are not asked about {}: {error}", ask.name());
            false
        })
    }
}
