//! `/plot flag set`: gives a flag a value.

use soulkit::arguments;
use soulkit::command::{Before, Required};
use soulplots_core::plot::AnyFlag;

use super::kind::{OneFlag, ValueOfFlag};
use super::{OTHER, change, read, right};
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
    &["flag set", "setflag set", "f set"],
    "soulplots.set.flag",
    |given, call| {
        let input = Input::read(given)?;
        let (caller, flag) = (call.caller(), &input.flag);
        let spot = access::spot(caller, input.plot)?;
        access::manage(caller, spot, OTHER)?;
        let value = read(caller, flag, &input.value)?;
        right::check(caller, flag, &value)?;
        change(caller, spot, flag, |_| Ok(Some(value)))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("flag.set");
