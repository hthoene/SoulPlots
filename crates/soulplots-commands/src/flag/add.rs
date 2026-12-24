//! `/plot flag add`: adds entries to the list of a flag.

use soulkit::arguments;
use soulkit::command::{Before, Required};
use soulplots_core::plot::AnyFlag;

use super::kind::{OneFlag, ValueOfFlag};
use super::{OTHER, change, read, right, wrong};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Command, PLOT, SoulPlots};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        flag: AnyFlag = Required(OneFlag),
        value: String = Required(ValueOfFlag),
    }
}

pub const COMMAND: Command = Command::new(
    &["flag add", "setflag add", "f add"],
    "soulplots.flag.add",
    |given, call| {
        let input = Input::read(given)?;
        let (caller, flag) = (call.caller(), &input.flag);
        let spot = access::spot(caller, input.plot)?;
        access::manage(caller, spot, OTHER)?;
        let value = read(caller, flag, &input.value)?;
        right::check(caller, flag, &value)?;
        change(caller, spot, flag, |old| match old {
            Some(old) => {
                let both = old.with(&value);
                both.map(Some).map_err(|why| wrong(&why, flag, &input.value))
            }
            None => Ok(Some(value)),
        })
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("flag.add");
