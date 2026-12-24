//! Where one arrives at a plot. The commands say which column it is; the plugin finds the height
//! once the chunk is there and lets the player stay where they are until then.

use std::sync::Arc;

use soulkit::message::Message;
use soulplots_core::grid::{Grid, PlotId};
use soulplots_core::plot::{Home, Plot, Standing};
use soulplots_core::settings::Settings;
use soulplots_core::view::{Area, Arrival, Cluster, View};

use crate::access::Spot;
use crate::find::own;
use crate::{Asker, access, ask, look};

/// What other plugins are asked before somebody is taken to a plot.
pub const TELEPORT: &str = "teleport";
/// Lets a player go without waiting.
const NO_DELAY: &str = "soulplots.teleport.delay.bypass";

/// One player who goes somewhere.
#[derive(Clone, Debug, PartialEq)]
pub struct Trip {
    /// Who.
    pub player: u128,
    /// Where to.
    pub to: Goal,
    /// What they are told there.
    pub line: Message,
    /// How many seconds they have to stand still before.
    pub delay: u32,
}

/// Where somebody goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Goal {
    /// To a column of a world.
    Column {
        /// The name of the world.
        world: Arc<str>,
        /// x and z.
        at: [f64; 2],
        /// The height, or the nearest safe one to it; `None`: on the highest block.
        height: Option<f64>,
        /// The direction one looks, in degrees.
        yaw: f32,
        /// How far down one looks, in degrees.
        pitch: f32,
    },
    /// To where one appears in a world.
    Spawn {
        /// The name of the world.
        world: Arc<str>,
    },
}

/// Takes the sender to a plot, with the wait of the settings. An error if another plugin refuses it;
/// it is told the cause.
pub fn go(
    caller: Asker<'_>,
    player: u128,
    to: Goal,
    spot: Spot,
    cause: &str,
) -> Result<Trip, Message> {
    ask::others(caller, TELEPORT, spot, &[("cause", cause.to_owned())])?;
    let seen = caller.own();
    let delay = seen.settings.teleport.delay;
    let waits = delay > 0 && !access::may(caller, NO_DELAY);
    Ok(Trip {
        player,
        to,
        line: Message::new("find.arrived").arg(look::value(look::typed(&seen.view, spot))),
        delay: if waits { delay } else { 0 },
    })
}

/// Takes a player to their oldest plot, without waiting; `None` if they have none. Other plugins
/// have to be asked about the plot.
pub fn at_own(view: &View, settings: &Settings, player: u128) -> Option<(Spot, Trip)> {
    let plots = own::in_order(view, &settings.teleport, player, None);
    let (spot, _) = *plots.first()?;
    let trip = Trip {
        player,
        to: home(view.area(spot.area)?, spot.id, player),
        line: Message::new("find.arrived").arg(look::value(look::typed(view, spot))),
        delay: 0,
    };
    Some((spot, trip))
}

/// Where a player arrives at a plot: at its home, or else where its area says.
pub fn home(area: &Area, id: PlotId, player: u128) -> Goal {
    let plot = area.plots.at(id).and_then(|plot| area.plots.get(plot));
    let first = area.plots.grid().plot(id).min.map(f64::from);
    if let Some(home) = plot.and_then(Plot::home) {
        return at_home(area, first, home);
    }
    let standing = plot.map_or(Standing::Guest, |plot| plot.standing(player));
    let is_guest = matches!(standing, Standing::Guest | Standing::Denied);
    let rules = &area.rules;
    match if is_guest {
        rules.guest_home
    } else {
        rules.home
    } {
        Arrival::Side => before(area, id),
        Arrival::Middle => middle(area, id),
        Arrival::At { x, y, z } => Goal::Column {
            world: Arc::clone(&area.world),
            at: [first[0] + f64::from(x) + 0.5, first[1] + f64::from(z) + 0.5],
            height: y.map(f64::from),
            yaw: 0.0,
            pitch: 0.0,
        },
    }
}

/// The middle of a plot.
pub fn middle(area: &Area, id: PlotId) -> Goal {
    let plot = area.plots.at(id).and_then(|plot| area.plots.get(plot));
    let at = plot.map_or_else(
        || area.plots.grid().middle(id),
        |plot| middle_of(area, plot),
    );
    let mut goal = column(area, at);
    if let (Goal::Column { height, .. }, Some(floor)) = (&mut goal, area.rules.floor) {
        *height = Some(f64::from(floor) + 1.0);
    }
    goal
}

/// The middle of the box around a plot, if it is in the plot; else that of its lowest id.
fn middle_of(area: &Area, plot: &Plot) -> [i32; 2] {
    let grid = area.plots.grid();
    let (mut min, mut max) = ([i32::MAX; 2], [i32::MIN; 2]);
    for lot in plot.lots() {
        let plan = grid.plot(lot.id());
        for axis in 0..2 {
            min[axis] = min[axis].min(plan.min[axis]);
            max[axis] = max[axis].max(plan.max[axis]);
        }
    }
    let at = [0, 1].map(|axis| min[axis].midpoint(max[axis]));
    let is_in = match area.plots.place(at[0], at[1]) {
        soulplots_core::set::Place::Plot(there) => area.plots.at(plot.id()) == Some(there),
        _ => false,
    };
    if is_in { at } else { grid.middle(plot.id()) }
}

/// Out of a plot: the road before it, or where one appears if there is no road.
pub fn outside(area: &Area, id: PlotId) -> Goal {
    let world = Arc::clone(&area.world);
    side(area, id).unwrap_or(Goal::Spawn { world })
}

/// Before a plot, or in its middle if there is no road.
pub fn before(area: &Area, id: PlotId) -> Goal {
    side(area, id).unwrap_or_else(|| middle(area, id))
}

/// Where a player arrives at a cluster: at its home, or else before the plot in its middle.
pub fn cluster(area: &Area, cluster: &Cluster) -> Goal {
    let Some(home) = cluster.home else {
        let id = cluster.middle();
        let plot = area.plots.at(id).and_then(|plot| area.plots.get(plot));
        return before(area, plot.map_or(id, Plot::id));
    };
    let first = cluster.plan(area.plots.grid()).min.map(f64::from);
    at_home(area, first, home)
}

/// At a home that is counted from this block.
fn at_home(area: &Area, first: [f64; 2], home: Home) -> Goal {
    let [x, y, z] = home.at;
    Goal::Column {
        world: Arc::clone(&area.world),
        at: [first[0] + x, first[1] + z],
        height: Some(y),
        yaw: home.yaw,
        pitch: home.pitch,
    }
}

/// The road to the north of a plot, looking at it. Of a merged plot too this is road, because
/// nothing of it lies to the north of its lowest id.
fn side(area: &Area, id: PlotId) -> Option<Goal> {
    let grid = area.plots.grid();
    // The outermost line of the road is wall.
    let away = match grid.road() {
        0 => return None,
        1 | 2 => 1,
        _ => 2,
    };
    Some(column(area, road_before(grid, id, away)))
}

fn road_before(grid: &Grid, id: PlotId, away: i32) -> [i32; 2] {
    let [x, _] = grid.middle(id);
    [x, grid.plot(id).min[1].saturating_sub(away)]
}

/// The middle of a block, on the highest one there, looking south.
fn column(area: &Area, at: [i32; 2]) -> Goal {
    Goal::Column {
        world: Arc::clone(&area.world),
        at: at.map(|at| f64::from(at) + 0.5),
        height: None,
        yaw: 0.0,
        pitch: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use soulplots_core::grid::Side;
    use soulplots_core::set::Plots;

    use super::*;

    /// Plots of 10 blocks, the first one at 3, 3 with a road of 4.
    fn area(road: u32) -> Area {
        let grid = Grid::new(10, road, None).unwrap();
        let mut plots = Plots::new(grid);
        for (x, z) in [(1, 1), (2, 1), (2, 2), (5, 5)] {
            plots.insert(Plot::new(PlotId::new(x, z), 1, 0)).unwrap();
        }
        plots.join(PlotId::new(1, 1), Side::East).unwrap();
        plots.join(PlotId::new(2, 1), Side::South).unwrap();
        Area::new("w", "w", plots)
    }

    fn at(goal: &Goal) -> [f64; 2] {
        let Goal::Column { at, .. } = goal else {
            panic!("{goal:?}");
        };
        *at
    }

    #[test]
    fn the_side_is_road_and_the_middle_is_plot() {
        for road in 1..8 {
            let area = area(road);
            for id in [PlotId::new(1, 1), PlotId::new(5, 5), PlotId::new(-3, 0)] {
                let place = |goal: Goal| {
                    #[allow(clippy::cast_possible_truncation, reason = "small numbers")]
                    let [x, z] = at(&goal).map(|at| at.floor() as i32);
                    let is_wall = area.plots.grid().is_wall(x, z);
                    (area.plots.place(x, z), is_wall)
                };
                let (on, is_wall) = place(home(&area, id, 9));
                assert_eq!(on, soulplots_core::set::Place::Road);
                assert_eq!(is_wall, road < 3);
                let (on, _) = place(middle(&area, id));
                assert_ne!(on, soulplots_core::set::Place::Road);
            }
        }
        let area = area(0);
        let id = PlotId::new(5, 5);
        assert_eq!(home(&area, id, 9), middle(&area, id));
        assert!(matches!(outside(&area, id), Goal::Spawn { .. }));
    }

    #[test]
    fn a_home_counts_from_the_first_block() {
        let mut area = area(4);
        let id = PlotId::new(5, 5);
        let first = area.plots.grid().plot(id).min.map(f64::from);
        let mut rules = (*area.rules).clone();
        rules.home = Arrival::Middle;
        rules.guest_home = Arrival::At {
            x: 2,
            y: Some(70),
            z: -1,
        };
        area.rules = rules.into();
        assert_eq!(home(&area, id, 1), middle(&area, id));
        assert_eq!(at(&home(&area, id, 9)), [first[0] + 2.5, first[1] - 0.5]);
        let number = area.plots.at(id).unwrap();
        let set = area.plots.change(number, |plot| {
            let home = Home {
                at: [1.5, 65.0, 2.0],
                yaw: 90.0,
                pitch: 0.0,
            };
            plot.edit_more(|more| more.home = Some(home));
        });
        assert_eq!(set, Ok(()));
        assert_eq!(at(&home(&area, id, 9)), [first[0] + 1.5, first[1] + 2.0]);
    }
}
