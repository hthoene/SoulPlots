//! `/plot alias`: gives a plot a name.

use soulkit::arguments;
use soulkit::command::kind::{Choice, Word};
use soulkit::command::{Before, Optional, Outcome};
use soulkit::message::Message;
use soulplots_core::plot::{NameError, Plot};

use super::change;
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, look};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Set,
    Remove,
}

const WHAT: Choice<What> = Choice(&[(&["set"], What::Set), (&["remove"], What::Remove)]);

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        what: Option<What> = Optional(WHAT),
        name: Option<String> = Optional(Word),
    }
}

pub const COMMAND: Command = Command::new(
    &[
        "alias",
        "setalias",
        "sa",
        "name",
        "rename",
        "setname",
        "seta",
        "nameplot",
        "set alias",
    ],
    "soulplots.alias.set",
    |given, call| {
        let input = Input::read(given)?;
        let caller = call.caller();
        let spot = access::spot(caller, input.plot)?;
        if input.what == Some(What::Remove) {
            access::needs(caller, "soulplots.alias.remove")?;
            let admin = "soulplots.admin.alias.remove";
            return change(caller, spot, admin, "setting.alias.removed", |plot| {
                if plot.alias().is_none() {
                    return Err(Message::new("setting.alias.none"));
                }
                plot.set_alias(None).map_err(|why| wrong(why, ""))
            });
        }
        let Some(name) = input.name else {
            return Err(Message::new("setting.alias.missing").into());
        };
        check(caller, &name)?;
        let admin = "soulplots.admin.alias.set";
        let set = change(caller, spot, admin, "setting.alias.done", |plot| {
            name_plot(plot, &name)
        })?;
        Ok(match set {
            Outcome::Reply(lines) => {
                let lines = lines.into_iter();
                let named = lines.map(|line| line.arg(look::value(Message::colored(&*name))));
                Outcome::Reply(named.collect())
            }
            other => other,
        })
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("setting.alias");

fn is_player(caller: Asker<'_>, name: &str) -> bool {
    caller.player(name).is_some() || caller.own().server.knows_name(name)
}

/// Whether a plot can have this name beside those of players, whom `/plot visit` finds as well.
pub fn check(caller: Asker<'_>, name: &str) -> Result<(), Message> {
    if is_player(caller, name) {
        let line = Message::new("setting.alias.player");
        return Err(line.arg(look::value(name.to_owned())));
    }
    Ok(())
}

/// Gives a plot a name.
pub fn name_plot(plot: &mut Plot, name: &str) -> Result<(), Message> {
    plot.set_alias(Some(name)).map_err(|why| wrong(why, name))
}

fn wrong(why: NameError, name: &str) -> Message {
    match why {
        NameError::Length => Message::new("setting.alias.length"),
        NameError::Space => Message::new("setting.alias.space"),
        NameError::Reserved => {
            Message::new("setting.alias.reserved").arg(look::value(name.to_owned()))
        }
    }
}
