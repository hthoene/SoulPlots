//! Orders that change the ground of a plot.

use std::sync::Arc;

use soulkit::message::Message;
use soulplots_core::schematic::Name;
use soulplots_core::view::WorkNo;
use soulplots_core::work::{Component, Ordered};

use super::by::{By, Rights, Sent};
use super::reply::{Refusal, Reply};
use crate::access::{self, Right, Spot};
use crate::arrive::Trip;
use crate::merge::{self, Way};
use crate::{Asker, begin, file, ground};

/// What to do with a plot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Puts the untouched ground back.
    Clear,
    /// Gives it up and puts the untouched ground back. Nobody gets money for it.
    Delete,
    /// Joins it with plots of the same owners beside it.
    Merge(Way),
    /// Makes plots of its parts again.
    Unlink,
    /// Copies it to there.
    Copy(Spot),
    /// Brings it to there.
    Move(Spot),
    /// Exchanges it with that one.
    Swap(Spot),
    /// Puts a schematic on it.
    Paste(Name),
    /// Gives a part of it other blocks.
    Set(Component, String),
    /// Gives it another biome.
    Biome(String),
}

/// A work that has begun.
#[derive(Clone, Debug, PartialEq)]
pub struct Begun {
    /// Its number.
    pub work: WorkNo,
    /// Whether it had begun before, by the same order.
    pub is_known: bool,
    /// Who has to be brought out.
    pub trips: Vec<Trip>,
}

/// Begins a work as its command does. `id` is the number the plugin has given its order: as long as
/// the work of an order is noted, the same order again begins nothing and is answered with it.
pub fn work(
    caller: Asker<'_>,
    by: &By,
    id: u128,
    spot: Spot,
    deed: Deed,
) -> Result<Reply<Begun>, Refusal> {
    let rights = Rights::All;
    let sent = Sent { caller, by, rights };
    let order = Arc::new(Ordered {
        id,
        plugin: by.plugin.as_ref().into(),
    });
    if let Some(begun) = known(&sent, &order) {
        return Ok(Reply::Now(begun));
    }
    let Deed::Paste(name) = deed else {
        return once(&sent, &order, |sent| begin(sent, &order, spot, &deed)).map(Reply::Now);
    };
    // What is refused anyway is refused at once.
    let spot = access::spot(&sent, Some(spot))?;
    Right::of_plugin().check(access::area(&caller.own().view, spot)?, spot.id)?;
    Ok(by.later(rights, move |sent| {
        once(sent, &order, |sent| {
            let right = Right::of_plugin();
            let (work, _) = file::paste(sent, spot, right, &name, Some(&order))?;
            Ok((work, Vec::new()))
        })
    }))
}

/// The work of this order, if it has begun already.
fn known(sent: &Sent<'_>, order: &Ordered) -> Option<Begun> {
    let view = sent.caller.own().server.newest();
    let (work, _) = view.works().ordered(order)?;
    Some(Begun {
        work,
        is_known: true,
        trips: Vec::new(),
    })
}

/// Begins it unless the same order comes in at the same moment and is faster. Then whatever is in
/// its way is that one's work.
fn once(
    sent: &Sent<'_>,
    order: &Ordered,
    begin: impl FnOnce(&Sent<'_>) -> Result<(WorkNo, Vec<Trip>), Message>,
) -> Result<Begun, Refusal> {
    match begin(sent) {
        Ok((work, trips)) => Ok(Begun {
            work,
            is_known: false,
            trips,
        }),
        Err(why) => known(sent, order).ok_or_else(|| why.into()),
    }
}

fn begin(
    sent: &Sent<'_>,
    order: &Arc<Ordered>,
    spot: Spot,
    deed: &Deed,
) -> Result<(WorkNo, Vec<Trip>), Message> {
    let (right, order) = (Right::of_plugin(), Some(order));
    let spot = access::spot(sent, Some(spot))?;
    let to = |goal: Spot| Ok::<_, Message>([spot, access::spot(sent, Some(goal))?]);
    let work = match deed {
        Deed::Clear => return ground::clear(sent, spot, right, order),
        Deed::Delete => {
            let trips = if sent.caller.own().settings.teleport.on_delete {
                begin::empty(sent, spot)?
            } else {
                Vec::new()
            };
            let what = ("delete", &[][..]);
            let work = begin::ordered(sent, spot, right, what, order, |view, plot, by| {
                view.delete(spot.area, plot, by)
            })?;
            return Ok((work, trips));
        }
        Deed::Merge(way) => merge::merge(sent, spot, right, *way, order),
        Deed::Unlink => merge::unlink(sent, spot, right, true, order),
        Deed::Copy(goal) => ground::copy(sent, right, to(*goal)?, order),
        Deed::Move(goal) => ground::relocate(sent, right, to(*goal)?, order),
        Deed::Swap(goal) => ground::swap(sent, [right; 2], to(*goal)?, order),
        Deed::Set(component, blocks) => ground::set(sent, spot, right, (*component, blocks), order),
        Deed::Biome(name) => ground::set_biome(sent, spot, right, name, order),
        // It reads a file first.
        Deed::Paste(name) => file::paste(sent, spot, right, name, order).map(|(work, _)| work),
    };
    Ok((work?, Vec::new()))
}
