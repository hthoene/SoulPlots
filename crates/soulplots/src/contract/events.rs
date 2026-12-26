//! SoulPlots' own events, which any plugin can hear by name.
//!
//! Each has two forms: the lines made in the core, and fields under a second name, for plugins in Java
//! and other languages. What a command is about to do, SoulKit asks for the command. The others are
//! prepared here, and only while somebody listens.

use soulkit_protect::State;
use soulkit_protect_server::movement::{Step, Way};
use soulkit_server::api::BothForms;
use soulkit_server::sdk::{Ctx, Result};
use soulplots_api::{
    ASK, Asked, CLUSTER, CROSSED, ClusterChanged, Crossing, GROUND, PLOT, PlotChanged, Worked,
};
use soulplots_core::outside::{self, Authors, Lines};
use soulplots_core::view::View;
use soulplots_core::work::Work;

/// So many plots of an area are told one by one after a change. If it is more, one event stands for
/// all of them, so that a change of many does not hold up a tick.
const TOLD: usize = 100;

/// The events as the server knows them.
#[derive(Clone, Copy, Debug)]
pub struct Events {
    ask: BothForms<Asked>,
    plot: BothForms<PlotChanged>,
    cluster: BothForms<ClusterChanged>,
    ground: BothForms<Worked>,
    crossed: BothForms<Crossing>,
}

impl Events {
    /// Belongs into `load`.
    pub fn new() -> Result<Self> {
        Ok(Self {
            ask: BothForms::new(&ASK)?,
            plot: BothForms::new(&PLOT)?,
            cluster: BothForms::new(&CLUSTER)?,
            ground: BothForms::new(&GROUND)?,
            crossed: BothForms::new(&CROSSED)?,
        })
    }

    /// What is asked before something happens.
    pub const fn ask(self) -> BothForms<Asked> {
        self.ask
    }

    /// Whether another plugin refuses what is about to happen. For what no command does.
    pub fn is_refused(self, ctx: &Ctx<'_>, asked: impl FnOnce() -> Lines) -> bool {
        self.ask.is_heard() && self.ask.tell(ctx, asked().as_str())
    }

    /// Whether somebody hears of changed plots.
    pub fn tells_plots(self) -> bool {
        self.plot.is_heard()
    }

    /// Tells what is different in the plots and clusters, a moment later. `by` knows which plugins
    /// have changed them.
    pub fn changed(self, old: &View, new: &View, by: &Authors) {
        if self.plot.is_heard() {
            self.plot.tell_soon(outside::changes(old, new, TOLD, by));
        }
        if self.cluster.is_heard() {
            self.cluster.tell_soon(outside::cluster_changes(old, new));
        }
    }

    /// Tells that a work on the ground is done, a moment later.
    pub fn ground_done(self, work: &Work, view: &View) {
        if self.ground.is_heard() {
            self.ground
                .tell_soon(vec![outside::ground_done(work, view)]);
        }
    }

    /// Tells that a player has come to a plot or left one.
    pub fn crossed(self, ctx: &Ctx<'_>, view: &State<View>, player: u128, step: &Step) {
        if !self.crossed.is_heard() {
            return;
        }
        let view = view.get();
        let here = |place| {
            let at = crate::visit::at(place);
            view.here(at.world, at.block)
        };
        let way = match step.way {
            Way::Walk => "walk",
            Way::Ride => "ride",
            Way::Teleport(_) => "teleport",
            Way::Respawn => "respawn",
        };
        let places = [step.from.as_ref().and_then(here), here(&step.to)];
        if let Some(lines) = outside::crossing(&view, player, way, places) {
            self.crossed.tell(ctx, lines.as_str());
        }
    }
}
