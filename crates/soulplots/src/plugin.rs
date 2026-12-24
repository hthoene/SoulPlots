//! The plugin's life: what it registers and starts.

use soulkit::command::spec::Familiar;
use soulkit_server::Kit;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};
use soulplots_commands::COMMANDS;
use soulplots_core::settings;

use crate::nodes;

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulPlots {
    kit: Kit<soulplots_commands::SoulPlots>,
}

impl ConcurrentPlugin for SoulPlots {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let (settings, problems) = settings::load(&data_dir()?);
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
        Ok(Self { kit })
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        self.kit.enable()
    }
}
