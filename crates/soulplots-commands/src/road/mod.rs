//! Roads from schematics, and making those of a world anew.

use soulkit::message::Message;
use soulplots_core::grid::{Plan, PlotId};
use soulplots_core::view::{Area, AreaNo};

use crate::access::{self, Spot};
use crate::{Asker, Command, begin};

soulkit::area! { Command: create, regen, regenall, stop }

/// More layers than a world has.
const MOST_HEIGHT: u32 = 4096;

/// Notes parts of the world whose roads are to be made anew.
fn make(caller: Asker<'_>, area: AreaNo, parts: &[Plan], height: u32) -> Result<usize, Message> {
    let by = begin::who(caller);
    caller.own().change(|view| {
        let place = view.area(area).ok_or_else(access::no_area)?;
        access::is_open(place)?;
        has_roads(place)?;
        let made = view.make_roads(area, parts, height, by);
        made.map_err(|why| {
            let id = PlotId::new(0, 0);
            begin::refused(&why, view, Spot { area, id })
        })
    })
}

/// Between plots without a gap there is nothing to make.
fn has_roads(area: &Area) -> Result<(), Message> {
    if area.plots.grid().road() == 0 {
        return Err(Message::new("roads.none"));
    }
    Ok(())
}

/// The part of the world that lies in one file on the disk.
fn region(x: i32, z: i32) -> Plan {
    let min = [x, z].map(|at| at >> 9 << 9);
    Plan {
        min,
        max: min.map(|at| at + 511),
    }
}

#[cfg(test)]
mod tests {
    use soulplots_core::work::Order;

    use crate::file::Export;
    use crate::testing::{ANNA, Town, confirmed, exports, lines};

    #[test]
    fn roads_become_those_of_the_area() {
        let town = Town::new();
        assert!(matches!(
            exports("/plot createroadschematic", &town.anna())[..],
            [Export::Roads(_)]
        ));
        let told = lines("/plot crs", &town.anna());
        assert_eq!(
            told,
            [
                "The road west of plot 1;1 and the crossing beside it are being saved.",
                "New chunks of world have these roads from now on. /plot regenallroads world makes \
                 the old ones anew."
            ]
        );
        town.plot(1, 1, ANNA);
        let told = lines("/plot crs", &town.anna());
        assert!(told[0].contains("has an owner"), "{told:?}");
        town.plot(2, 1, ANNA);
        lines("/plot merge east", &town.anna());
        let told = lines("/plot crs", &town.anna());
        assert_eq!(
            told,
            ["This plot is joined with others. Go to one that is not."]
        );
    }

    #[test]
    fn roads_are_made_anew_in_parts_and_can_be_stopped() {
        let town = Town::new();
        assert_eq!(
            lines("/plot debugroadregen plot", &town.anna()),
            ["The roads there are being made anew."]
        );
        let [Order::Roads { part, height: 0 }] = town.done()[..] else {
            panic!();
        };
        // Plot 1;1 has ten blocks and four of road.
        assert_eq!(part.max[0] - part.min[0], 13);
        lines("/plot debugroadregen region 5", &town.anna());
        let [Order::Roads { part, height: 5 }] = town.done()[..] else {
            panic!();
        };
        assert_eq!((part.min, part.max), ([0; 2], [511; 2]));

        let told = lines("/plot regenallroads world", &town.console());
        assert!(
            told[0].starts_with("Make all roads of world anew?"),
            "{told:?}"
        );
        assert_eq!(town.done(), []);
        let told = confirmed("/plot rgar world 3", &town.console());
        assert_eq!(
            told.last().unwrap(),
            "The roads of world are being made anew in 2 parts, one after another. /plot \
             regenallroads stop ends it."
        );
        assert_eq!(
            lines("/plot regenallroads stop", &town.console()),
            ["Parts whose roads stay as they are: 2"]
        );
        assert_eq!(town.done(), []);
        assert_eq!(
            lines("/plot regenallroads stop", &town.console()),
            ["No roads are waiting to be made anew."]
        );
    }
}
