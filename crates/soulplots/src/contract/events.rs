//! SoulPlots' own events, which any plugin can hear by name.
//!
//! What a command is about to do, SoulKit asks for the command. Changes and finished works are rare
//! and always told. Who comes and goes is told only while somebody listens.

use soulkit_protect::State;
use soulkit_protect_server::movement::{Step, Way};
use soulkit_server::sdk::{
    Concurrent, ConcurrentPlugin, Ctx, Load, Owner, Result, error, has_handlers, scheduler,
};
use soulplots_core::outside::{self, ASK, CLUSTER, CROSSED, GROUND, Lines, PLOT};
use soulplots_core::view::View;
use soulplots_core::work::Work;

/// So many plots of an area are told one by one after a change. If it is more, one event stands for
/// all of them, so that a change of many does not hold up a tick.
const TOLD: usize = 100;

/// The server's numbers for the events.
#[derive(Clone, Copy, Debug)]
pub struct Events {
    ask: u32,
    plot: u32,
    cluster: u32,
    ground: u32,
    crossed: u32,
}

impl Events {
    /// Belongs into `load`.
    pub fn new<P: ConcurrentPlugin>(load: &mut Load<P, Concurrent>) -> Result<Self> {
        Ok(Self {
            ask: load.event_kind(ASK)?,
            plot: load.event_kind(PLOT)?,
            cluster: load.event_kind(CLUSTER)?,
            ground: load.event_kind(GROUND)?,
            crossed: load.event_kind(CROSSED)?,
        })
    }

    /// Whether another plugin refuses what is about to happen. For what no command does.
    pub fn is_refused(self, ctx: &Ctx<'_>, asked: &Lines) -> bool {
        let refused = ctx.fire(self.ask, asked.as_str().as_bytes());
        // If it cannot be asked, there is nobody who refuses.
        refused.unwrap_or_else(|error| {
            error!("other plugins are not asked: {error}");
            false
        })
    }

    /// Tells what is different in the plots and clusters, a moment later.
    pub fn changed(self, old: &View, new: &View) {
        Self::tell(self.plot, outside::changes(old, new, TOLD));
        Self::tell(self.cluster, outside::cluster_changes(old, new));
    }

    /// Tells that a work on the ground is done, a moment later.
    pub fn ground_done(self, work: &Work, view: &View) {
        Self::tell(self.ground, vec![outside::ground_done(work, view)]);
    }

    /// Tells that a player has come to a plot or left one.
    pub fn crossed(self, ctx: &Ctx<'_>, view: &State<View>, player: u128, step: &Step) {
        if !has_handlers(self.crossed).unwrap_or(false) {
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
        if let Some(lines) = outside::crossing(&view, player, way, places)
            && let Err(error) = ctx.fire(self.crossed, lines.as_str().as_bytes())
        {
            error!("other plugins do not hear who comes to plots: {error}");
        }
    }

    fn tell(kind: u32, texts: Vec<Lines>) {
        if texts.is_empty() {
            return;
        }
        let told = scheduler::run_on(Owner::Global, 0, move |ctx| {
            for text in &texts {
                ctx.fire(kind, text.as_str().as_bytes())?;
            }
            Ok(())
        });
        if let Err(error) = told {
            error!("other plugins do not hear of changed plots: {error}");
        }
    }
}
