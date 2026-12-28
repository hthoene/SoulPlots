//! What a panel shows and changes: all plots, what can be done with each, and the settings. Whoever
//! changes a plot there needs the permissions of the commands, and has to be in the game or at the
//! console.
//!
//! | File | For |
//! |---|---|
//! | `plots` | the page with all plots, and how changes of them are made |
//! | `object` | a plot as values |
//! | `blocks` | what the page of a plot shows |
//! | `works` | the buttons, and work on the ground that goes on |
//! | `settings` | the pages with the settings of the server, of plots that expire and of areas |
//! | `server` | the real server behind all of that |

mod blocks;
mod object;
mod plots;
mod server;
mod settings;
#[cfg(test)]
mod tests;
mod works;

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use soulkit::message::Message;
use soulkit_api::panel::News;
use soulkit_api::{By, Reason, Refused};
use soulkit_server::Soon;
use soulkit_server::api::Gate;
use soulkit_server::panel::{Pages, Panel, told};
use soulkit_server::sdk::Concurrent;
use soulkit_server::sdk::prelude::*;
use soulplots_commands::Asker;
use soulplots_commands::foreign::Said;
use soulplots_core::plot::Plot;
use soulplots_core::store::Written;
use soulplots_core::view::{View, WorkNo};

use super::agents::quoted;
use crate::areas::Areas;
use crate::plugin::SoulPlots;
pub use plots::PAGE as PLOTS_PAGE;
pub use server::Link;
use server::Server;
use settings::Rules;

/// The pages with settings.
pub const SETTINGS_PAGES: [&str; 3] = [settings::SETTINGS, settings::EXPIRY, settings::AREAS];

/// If more plots change at once, only the whole page is told.
const TOLD: usize = 200;

/// Where the plots are, and who the people. A test has no server.
pub trait Ground: Send + Sync + 'static {
    /// The plots as they are.
    fn view(&self) -> Arc<View>;
    /// Whether the plots have been read; before that nobody knows what became of works.
    fn is_read(&self) -> bool;
    /// The plots on the disk.
    fn written(&self) -> Written;
    /// What writes them.
    fn saving(&self) -> &Soon;
    /// Runs something with the server as the functions for this plugin see it.
    fn with<R>(&self, plugin: &str, run: impl FnOnce(Asker<'_>) -> R) -> R;
    /// Tells others what a command has for them, and takes them where they have to go.
    fn follow_up(&self, person: Option<u128>, said: Said);
    /// The name of a player the server knows.
    fn name(&self, player: u128) -> Option<String>;
    /// The player with this name, if the server knows one.
    fn player(&self, name: &str) -> Option<u128>;
    /// How many works this plugin has ordered that are not over, and how many there may be.
    fn open_orders(&self, view: &View, plugin: &str) -> usize;
    fn most_orders(&self) -> usize;
    /// How far a work is, in words.
    fn stage(&self, work: WorkNo) -> String;
}

fn no(reason: Reason, message: &Message) -> Refused {
    Refused::new(reason, told(message))
}

fn no_plot(name: &str) -> Refused {
    no(Reason::NotFound, &Message::new("page.no-plot").arg(name))
}

/// All pages.
fn panel<G: Ground, R: Rules>(ground: &Arc<G>, rules: &Arc<R>) -> Pages {
    let works = plots::Plots {
        ground: Arc::clone(ground),
    };
    let (files, followed, said) = (rules.files(), Arc::clone(rules), Arc::clone(rules));
    Panel::new("soulplots")
        .then(move || followed.follow())
        .words(move |message| said.say(message))
        .works(move |plugin, order| works.far(plugin, order))
        .table(plots::plots(ground))
        .table(settings::areas(rules))
        .settings(settings::server(files))
        .table(settings::expiry(files))
        .pages()
}

/// Offers the pages. The answer is filled as soon as the plugin is there, before anybody asks.
pub fn register(
    load: &mut Load<SoulPlots, Concurrent>,
    areas: &Areas,
    gate: &Arc<Gate>,
) -> Result<(Pages, Arc<OnceLock<Link>>)> {
    let link = Arc::new(OnceLock::new());
    let server = Arc::new(Server::new(areas.files(), gate, &link));
    let pages = panel(&server, &Arc::new(areas.clone()));
    pages.offer(load, gate)?;
    Ok((pages, link))
}

/// Tells what is different on the page with the plots.
pub fn tell(pages: &Pages, old: &View, new: &View, by: &By) {
    let mut names = BTreeSet::new();
    let news = |object| {
        let mut news = News::new(plots::PAGE);
        (news.object, news.by) = (object, Some(by.clone()));
        news
    };
    let all: Vec<_> = new
        .areas()
        .map(|(number, area)| {
            let before = old.area(number).map(|area| &area.plots);
            (area, area.plots.changed_since(before))
        })
        .collect();
    if all.iter().map(|(_, changed)| changed.len()).sum::<usize>() > TOLD {
        pages.changed(news(None));
        return;
    }
    for (area, changed) in &all {
        let plots = changed.iter().flat_map(|(was, is)| [was, is]).flatten();
        names.extend(plots.map(|plot: &&Plot| object::name(&area.name, plot.id())));
    }
    for name in names {
        pages.changed(news(Some(name)));
    }
}
