//! Areas and plots with everything they have.

use soulkit_api::{Fault, Page, Wrong};
use soulkit_server::sdk::Uuid;
use soulplots_api::{self as api, Ground, Heights, Kind, List, Part};
use soulplots_core::blank::Levels;
use soulplots_core::flag::ForeignFlags;
use soulplots_core::grid::{Plan, PlotId};
use soulplots_core::plot::{Plot, Role};
use soulplots_core::view::{Area, AreaNo, View, WorldKey};

use super::values::{Values, home, owners, people};
use super::{open_area, plot_id};

/// How many plots a part has at most.
const MOST: u32 = 1000;

/// All areas. `levels` and `id` know the heights of the ground and the ids of worlds.
pub fn areas(
    view: &View,
    levels: &dyn Fn(AreaNo) -> Option<Levels>,
    id: &dyn Fn(WorldKey) -> Option<String>,
) -> api::Areas {
    let areas = view.areas().map(|(number, area)| {
        let grid = area.plots.grid();
        let kind = if area.is_single() {
            Kind::Single
        } else if grid.extent().is_some() {
            Kind::Partial
        } else if area.rules.is_augmented {
            Kind::Augmented
        } else {
            Kind::Normal
        };
        let sizes = (
            grid.size().map(i32::unsigned_abs),
            grid.road().unsigned_abs(),
        );
        let ends = [grid.limits().min, grid.limits().max].map(|id| id.to_string());
        let mut told = api::Area::new((&*area.name, &*area.world), kind, sizes, ends);
        told.world_id = view.world_of(number).and_then(id);
        told.plots = u32::try_from(area.plots.len()).unwrap_or(u32::MAX);
        let heights = |levels: Levels| {
            let ground = [levels.lowest, levels.floor, levels.wall];
            Heights::new(ground, area.rules.heights)
        };
        told.heights = levels(number).map(heights);
        told.open = area.is_open;
        told
    });
    api::Areas::new(areas.collect())
}

/// The plot with this id, whether somebody owns it or not.
pub fn one(view: &View, which: &api::Which) -> Result<api::Plot, Fault> {
    let (_, area) = open_area(view, &which.area)?;
    let id = plot_id(area, &which.plot)?;
    let number = area.plots.at(id);
    if let Some(plot) = number.and_then(|number| area.plots.get(number)) {
        return Ok(tell(area, plot, view.foreign(), |_| true, which.versions));
    }
    let mut free = api::Plot::new(&*area.name, &*area.world, id.to_string());
    free.plots = vec![id.to_string()];
    free.boxes = vec![ground(area, id)];
    if which.versions {
        let values = Values {
            plot: None,
            foreign: view.foreign(),
        };
        free.versions = values.versions(|_| true);
    }
    Ok(free)
}

/// A part of the plots with an owner. They come by the numbers they have until the areas are read
/// again: nothing has to be sorted, and going on needs no plot that may be gone.
pub fn some(view: &View, list: &List) -> Result<Page<api::Plot>, Fault> {
    let wrong = |field, what: &str| Fault::from(Wrong::new(what).within(field));
    if !(1..=MOST).contains(&list.count) {
        return Err(wrong("count", "it is from 1 to 1000"));
    }
    let after = list.after.as_deref().map(|after| {
        let (area, plot) = after.split_once('.')?;
        Some((area.parse::<u32>().ok()?, plot.parse::<u32>().ok()?))
    });
    let (first, behind) = match after {
        Some(None) => return Err(wrong("after", "it is not the `next` of a part")),
        Some(Some((area, plot))) => (area, plot.saturating_add(1)),
        None => (0, 0),
    };
    let only = list.area.as_deref();
    let only = only.map(|name| open_area(view, name)).transpose()?;
    let areas = view.areas().filter(|(number, area)| {
        area.is_open && number.number() >= first && only.is_none_or(|(only, _)| only == *number)
    });
    let owner = list.owner.map(Uuid::to_u128);
    let member = list.member.map(Uuid::to_u128);
    let plots = areas.flat_map(|(number, area)| {
        let from = if number.number() == first { behind } else { 0 };
        let plots: Box<dyn Iterator<Item = _>> = match owner {
            None => Box::new(area.plots.iter_from(from)),
            Some(owner) => {
                let mut plots: Vec<_> = area.plots.of(owner).collect();
                plots.retain(|(plot, _)| plot.number() >= from);
                plots.sort_unstable_by_key(|(plot, _)| *plot);
                Box::new(plots.into_iter())
            }
        };
        plots.map(move |(plot, record)| (number, area, plot, record))
    });
    let is_member = |plot: &Plot| {
        member.is_none_or(|player| {
            let role = plot.members.named(player);
            matches!(role, Some(Role::Trusted | Role::Added))
        })
    };
    let plots = plots.filter(|(.., plot)| is_member(plot));
    let has = |part| {
        let only = list.only.as_ref();
        only.is_none_or(|only| only.contains(&part))
    };
    let told =
        plots.map(|(.., area, _, plot)| tell(area, plot, view.foreign(), has, list.versions));
    let count = usize::try_from(list.count).unwrap_or(usize::MAX);
    Ok(Page::fill(told, count, |plot| mark(view, plot)))
}

/// How a part names its last plot.
fn mark(view: &View, plot: &api::Plot) -> String {
    let area = view.find(&plot.area);
    let mark = area.and_then(|(number, area)| {
        let id = plot_id(area, &plot.plot).ok()?;
        Some((number.number(), area.plots.at(id)?.number()))
    });
    let (area, plot) = mark.unwrap_or_default();
    format!("{area}.{plot}")
}

/// A plot with those of its parts that somebody wants, and with their versions.
fn tell(
    area: &Area,
    plot: &Plot,
    foreign: &ForeignFlags,
    wants: impl Fn(Part) -> bool,
    has_versions: bool,
) -> api::Plot {
    let values = Values {
        plot: Some(plot),
        foreign,
    };
    let mut told = api::Plot::new(&*area.name, &*area.world, plot.id().to_string());
    told.owned = true;
    if wants(Part::Ground) {
        let lots = plot.lots().iter();
        told.plots = lots.clone().map(|lot| lot.id().to_string()).collect();
        told.boxes = lots.map(|lot| ground(area, lot.id())).collect();
    }
    if wants(Part::Owners) {
        told.owners = owners(plot);
    }
    if wants(Part::Members) {
        told.trusted = people(plot, Role::Trusted);
        told.added = people(plot, Role::Added);
        told.denied = people(plot, Role::Denied);
    }
    if wants(Part::Flags) {
        told.flags = values.flags();
    }
    if wants(Part::Rest) {
        told.claimed = Some(plot.claimed_ms);
        told.alias = plot.alias().map(str::to_owned);
        told.home = home(plot);
        let ratings = plot.more().map_or(0, |more| more.ratings.len());
        told.ratings = u32::try_from(ratings).unwrap_or(u32::MAX);
    }
    if has_versions {
        told.versions = values.versions(wants);
    }
    told
}

fn ground(area: &Area, id: PlotId) -> Ground {
    let Plan { min, max } = area.plots.grid().plot(id);
    let ([min_x, min_z], [max_x, max_z]) = (min, max);
    Ground {
        min_x,
        min_z,
        max_x,
        max_z,
    }
}
