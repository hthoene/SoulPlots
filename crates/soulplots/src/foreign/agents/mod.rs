//! What AI agents do with plots, as functions by the agreement of `SoulKit` (`docs/tools.md` there).
//! Whoever offers them to agents, such as `SoulMCP`, need not know `SoulPlots`.
//!
//! For the server they are the functions for other plugins, beside which nothing is decided here. For a
//! player they are the commands, see [`behalf`].

mod behalf;
mod change;
mod ground;
mod records;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use soulkit::command::players::NoPlayer;
use soulkit::message::Message;
use soulkit::uuid;
use soulkit_api::tools::{Bound, Caller, Instead, Tool, Tools};
use soulkit_api::{Fault, Reason, Refused, Wrong};
use soulkit_server::api::Gate;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, Uuid};
use soulkit_server::{who, worlds};
use soulplots_api as api;
use soulplots_commands::Server as _;
use soulplots_commands::access::Spot;
use soulplots_commands::foreign::described;
use soulplots_core::view::View;

use super::caller::Call;
use super::{follow, here, list, orders, world, world_of};
use crate::plugin::SoulPlots;
use crate::rights::key;
pub use behalf::quoted;
use records::{Found, Here, Lot, Meaning, Meanings, Plots, Search, Short, Sought, Which};

const GUIDE: &str = include_str!("guide.md");
/// Plots in a list.
const MOST_LISTED: u32 = 200;
/// Milliseconds of a day.
const DAY: i64 = 86_400_000;
/// What only reads keeps to all of them.
const READS: [Bound; 3] = [Bound::Player, Bound::Area, Bound::Blocks];

/// Knows the names of players by their UUIDs.
type Names<'a> = &'a dyn Fn(u128) -> Option<String>;

/// Offers the functions.
pub fn register(load: &mut Load<SoulPlots, Concurrent>, gate: &Arc<Gate>) -> Result<()> {
    let tools = Tools::new(load, "soulplots")
        .guide(GUIDE.trim_end())
        .watched(Gate::clone(gate))
        // Names have to be looked up, and payments are written to the disk.
        .in_background();
    let tools = reading(tools);
    let tools = change::tools(tools);
    ground::tools(tools, gate).register()?;
    Ok(())
}

type Offered<'a> = Tools<'a, SoulPlots, Concurrent>;

fn reading(tools: Offered<'_>) -> Offered<'_> {
    tools
        .add_by(
            Tool::read(
                "areas",
                "Lists the areas with plots: their worlds, how large plots and roads are, the heights of \
                 the ground and how many plots are taken.",
            )
            .title("Areas with plots")
            .heeds(READS),
            |plugin, _, _, ()| {
                let levels = |area| plugin.server.levels(area);
                let id = |world| worlds::name(world_of(world)).map(|name| name.id);
                Ok(list::areas(&plugin.areas.get(), &levels, &id))
            },
        )
        .add_by(
            Tool::read(
                "plot",
                "Whose plot is this? Shows one plot by its id or by a block on it: owners, who may build, \
                 flags, its boxes of blocks, and whether it is free. It also says whether a place is a road.",
            )
            .title("One plot")
            .heeds(READS)
            .foreign(),
            |plugin, ctx, caller, input| plot(plugin, ctx, caller, &input),
        )
        .add_by(
            Tool::read(
                "plots",
                "Lists plots that are taken, such as all of one player, in parts. Use plot for \
                 everything about one of them.",
            )
            .title("List plots")
            .heeds(READS)
            .foreign(),
            plots,
        )
        .add_by(
            Tool::read(
                "flags",
                "Explains the flags of plots: what each does and which values it takes. Look here \
                 before you set one with change.",
            )
            .title("Flags of plots")
            .heeds(READS)
            .foreign(),
            |plugin, _, _, input: Sought| {
                let say = |message: &Message| plugin.kit.texts().plain(message);
                Ok(meanings(&plugin.areas.get(), input.search.as_deref(), &say))
            },
        )
}

/// Plots name people, which a plugin in the sandbox is told only if the operator lets it. It cannot name
/// an agent: `SoulKit` leaves that away.
fn is_for_agent(caller: &Caller<'_>) -> Result<(), Refused> {
    caller.agent.as_ref().map(drop).ok_or_else(|| {
        let text = "only for agents, whose name stands in `_by.agent`; plugins call `plot.get`";
        Refused::new(Reason::NotAllowed, text)
    })
}

/// A player by name or UUID. Waits, if the server has never seen the name.
fn player(named: &str) -> Result<u128, Refused> {
    if let Some(id) = uuid::read(named) {
        return Ok(id);
    }
    let known = who::known(named).map_err(|why| match why {
        NoPlayer::Unknown => Refused::not_found(&format!("player {named}")),
        NoPlayer::NoAnswer => {
            let text = "nobody knows this name here, and the service of Mojang does not answer";
            Refused::new(Reason::Busy, text)
        }
    })?;
    Ok(known.id)
}

fn name(names: Names<'_>, id: u128) -> String {
    names(id).unwrap_or_else(|| uuid::write(id))
}

fn plot(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    caller: &Caller<'_>,
    input: &Which,
) -> Result<Found, Instead> {
    is_for_agent(caller)?;
    behalf::may(
        &Call::new(plugin, Some(ctx), caller.plugin),
        caller,
        &["soulplots.info"],
    )?;
    follow(plugin, input.versions);
    let view = plugin.areas.get();
    let which = match (&input.area, &input.plot, &input.world, input.at) {
        (Some(area), Some(plot), None, None) => api::Which::of(area, plot),
        (None, None, Some(named), Some(at)) => {
            let world =
                worlds::find(&named.0).map_or_else(|| world(&named.0), |it| Ok(key(it.0)))?;
            let asked = api::At {
                world: named.0.clone(),
                at: Some(at),
                places: None,
            };
            let Some(place) = here::plots_at(&view, world, &asked)?.place else {
                return Ok(Found {
                    here: Here::Nothing,
                    area: None,
                    plot: None,
                });
            };
            let Some(plot) = place.plot else {
                return Ok(Found {
                    here: Here::Road,
                    area: Some(place.area),
                    plot: None,
                });
            };
            api::Which::of(place.area, plot)
        }
        _ => {
            let what = "either `area` and `plot`, or `world` and `at`, and not both";
            return Err(Wrong::new(what).into());
        }
    };
    let now_ms = plugin.server.now_ms();
    let told = one(&view, which, input.versions, (now_ms, &who::name))?;
    Ok(Found {
        here: Here::Plot,
        area: Some(told.area.clone()),
        plot: Some(told),
    })
}

/// Everything about a plot, for people.
fn one(
    view: &View,
    mut which: api::Which,
    has_versions: bool,
    (now_ms, names): (i64, Names<'_>),
) -> Result<Lot, Fault> {
    which.versions = has_versions;
    let told = list::one(view, &which)?;
    let people = |all: Vec<api::Who>| {
        let one = |who: api::Who| match who {
            api::Who::Player(id) => name(names, id.to_u128()),
            other => other.to_string(),
        };
        all.into_iter().map(one).collect()
    };
    let area = view.find(&told.area).map(|(_, area)| area);
    let is_locked = |area: &soulplots_core::view::Area| {
        let mut parts = told.plots.iter();
        parts.any(|id| super::plot_id(area, id).is_ok_and(|id| area.locks.by(id).is_some()))
    };
    Ok(Lot {
        in_work: area.is_some_and(is_locked),
        area: told.area,
        world: told.world,
        plot: told.plot,
        parts: told.plots,
        boxes: told.boxes,
        owned: told.owned,
        owners: owners(names, told.owners),
        trusted: people(told.trusted),
        added: people(told.added),
        denied: people(told.denied),
        alias: told.alias,
        claimed_days_ago: told.claimed.map(|at| (now_ms - at).max(0) / DAY),
        flags: told.flags,
        versions: has_versions.then_some(told.versions),
    })
}

fn owners(names: Names<'_>, owners: Vec<Uuid>) -> Vec<String> {
    let owners = owners.into_iter();
    owners.map(|id| name(names, id.to_u128())).collect()
}

fn plots(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    caller: &Caller<'_>,
    input: Search,
) -> Result<Plots, Instead> {
    is_for_agent(caller)?;
    if !(1..=MOST_LISTED).contains(&input.count) {
        let what = format!("it is from 1 to {MOST_LISTED}");
        return Err(Wrong::new(what).within("count").into());
    }
    let owner = input.owner.as_deref().map(player).transpose()?;
    let member = input.member.as_deref().map(player).transpose()?;
    if let Some(own) = caller.player.map(Uuid::to_u128) {
        // As the filters of `/plot list` ask for them.
        let filter = match (owner, member) {
            (Some(owner), _) if owner == own => "mine",
            (Some(_), _) => "player",
            (None, Some(member)) if member == own => "shared",
            (None, Some(_)) => {
                let text = "for a player only their own memberships can be listed";
                return Err(Refused::new(Reason::NotAllowed, text).into());
            }
            (None, None) if input.area.is_some() => "area",
            (None, None) => "all",
        };
        let call = Call::new(plugin, Some(ctx), caller.plugin);
        let node = format!("soulplots.list.{filter}");
        behalf::may(&call, caller, &["soulplots.list", &node])?;
    }
    Ok(some(
        &plugin.areas.get(),
        input,
        [owner, member],
        &who::name,
    )?)
}

fn some(
    view: &View,
    input: Search,
    [owner, member]: [Option<u128>; 2],
    names: Names<'_>,
) -> Result<Plots, Fault> {
    let mut list = api::List::all();
    list.area = input.area;
    (list.owner, list.member) = (owner.map(Uuid::from_u128), member.map(Uuid::from_u128));
    (list.after, list.count) = (input.after, input.count);
    list.only = Some(vec![api::Part::Ground, api::Part::Owners, api::Part::Rest]);
    let page = list::some(view, &list)?;
    let plots = page.entries.into_iter().map(|plot| Short {
        area: plot.area,
        plot: plot.plot,
        parts: u32::try_from(plot.plots.len()).unwrap_or(u32::MAX),
        owners: owners(names, plot.owners),
        alias: plot.alias,
    });
    Ok(Plots {
        plots: plots.collect(),
        next: page.next,
    })
}

/// The flags whose name or meaning has a word.
fn meanings(view: &View, search: Option<&str>, say: &dyn Fn(&Message) -> String) -> Meanings {
    let search = search.map(str::trim).filter(|search| !search.is_empty());
    let word = search.map(str::to_lowercase).unwrap_or_default();
    let flags = described(view).filter_map(|(flag, about, values)| {
        let (name, about) = (flag.name().to_owned(), say(&about));
        let is_meant = name.contains(&word) || about.to_lowercase().contains(&word);
        is_meant.then(|| Meaning {
            name,
            about,
            values: search.map(|_| say(&values)),
        })
    });
    Meanings {
        flags: flags.collect(),
    }
}

/// The plot that is meant, by its lowest id.
fn spot(call: &Call<'_>, area: &str, plot: &str) -> Result<Spot, Fault> {
    let spot = super::change::spot(call, area, plot)?;
    let id = orders::base(&call.view(), spot);
    Ok(Spot { id, ..spot })
}

/// Nothing of a plot, with the roads around it where its walls and signs are, may lie outside of the area
/// a call is bound to. `has_heights`: from the lowest to the highest block.
fn is_within(
    call: &Call<'_>,
    caller: &Caller<'_>,
    spot: Spot,
    has_heights: bool,
) -> Result<(), Fault> {
    use soulkit::command::Caller as _;

    let Some(bound) = &caller.area else {
        return Ok(());
    };
    let view = call.view();
    let area = view.area(spot.area);
    let area = area.ok_or_else(|| Refused::not_found("area"))?;
    let loaded = call.own().server.loaded_world(&area.world);
    let is_there = loaded.is_some_and(|loaded| {
        let heights = has_heights.then_some(loaded.heights);
        world(&bound.world).is_ok_and(|world| world == loaded.key)
            && contains(&view, spot, [bound.from, bound.to], heights)
    });
    if is_there {
        return Ok(());
    }
    let text = "the plot with the walls and roads around it does not lie completely in the area you may \
                change, or that does not reach from the lowest to the highest block of the world";
    Err(Refused::new(Reason::NotAllowed, text).into())
}

/// Whether a box holds a plot with the roads around it.
fn contains(
    view: &View,
    spot: Spot,
    corners: [soulkit_server::sdk::BlockPos; 2],
    heights: Option<[i32; 2]>,
) -> bool {
    let Some(area) = view.area(spot.area) else {
        return false;
    };
    let [one, two] = corners;
    let is_in = |from: i32, to: i32, one: i32, two: i32| one.min(two) <= from && to <= one.max(two);
    let grid = area.plots.grid();
    let plot = area.plots.at(spot.id).and_then(|plot| area.plots.get(plot));
    let ids = plot.map_or_else(
        || vec![spot.id],
        |plot| {
            plot.lots()
                .iter()
                .map(soulplots_core::plot::Lot::id)
                .collect()
        },
    );
    let is_flat = ids.into_iter().all(|id| {
        let (plan, road) = (grid.plot(id), grid.road());
        let [from, to] = [plan.min.map(|at| at - road), plan.max.map(|at| at + road)];
        is_in(from[0], to[0], one.x, two.x) && is_in(from[1], to[1], one.z, two.z)
    });
    is_flat && heights.is_none_or(|[low, high]| is_in(low, high, one.y, two.y))
}
