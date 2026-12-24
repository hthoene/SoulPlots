//! `/plot flag remove`: takes a flag away, or entries out of its list.

use soulkit::arguments;
use soulkit::command::{Before, Optional, Required};
use soulkit::message::Message;
use soulplots_core::flag::{Flag, Value};

use super::kind::{EntryOfFlag, OneFlag};
use super::{OTHER, change, read, right};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, look};

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        flag: Flag = Required(OneFlag),
        value: Option<String> = Optional(EntryOfFlag),
    }
}

pub const COMMAND: Command = Command::new(
    &["flag remove", "setflag remove", "f remove"],
    "soulplots.flag.remove",
    |given, call| {
        let input = Input::read(given)?;
        let (caller, flag) = (call.caller(), input.flag);
        let spot = access::spot(caller, input.plot)?;
        access::manage(caller, spot, OTHER)?;
        access::needs(caller, &right::node(flag))?;
        let area = access::area(&call.own().view, spot)?;
        let (_, plot) = access::owned(area, spot.id)?;
        let unset = || Message::new("flag.remove.unset").arg(look::value(flag.name()));
        let own = plot.flags.get(flag).ok_or_else(unset)?;
        let left = match input.value {
            Some(text) => without(caller, flag, &own, &text)?,
            None => None,
        };
        change(caller, spot, flag, |now| {
            // Somebody else may have changed it since.
            if now == Some(&own) {
                Ok(left)
            } else {
                Err(Message::new("access.changed"))
            }
        })
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("flag.remove");

/// What is left of a value; `None` if that is nothing.
fn without(
    caller: Asker<'_>,
    flag: Flag,
    own: &Value,
    text: &str,
) -> Result<Option<Value>, Message> {
    let gone = read(caller, flag, text)?;
    let missing = |entry: &str| {
        Message::new("flag.remove.not-in")
            .arg(look::value(entry))
            .arg(look::value(flag.name()))
    };
    let (own_entries, gone_entries) = (own.entries(), gone.entries());
    if own_entries.is_empty() {
        return if *own == gone {
            Ok(None)
        } else {
            Err(missing(text))
        };
    }
    if let Some(entry) = gone_entries.iter().find(|entry| !own_entries.contains(entry)) {
        return Err(missing(entry));
    }
    let left: Vec<_> = own_entries
        .into_iter()
        .filter(|entry| !gone_entries.contains(entry))
        .collect();
    if left.is_empty() {
        return Ok(None);
    }
    read(caller, flag, &left.join(",")).map(Some)
}
