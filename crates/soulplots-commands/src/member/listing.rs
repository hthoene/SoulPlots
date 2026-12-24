//! Putting players into one of the three lists, for the commands `trust`, `add` and `deny`.

use soulkit::arguments;
use soulkit::command::args::Reader;
use soulkit::command::players::{Everyone, PlayerNames, Players, SomePlayers};
use soulkit::command::run::{Answer, Call};
use soulkit::command::{Before, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::plot::{Plot, Role, TooManyMembers};

use super::out;
use crate::access::{self, Right, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Effect, SoulPlots, look};

/// How many players one line can name.
pub const MOST: usize = 50;

arguments! {
    pub(super) struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        players: PlayerNames = Required(SomePlayers(Everyone::Yes, MOST)),
    }
}

/// One of the lists.
#[derive(Clone, Copy, Debug)]
pub struct List {
    /// Which one.
    pub role: Role,
    /// The permission of its command. Behind it stand the length of the list and `everyone`.
    pub node: &'static str,
    /// The permission for the plots of others.
    pub admin: &'static str,
    /// Says who was put into it.
    pub done: &'static str,
    /// Says who was in it before.
    pub already: &'static str,
}

/// What came of the names of a line.
#[derive(Debug, Default)]
struct Sorted {
    new: Vec<Message>,
    known: Vec<Message>,
    owners: Vec<Message>,
}

/// Runs one of the commands.
pub fn put(
    list: List,
    given: &mut Reader<'_, SoulPlots>,
    call: &Call<'_, SoulPlots>,
) -> Answer<SoulPlots> {
    let input = Input::read(given)?;
    let spot = access::spot(call.caller(), input.plot)?;
    let right = access::manage(call.caller(), spot, list.admin)?;
    input
        .players
        .look_up(call.caller(), move |players, caller| {
            change(list, spot, right, &players, caller)
        })
}

fn change(
    list: List,
    spot: Spot,
    right: Right,
    players: &Players,
    caller: Asker<'_>,
) -> Answer<SoulPlots> {
    if players.everyone {
        access::needs(caller, &format!("{}.everyone", list.node))?;
    }
    let most = access::limit(caller, list.node);
    let seen = caller.own();
    let (sorted, plot) = seen.change_plot(spot, right, |plot| {
        let sorted = sort(list, players, plot)?;
        let entries = plot.members.list(list.role).len()
            + usize::from(plot.members.everybody() == Some(list.role));
        if !sorted.new.is_empty() && most.is_some_and(|most| entries > most) {
            return Err(too_long(list, most.unwrap_or_default(), entries));
        }
        Ok((sorted, plot.clone()))
    })?;

    let id = look::value(look::typed(&seen.view, spot));
    let mut lines = Vec::new();
    if !sorted.new.is_empty() {
        let line = Message::new(list.done).arg(look::list(sorted.new)).arg(id);
        lines.push(look::done(line));
    }
    if !sorted.known.is_empty() {
        let line = Message::new(list.already).arg(look::list(sorted.known));
        lines.push(look::error(line));
    }
    if !sorted.owners.is_empty() {
        let line = Message::new("member.is-owner").arg(look::list(sorted.owners));
        lines.push(look::error(line));
    }
    if list.role != Role::Denied {
        return Ok(lines.into());
    }
    let (stay, trips) = out::denied(caller, spot, &plot, players)?;
    if !stay.is_empty() {
        let line = Message::new("member.deny.stays").arg(look::list(stay));
        lines.push(look::error(line));
    }
    if trips.is_empty() {
        return Ok(lines.into());
    }
    Ok(Outcome::Own(Effect::Travel { lines, trips }))
}

/// Puts everybody into the list who can be.
fn sort(list: List, players: &Players, plot: &mut Plot) -> Result<Sorted, Message> {
    let mut sorted = Sorted::default();
    if players.everyone {
        let everybody = Message::text("*");
        if plot.members.everybody() == Some(list.role) {
            sorted.known.push(everybody);
        } else {
            plot.members.set_everybody(Some(list.role));
            sorted.new.push(everybody);
        }
    }
    for player in &players.known {
        let name = player.shown();
        if plot.is_owner(player.id) {
            sorted.owners.push(name);
            continue;
        }
        let put = plot.members.put(player.id, list.role);
        let is_new = put.map_err(|TooManyMembers| Message::new("access.too-many-members"))?;
        let names = if is_new {
            &mut sorted.new
        } else {
            &mut sorted.known
        };
        names.push(name);
    }
    Ok(sorted)
}

fn too_long(list: List, most: usize, entries: usize) -> Message {
    let why = if most == 0 {
        Message::new("member.no-number")
    } else {
        Message::new("member.too-long").arg(look::value(most))
    };
    let needed = access::missing(&format!("{}.{entries}", list.node));
    Message::join([why, Message::text(" "), needed])
}
