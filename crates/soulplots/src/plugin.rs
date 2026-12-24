//! The plugin's life: what it registers and starts.

use std::sync::Arc;
use std::time::Duration;

use soulkit::command::spec::Familiar;
use soulkit_protect::State;
use soulkit_protect_server::{Kept, Wake, handler};
use soulkit_server::Kit;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};
use soulplots_commands::COMMANDS;
use soulplots_core::settings;
use soulplots_core::view::View;

use crate::areas::Areas;
use crate::generator::Grounds;
use crate::needs::Handlers;
use crate::rights::Rights;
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
        let kit = Kit::with("soulplots", COMMANDS, |_| (), |effect, _| match effect {});
        let kit = kit.familiar(familiar);
        kit.texts().use_palette(settings.colors.palette());
        kit.log(&problems);
        kit.load(load)?;
        nodes::register(load, &settings)?;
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
        let grounds = Grounds::load(&folder, kit.texts())?;
        Ok(Self {
            kit,
            rights,
            areas,
            grounds,
            repeat_after: Duration::from_millis(settings.messages.repeat_after_ms.into()),
        })
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        self.kit.enable()?;
        self.rights.kept.enable()?;
        self.areas.enable()?;
        self.grounds.load_worlds();
        Ok(())
    }
}
