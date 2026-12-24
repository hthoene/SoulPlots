//! `/plot desc`: describes a plot.

use soulkit::arguments;
use soulkit::command::kind::Words;
use soulkit::command::{Before, Optional};
use soulplots_core::flag;

use super::change;
use crate::access::{self, Spot};
use crate::flag::{read, tell};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        text: Option<String> = Optional(Words),
    }
}

pub const COMMAND: Command = Command::new(
    &["desc", "setdescription", "setdesc", "setd", "description", "set desc"],
    "soulplots.set.desc",
    |given, call| {
        let input = Input::read(given)?;
        let caller = call.caller();
        let spot = access::spot(caller, input.plot)?;
        let admin = "soulplots.set.flag.other";
        access::manage(caller, spot, admin)?;
        let Some(text) = input.text else {
            tell(caller, spot, &flag::DESCRIPTION.into(), None)?;
            return change(caller, spot, admin, "setting.desc.removed", |plot| {
                plot.flags.remove(flag::DESCRIPTION);
                Ok(())
            });
        };
        let value = read(caller, &flag::DESCRIPTION.into(), &text)?;
        tell(caller, spot, &flag::DESCRIPTION.into(), Some(&value))?;
        change(caller, spot, admin, "setting.desc.done", |plot| {
            _ = plot.flags.set(flag::DESCRIPTION, value);
            Ok(())
        })
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("setting.desc");
