//! What is at a place.

use std::collections::BTreeMap;

use soulkit::pos::BlockPos;
use soulkit_api::{Fault, Reason, Refused, Wrong};
use soulkit_server::sdk;
use soulplots_api::{At, Flags, MOST_PLACES, Place, Places, Values};
use soulplots_core::plot::{AnyFlag, Plot};
use soulplots_core::set;
use soulplots_core::view::{View, WorldKey};

use super::{is_open, open_area, plot_id};

/// Which plot is at a place, or at each of many.
pub fn plots_at(view: &View, world: WorldKey, asked: &At) -> Result<Places, Fault> {
    let missing = |what: &str, field| Fault::from(Wrong::new(what).within(field));
    let places = match (asked.at, &asked.places) {
        (Some(at), None) => return Ok(Places::at(place(view, world, at)?)),
        (None, Some(places)) => places,
        (Some(_), Some(_)) => {
            let what = "there is `at` already, only one of them is possible";
            return Err(missing(what, "places"));
        }
        (None, None) => return Err(missing("it is missing, and so is `places`", "at")),
    };
    if places.len() > MOST_PLACES {
        let text = format!("one call is about at most {MOST_PLACES} places");
        let most = u32::try_from(MOST_PLACES).unwrap_or(u32::MAX);
        return Err(Refused::new(Reason::Limit, text).with("limit", most).into());
    }
    let places = places.iter().map(|at| place(view, world, *at));
    Ok(Places::of_places(places.collect::<Result<_, _>>()?))
}

fn place(view: &View, world: WorldKey, at: sdk::BlockPos) -> Result<Option<Place>, Refused> {
    let Some(here) = view.here(world, block(at)) else {
        return Ok(None);
    };
    let Some(area) = view.area(here.area) else {
        return Ok(None);
    };
    is_open(area)?;
    let name = area.name.to_string();
    Ok(Some(match here.place {
        set::Place::Unowned(id) => Place::plot(name, id.to_string(), false),
        set::Place::Plot(number) => {
            let id = area.plots.get(number).map(Plot::id);
            Place::plot(name, id.map_or_else(String::new, |id| id.to_string()), true)
        }
        set::Place::Road | set::Place::Outside => Place::road(name),
    }))
}

/// What flags come to at a place, which lies in `world`, or on a plot.
pub fn flags_at(view: &View, world: Option<WorldKey>, asked: &Flags) -> Result<Values, Fault> {
    let flags = asked.flags.iter().map(|name| {
        let flag = AnyFlag::find(name, view.foreign());
        let flag = flag.ok_or_else(|| Refused::not_found(&format!("flag {name}")))?;
        Ok::<_, Refused>((name, flag))
    });
    let flags: Vec<_> = flags.collect::<Result<_, _>>()?;
    let values = |plot: Option<&Plot>, defaults: Option<&_>| {
        let values = flags.iter().map(|(name, flag)| {
            let value = defaults.and_then(|defaults| flag.shown(plot, defaults));
            ((*name).clone(), value.map(|(text, _)| text))
        });
        Values::new(values.collect::<BTreeMap<_, _>>())
    };
    match (world, asked.at, &asked.area, &asked.plot) {
        (Some(world), Some(at), None, None) => {
            let here = view.here(world, block(at));
            let area = here.and_then(|here| Some((here, view.area(here.area)?)));
            let Some((here, area)) = area else {
                return Ok(values(None, None));
            };
            is_open(area)?;
            Ok(match here.place {
                set::Place::Road => values(None, Some(&area.rules.roads)),
                set::Place::Plot(plot) => values(area.plots.get(plot), Some(&area.rules.flags)),
                set::Place::Unowned(_) => values(None, Some(&area.rules.flags)),
                set::Place::Outside => values(None, None),
            })
        }
        (None, None, Some(area), Some(plot)) => {
            let (_, area) = open_area(view, area)?;
            let plot = area.plots.at(plot_id(area, plot)?);
            let plot = plot.and_then(|plot| area.plots.get(plot));
            Ok(values(plot, Some(&area.rules.flags)))
        }
        _ => {
            let what = "a call needs either `world` and `at` or `area` and `plot`";
            Err(Wrong::new(what).within("at").into())
        }
    }
}

const fn block(at: sdk::BlockPos) -> BlockPos {
    BlockPos::new(at.x, at.y, at.z)
}
