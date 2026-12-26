//! What the pages ask the server.

use std::sync::{Arc, OnceLock};

use soulkit::message::Message;
use soulkit_server::api::Gate;
use soulkit_server::sdk::OfflinePlayer;
use soulkit_server::{Soon, who};
use soulplots_commands::Asker;
use soulplots_commands::foreign::Said;
use soulplots_core::store::Written;
use soulplots_core::view::{View, WorkNo};

use super::super::Orders;
use super::super::caller::Around;
use super::Ground;
use crate::files::Files;
use crate::plugin::SoulPlots;
use crate::works::{Progress, Works};

/// What only the whole plugin has.
#[derive(Clone)]
pub struct Link {
    around: Around,
    works: Works,
    orders: Orders,
}

impl Link {
    pub fn of(plugin: &SoulPlots) -> Self {
        Self {
            around: Around::of(plugin, "soulplots"),
            works: plugin.works.clone(),
            orders: plugin.orders.clone(),
        }
    }
}

/// The real plots and players.
pub struct Server {
    files: Files,
    gate: Arc<Gate>,
    link: Arc<OnceLock<Link>>,
}

impl Server {
    pub fn new(files: &Files, gate: &Arc<Gate>, link: &Arc<OnceLock<Link>>) -> Self {
        Self {
            files: files.clone(),
            gate: Arc::clone(gate),
            link: Arc::clone(link),
        }
    }

    #[allow(
        clippy::expect_used,
        reason = "it is filled in `load`, and nobody can call before that is over"
    )]
    fn link(&self) -> &Link {
        self.link.get().expect("the plugin is loaded")
    }
}

impl Ground for Server {
    fn view(&self) -> Arc<View> {
        self.files.plots()
    }

    fn is_read(&self) -> bool {
        self.files.is_read()
    }

    fn written(&self) -> Written {
        self.files.written()
    }

    fn saving(&self) -> &Soon {
        self.files.saving()
    }

    fn with<R>(&self, plugin: &str, run: impl FnOnce(Asker<'_>) -> R) -> R {
        run(&self.link().around.with(plugin))
    }

    fn follow_up(&self, person: Option<u128>, said: Said) {
        let call = self.link().around.with("soulplots");
        call.bring_away(said.trips);
        let mut others = said.others;
        others.retain(|(other, _)| Some(*other) != person);
        call.tell(others);
    }

    fn say(&self, message: &Message) -> String {
        self.link().around.with("soulplots").text(message)
    }

    fn name(&self, player: u128) -> Option<String> {
        who::name(player)
    }

    fn player(&self, name: &str) -> Option<u128> {
        let (player, _) = OfflinePlayer::find(name).ok()?;
        Some(player.uuid.to_u128())
    }

    fn open_orders(&self, view: &View, plugin: &str) -> usize {
        self.link().orders.open(view, plugin)
    }

    fn most_orders(&self) -> usize {
        self.gate.most_open_orders()
    }

    fn stage(&self, work: WorkNo) -> String {
        match self.link().works.progress(work) {
            Progress::Waiting => "waits for earlier work".to_owned(),
            Progress::Running => "works on the ground".to_owned(),
            Progress::Failing { why, .. } => {
                format!("it did not work and is tried again: {why}")
            }
        }
    }
}
