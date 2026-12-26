//! What other plugins can do with SoulPlots: the functions that `soulplots-api` describes, which rest
//! until one of them is called, and flags of their own.
//!
//! | File | For |
//! |---|---|
//! | `here` | what is at a place |
//! | `list` | areas and plots with everything they have |
//! | `change` | from what a plugin sends to what the commands do |
//! | `values` | the single values of a plot and their versions |
//! | `saved` | whether changes are on the disk |
//! | `orders` | works, from their order to the news that they are over |
//! | `flags` | which flags other plugins add |
//! | `agents` | the functions for AI agents |
//! | `page` | the pages for a panel |
//! | `caller` | the server, as those functions of the commands see it |

mod agents;
mod caller;
mod change;
mod flags;
mod here;
mod list;
mod orders;
mod page;
mod saved;
#[cfg(test)]
mod tests;
mod values;

use std::sync::{Arc, OnceLock};

use soulkit_api::{Reason, Refused};
use soulkit_server::api::{Extensions, Gate, offer};
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, World};
use soulkit_server::worlds;
use soulplots_api as api;
use soulplots_commands::foreign::limit;
use soulplots_commands::{Server as _, access};
use soulplots_core::grid::PlotId;
use soulplots_core::settings::Settings;
use soulplots_core::view::{Area, AreaNo, View, WorldKey};

use crate::areas::Areas;
use crate::plugin::SoulPlots;
use crate::rights::key;
use caller::Call;
pub use orders::Orders;
pub use page::{Link, PLOTS_PAGE, SETTINGS_PAGES, tell};
pub use values::Field;

/// Offers the functions and listens for plugins that add flags, which are the answer. Belongs into
/// `load`. The other answer is to be filled as soon as the plugin is there.
pub fn register(
    load: &mut Load<SoulPlots, Concurrent>,
    areas: &Areas,
) -> Result<(Extensions<api::NewFlags>, Arc<OnceLock<Link>>)> {
    let files = areas.files().clone();
    let gate = Arc::new(Gate::new(
        move || files.settings(),
        |settings: &Settings| &settings.api,
    ));
    let limits = Arc::clone(&gate);
    offer(load, "soulplots", api::VERSION, &gate)
        .function(&api::PLOTS_AT, |plugin, _, _, asked| {
            here::plots_at(&plugin.areas.get(), world(&asked.world)?, &asked)
        })
        .function(&api::FLAGS_AT, |plugin, _, _, asked| {
            let at = asked.world.as_deref().map(world).transpose()?;
            here::flags_at(&plugin.areas.get(), at, &asked)
        })
        .function(&api::AREAS, |plugin, _, _, ()| {
            let levels = |area| plugin.server.levels(area);
            let id = |world: WorldKey| worlds::name(world_of(world)).map(|name| name.id);
            Ok(list::areas(&plugin.areas.get(), &levels, &id))
        })
        .function(&api::GET, |plugin, _, _, which| {
            follow(plugin, which.versions);
            list::one(&plugin.areas.get(), &which)
        })
        .function(&api::LIST, |plugin, _, _, list| {
            follow(plugin, list.versions);
            list::some(&plugin.areas.get(), &list)
        })
        .function(&api::LIMIT, |plugin, ctx, call, asked| {
            let caller = Call::new(plugin, Some(ctx), call.caller());
            let (area, _) = open_area(&caller.view(), &asked.area)?;
            let limit = limit(&caller, asked.player.to_u128(), area);
            let limit = limit.map_err(|refusal| caller.refused(&refusal))?;
            let count = |count| u32::try_from(count).unwrap_or(u32::MAX);
            let most = limit.most.map(count);
            Ok(api::Limit::new(count(limit.has), most, limit.grants))
        })
        .function(&api::CHANGE, |plugin, ctx, call, change| {
            follow(plugin, change.versions);
            let caller = Call::new(plugin, Some(ctx), call.caller());
            change::change(&caller, plugin.areas.changers(), change)
        })
        .function(&api::ARE_SAVED, |plugin, _, _, asked| {
            // First: what is on the disk in it counts in the newer one as well, or no more.
            let written = plugin.areas.files().written();
            saved::are_saved(&plugin.areas.get(), &written, &asked.plots)
        })
        .function(&api::CLAIM, |plugin, ctx, call, claim| {
            change::claim(&Call::new(plugin, Some(ctx), call.caller()), &claim)
        })
        .function(&api::WORK, move |plugin, ctx, call, work| {
            let caller = Call::new(plugin, Some(ctx), call.caller());
            orders::work(&caller, &plugin.orders, limits.most_open_orders(), work)
        })
        .function(&api::PROGRESS, |plugin, _, call, order| {
            orders::progress(plugin, call.caller(), order.id)
        })
        .register()?;
    agents::register(load, &gate)?;
    let (pages, link) = page::register(load, areas, &gate)?;
    areas.show_with(pages);
    Ok((flags::listen(load, areas, &gate)?, link))
}

/// Remembers from now on who changes what, if somebody gets versions. Before the plots are read.
fn follow(plugin: &SoulPlots, has_versions: bool) {
    if has_versions {
        plugin.areas.changers().follow();
    }
}

/// The loaded world with this id.
fn world(id: &str) -> Result<WorldKey, Refused> {
    let world = worlds::find(id).map(|world| key(world.0));
    world.ok_or_else(|| Refused::new(Reason::NotLoaded, format!("the world {id} is not loaded")))
}

const fn world_of(world: WorldKey) -> World {
    World(soulkit_server::sdk::WorldHandle {
        index: world.index,
        generation: world.generation,
    })
}

/// The area with this name, if its plots are known.
fn open_area<'a>(view: &'a View, name: &str) -> Result<(AreaNo, &'a Area), Refused> {
    let number = access::find_area(view, name);
    let area = number.and_then(|number| Some((number, view.area(number)?)));
    let (number, area) = area.ok_or_else(|| Refused::not_found(&format!("area {name}")))?;
    is_open(area)?;
    Ok((number, area))
}

fn is_open(area: &Area) -> Result<(), Refused> {
    if area.is_open {
        return Ok(());
    }
    let name = &area.name;
    let text = format!("the plots of the area {name} are not read yet, or their file is broken");
    Err(Refused::new(Reason::Closed, text))
}

/// The id of a plot there can be in an area.
fn plot_id(area: &Area, text: &str) -> Result<PlotId, Refused> {
    let id = PlotId::parse(text).filter(|id| area.plots.grid().limits().has(*id));
    id.ok_or_else(|| Refused::not_found(&format!("plot {text} in the area {}", area.name)))
}
