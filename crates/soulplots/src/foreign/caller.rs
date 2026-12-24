//! The server around a call, as the functions of the commands see it. Whose rights count and who is
//! asked for says [`soulplots_commands::foreign`].

use std::cell::OnceCell;
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use soulkit::command::Caller;
use soulkit::command::caller::{About, OnlinePlayer, Sender, View, WorldName};
use soulkit::command::players::{KnownPlayer, NoPlayer};
use soulkit::files::Problem;
use soulkit::pos::BlockPos;
use soulkit_api::Refused;
use soulkit_server::sdk::{Ctx, Error, Owner, Result, error, raw, scheduler};
use soulkit_server::{Texts, by_target, who, worlds};
use soulplots_commands::foreign::{Job, Refusal};
use soulplots_commands::{Seen, Server, SoulPlots as Commands};
use soulplots_core::view;

use crate::files::Files;
use crate::plugin::SoulPlots;
use crate::travel::Travel;

/// How long the background waits until other plugins are asked. The sandbox lets nothing wait.
const PATIENCE: Option<Duration> = by_target(Some(Duration::from_secs(5)), None);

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
}

impl<'a> Call<'a> {
    /// Of the plugin `by`, with the context of the call.
    pub fn new(plugin: &SoulPlots, ctx: Option<&'a Ctx<'a>>, by: &str) -> Self {
        let around = Around {
            by: by.into(),
            travel: Arc::clone(&plugin.visits.travel),
            files: plugin.areas.files().clone(),
            server: plugin.server.clone(),
            texts: Arc::clone(plugin.kit.texts()),
        };
        around.call(ctx)
    }

    /// The plots as this call sees them.
    pub fn view(&self) -> Arc<view::View> {
        Arc::clone(&self.own().view)
    }

    /// Why nothing was done, for the plugin that calls.
    pub fn refused(&self, refusal: &Refusal) -> Refused {
        let text = self.around.texts.plain(&refusal.text);
        Refused::new(refusal.word.name().into(), text)
    }
}

impl Around {
    const fn call<'a>(self, ctx: Option<&'a Ctx<'a>>) -> Call<'a> {
        Call {
            around: self,
            ctx,
            own: OnceCell::new(),
        }
    }

    /// Does the rest of a call off the tick, which nobody waits for any more.
    pub fn go_on<T: 'static>(self, job: Job<T>) -> Result<()> {
        scheduler::run_async(move || {
            let call = self.call(None);
            if let Err(refusal) = job(&call) {
                let (by, refused) = (&call.around.by, call.refused(&refusal));
                error!("what the plugin {by} wanted has failed: {refused}");
            }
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
        self.own.get_or_init(|| Seen {
            view: files.plots(),
            settings: files.settings(),
            server: Arc::clone(server),
        })
    }

    fn about(&self) -> About {
        who::about("soulplots")
    }

    fn reload_texts(&self) -> Vec<Problem> {
        Vec::new()
    }

    fn is_refused(&self, event: &str, data: &[u8]) -> bool {
        let refused = raw::events::kind_of(event).and_then(|kind| match self.ctx {
            Some(ctx) => ctx.fire(kind, data),
            None => ask_from_afar(kind, data.to_vec()),
        });
        refused.unwrap_or_else(|error| {
            error!("other plugins are not asked about {event}: {error}");
            false
        })
    }
}

/// Asks other plugins from the background, where there is no context, and waits for the answer.
fn ask_from_afar(kind: u32, data: Vec<u8>) -> Result<bool> {
    let Some(patience) = PATIENCE else {
        return Ok(false);
    };
    let (answer, waits) = sync_channel(1);
    scheduler::run_on(Owner::Global, 0, move |ctx| {
        // Fails only if nobody waits any more.
        let _ = answer.send(ctx.fire(kind, &data)?);
        Ok(())
    })?;
    let answer = waits.recv_timeout(patience);
    answer.map_err(|_| Error::msg("the server does not answer"))
}
