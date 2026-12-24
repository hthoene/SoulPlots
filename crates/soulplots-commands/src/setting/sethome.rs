//! `/plot sethome`: says where one arrives at a plot.

use soulkit::arguments;
use soulkit::command::kind::Choice;
use soulkit::command::{Before, Optional};
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulplots_core::plot::Home;

use super::change;
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots};

/// Takes a home away.
pub const NONE: Choice<()> = Choice(&[(&["none", "unset", "reset", "remove"], ())]);

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        none: Option<()> = Optional(NONE),
    }
}

pub const COMMAND: Command = Command::new(
    &["sethome", "sh", "seth", "set home"],
    "soulplots.set.home",
    |given, call| {
        let input = Input::read(given)?;
        let (caller, player) = (call.caller(), call.player()?);
        let spot = access::spot(caller, input.plot)?;
        let admin = "soulplots.admin.command.sethome";
        if input.none.is_some() {
            return change(caller, spot, admin, "setting.sethome.removed", |plot| {
                plot.edit_more(|more| more.home = None);
                Ok(())
            });
        }
        access::manage(caller, spot, admin)?;
        let home = here(caller, spot, player)?;
        change(caller, spot, admin, "setting.sethome.done", |plot| {
            plot.edit_more(|more| more.home = Some(home));
            Ok(())
        })
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("setting.sethome");

/// Where the player stands, which has to be in the plot.
fn here(caller: Asker<'_>, spot: Spot, player: u128) -> Result<Home, Message> {
    let seen = caller.own();
    let outside = || Message::new("setting.sethome.outside");
    let stand = seen.server.stand(player).ok_or_else(outside)?;
    let [x, y, z] = stand.at;
    #[allow(clippy::cast_possible_truncation, reason = "the world is not that large")]
    let block = BlockPos::new(x.floor() as i32, y.floor() as i32, z.floor() as i32);
    let here = seen.view.here(stand.world, block);
    let plot = here.filter(|here| here.area == spot.area);
    let plot = plot.and_then(|here| seen.view.plot(here));
    let (area, plot) = plot.ok_or_else(outside)?;
    if plot.id() != spot.id {
        return Err(outside());
    }
    let [first_x, first_z] = area.plots.grid().plot(spot.id).min;
    Ok(Home {
        at: [x - f64::from(first_x), y, z - f64::from(first_z)],
        yaw: stand.yaw,
        pitch: stand.pitch,
    })
}
