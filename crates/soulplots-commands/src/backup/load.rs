//! `/plot backup load`: brings back the ground of a backup, or only the beings that a crash has taken.

use soulkit::arguments;
use soulkit::command::confirm::Agreement;
use soulkit::command::kind::{Choice, Whole};
use soulkit::command::{Answer, Before, Optional, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::work::shape_at;

use super::{about, backups, right};
use crate::access::{self, Right, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, ask, begin, look};

/// Only what is not there any more.
const MISSING: Choice<()> = Choice(&[(&["missing"], ())]);

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        number: usize = Required(Whole(1, 100_000)),
        missing: Option<()> = Optional(MISSING),
    }
}

pub const COMMAND: Command =
    Command::new(&["backup load"], "soulplots.backup.load", |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        let spot = access::spot(caller, input.plot)?;
        let (right, agreement) = (right(caller, spot)?, call.agreement());
        Ok(Outcome::later(move |caller| {
            let what = (input.number, input.missing.is_some());
            load(caller, spot, what, right, &agreement)
        }))
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("backup.load");

fn load(
    caller: Asker<'_>,
    spot: Spot,
    (number, only_missing): (usize, bool),
    right: Option<Right>,
    agreement: &Agreement,
) -> Answer<SoulPlots> {
    let id = begin::name(caller, spot);
    let all = backups(caller, spot)?;
    let backup = number.checked_sub(1).and_then(|at| all.get(at));
    let backup = backup.ok_or_else(|| {
        let none = Message::new("backup.load.none");
        none.arg(id.clone()).arg(look::value(number))
    })?;
    let missing = if only_missing {
        let seed = backup.seed;
        Some(seed.ok_or_else(|| Message::new("backup.load.not-arrived").arg(look::value(number)))?)
    } else {
        None
    };
    let fits = |view: &_| {
        let area = access::area(view, spot)?;
        if shape_at(area, spot.id) == backup.shape {
            Ok(())
        } else {
            Err(Message::new("backup.load.shape").arg(id.clone()))
        }
    };
    let seen = caller.own();
    fits(&seen.view)?;
    // Nobody loses anything on a plot without an owner.
    if right.is_some() && !only_missing && !begin::is_never_asked(caller) {
        let sure = Message::new("backup.load.sure").arg(id.clone());
        let sure = sure.arg(about(caller, backup));
        agreement.confirm(begin::question(caller, sure, &[spot], &backup.file)?)?;
    }
    ask::others(caller, "load", spot, &[])?;
    let asked = begin::asked(caller);
    seen.change(|view| {
        fits(view)?;
        let area = access::area(view, spot)?;
        match right {
            Some(right) => drop(right.check(area, spot.id)?),
            // Somebody has claimed it meanwhile.
            None if area.plots.at(spot.id).is_some() => {
                return Err(Message::new("access.changed"));
            }
            None => {}
        }
        let loaded = view.load_plot(spot.area, spot.id, &backup.file, missing, asked);
        loaded.map_err(|why| begin::refused(&why, view, spot))
    })?;
    let key = if only_missing {
        "backup.load.begun-missing"
    } else {
        "backup.load.begun"
    };
    Ok(look::done(Message::new(key).arg(id)).into())
}
