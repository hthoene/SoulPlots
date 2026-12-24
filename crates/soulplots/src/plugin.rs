//! The plugin's life: what it registers and starts.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use soulkit::command::spec::Familiar;
use soulkit_protect::State;
use soulkit_protect_server::{Kept, Wake, handler};
use soulkit_server::Kit;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};
use soulplots_commands::{COMMANDS, Effect, Seen, Server};
use soulplots_core::settings::{self, Settings};
use soulplots_core::view::View;

use crate::areas::Areas;
use crate::around::{self, Around};
use crate::generator::Grounds;
use crate::needs::Handlers;
use crate::rights::Rights;
use crate::travel::Travel;
use crate::{nodes, trial};

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulPlots {
    pub(crate) kit: Kit<soulplots_commands::SoulPlots>,
    /// What players may do.
    pub(crate) rights: Rights,
    /// The plots.
    pub(crate) areas: Areas,
    /// How long the same text waits until it is told again.
    pub(crate) repeat_after: Duration,
    grounds: Arc<Grounds>,
}

impl ConcurrentPlugin for SoulPlots {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let folder = data_dir()?;
        let (settings, problems) = settings::load(&folder);
        let familiar = if settings.commands.familiar_names {
            Familiar::With
        } else {
            Familiar::Without
        };
        let mut wake = Wake::default();
        handler::register(load, &mut wake)?;
        let rights = Rights {
            state: Arc::new(State::new(View::default())),
            kept: Arc::new(Kept::default()),
        };
        let handlers = Handlers::new(wake, rights.clone());
        let areas = Areas::new(Arc::clone(&rights.state), handlers);
        if trial::IS_ON {
            areas.change(trial::insert)?;
        }
        let repeat_after = Duration::from_millis(settings.messages.repeat_after_ms.into());

        // The commands need the ground and the texts, which need the commands' kit.
        let (known_ground, travel) = (Arc::new(OnceLock::new()), Arc::new(OnceLock::new()));
        let server = Around {
            areas: areas.clone(),
            grounds: Arc::clone(&known_ground),
            op_permissions: settings.op_permissions,
        };
        let kit = commands(&settings, &rights, server, &travel).familiar(familiar);
        kit.texts().use_palette(settings.colors.palette());
        kit.log(&problems);
        let grounds = Grounds::load(&folder, kit.texts())?;
        known_ground.get_or_init(|| Arc::clone(&grounds));
        travel.get_or_init(|| Travel {
            kept: Arc::clone(&rights.kept),
            texts: Arc::clone(kit.texts()),
        });
        kit.load(load)?;
        nodes::register(load, &settings)?;
        load.on::<event::WorldLoad>()
            .priority(Priority::LOWEST)
            .handle(|plugin, _, event| {
                plugin.areas.loaded(event.world());
                Ok(())
            })?;
        load.on::<event::WorldUnload>()
            .priority(Priority::MONITOR)
            .ignore_cancelled()
            .handle(|plugin, _, event| {
                plugin.areas.unloaded(event.world());
                Ok(())
            })?;
        if trial::IS_ON {
            trial::let_players_play(load)?;
        }
        Ok(Self {
            kit,
            rights,
            areas,
            repeat_after,
            grounds,
        })
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        self.kit.enable()?;
        self.rights.kept.enable()?;
        self.areas.enable()?;
        self.grounds.load_worlds();
        self.grounds.read_blocks()
    }
}

/// The commands, tied to the plots and the server.
fn commands(
    settings: &Settings,
    rights: &Rights,
    server: Around,
    travel: &Arc<OnceLock<Travel>>,
) -> Kit<soulplots_commands::SoulPlots> {
    let state = Arc::clone(&rights.state);
    let settings = Arc::new(settings.clone());
    let server: Arc<dyn Server> = Arc::new(server);
    let travel = Arc::clone(travel);
    Kit::with(
        "soulplots",
        COMMANDS,
        move |_| Seen {
            view: state.get(),
            settings: Arc::clone(&settings),
            server: Arc::clone(&server),
        },
        move |effect, ask| match effect {
            Effect::Travel { lines, trips } => {
                if let Some(travel) = travel.get() {
                    trips.into_iter().try_for_each(|trip| travel.go(trip))?;
                }
                Ok(lines)
            }
            Effect::Biome { world, at, answer } => {
                around::tell_biome(&world, at, answer, ask.later())?;
                Ok(Vec::new())
            }
        },
    )
}
