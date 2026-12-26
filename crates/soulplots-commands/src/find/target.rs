//! `/plot target`: points the sender's compass to a plot.

use soulkit::arguments;
use soulkit::command::kind::Kind;
use soulkit::command::{Caller, Fault, Offers, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::view::{AreaNo, WorldKey};

use crate::access::{self, Spot};
use crate::arrive::{self, Goal};
use crate::kind::OnePlot;
use crate::{Asker, Command, Effect, PLOT, SoulPlots, look};

const NEAREST: &str = "nearest";

#[derive(Clone, Copy, Debug)]
enum Aim {
    Plot(Spot),
    Nearest,
}

#[derive(Clone, Copy, Debug)]
struct OneAim;

impl Kind<SoulPlots> for OneAim {
    type Value = Aim;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulPlots>) -> Result<Aim, Fault> {
        if text.eq_ignore_ascii_case(NEAREST) {
            return Ok(Aim::Nearest);
        }
        OnePlot.parse(text, caller).map(Aim::Plot)
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        offers.add(NEAREST);
        OnePlot.suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("find.kind.target")
    }
}

arguments! {
    struct Input for SoulPlots {
        plot: Aim = Required(OneAim),
    }
}

pub const COMMAND: Command = Command::new(&["target"], "soulplots.target", |given, call| {
    let aim = Input::read(given)?.plot;
    let (caller, who) = (call.caller(), call.player()?);
    let seen = caller.own();
    let (world, at) = seen.server.position(who).ok_or_else(access::no_area)?;
    let spot = match aim {
        Aim::Plot(spot) => access::spot(caller, Some(spot))?,
        Aim::Nearest => {
            let nearest = nearest(caller, world, [at.x, at.z]);
            nearest.ok_or_else(|| Message::new("find.target.none"))?
        }
    };
    let name = look::typed(&seen.view, spot);
    if seen.view.world_of(spot.area) != Some(world) {
        return Err(Message::new("find.target.other-world").arg(name).into());
    }
    let goal = arrive::middle(access::area(&seen.view, spot)?, spot.id);
    let Goal::Column { at, .. } = goal else {
        return Err(access::no_area().into());
    };
    Ok(Outcome::Own(Effect::Point {
        who,
        world,
        at,
        line: Message::new("find.target.done").arg(name),
    }))
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("find.target");

/// The plot with an owner whose edge is nearest, besides the one this column is in.
fn nearest(caller: Asker<'_>, world: WorldKey, at: [i32; 2]) -> Option<Spot> {
    let view = &caller.own().view;
    let areas = view.world(world)?.iter();
    let areas = areas.filter_map(|&number| Some((number, view.area(number)?)));
    let plots = areas
        .filter(|(_, area)| area.is_open)
        .flat_map(|(number, area)| {
            let grid = area.plots.grid();
            area.plots.iter().map(move |(_, plot)| {
                let far = plot.lots().iter().map(|lot| {
                    let plan = grid.plot(lot.id());
                    let along = |axis: usize| {
                        let (min, max) = (plan.min[axis], plan.max[axis]);
                        i64::from(at[axis]) - i64::from(at[axis].clamp(min, max))
                    };
                    along(0).pow(2) + along(1).pow(2)
                });
                let id = plot.id();
                (far.min().unwrap_or(i64::MAX), number, id)
            })
        });
    let others = plots.filter(|(far, ..)| *far > 0);
    let (_, area, id) = others.min_by_key(|&(far, area, id): &(i64, AreaNo, _)| (far, area, id))?;
    Some(Spot { area, id })
}
