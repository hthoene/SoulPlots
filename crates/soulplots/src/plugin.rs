//! The plugin's life: what it registers and starts.

use std::sync::Arc;

use soulkit::command::spec::Familiar;
use soulkit_server::Kit;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};
use soulplots_commands::COMMANDS;
use soulplots_core::settings;

use crate::generator::Grounds;
use crate::nodes;

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulPlots {
    kit: Kit<soulplots_commands::SoulPlots>,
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
        let grounds = Grounds::load(&folder, kit.texts())?;
        Ok(Self { kit, grounds })
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        self.kit.enable()?;
        self.grounds.load_worlds();
        Ok(())
    }
}
