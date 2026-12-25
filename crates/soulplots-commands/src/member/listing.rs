//! Putting players into one of the three lists, for the commands `trust`, `add` and `deny`.

use soulkit::arguments;
use soulkit::command::args::Reader;
use soulkit::command::players::{Everyone, PlayerNames, Players, SomePlayers};
use soulkit::command::run::{Answer, Call};
use soulkit::command::{Before, Outcome, Required};
use soulkit::message::Message;
use soulplots_core::outside;
use soulplots_core::plot::{Plot, Role, TooManyMembers};

use super::out;
use crate::access::{self, Right, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Effect, SoulPlots, ask, look};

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
pub struct Sorted {
    new: Vec<Message>,
    known: Vec<Message>,
    owners: Vec<Message>,
    /// The new ones for other plugins: whether `*` is among them, and who.
    pub everybody: bool,
    pub ids: Vec<u128>,
}

/// What other plugins are asked about somebody who comes into this list.
pub const fn what(role: Role) -> &'static str {
    match role {
        Role::Trusted => "trust",
        Role::Added => "add",
        Role::Denied => "deny",
    }
}

/// Asks other plugins about players who come into a list or out of one, `*` standing for everybody.
/// If there are none, nothing happens.
pub fn tell(
    caller: Asker<'_>,
    what: &str,
    spot: Spot,
    everybody: bool,
    ids: Vec<u128>,
) -> Result<(), Message> {
    if !everybody && ids.is_empty() {
        return Ok(());
    }
    let named = outside::players(ids);
    let all = match (everybody, named.is_empty()) {
        (false, _) => named,
        (true, true) => "*".to_owned(),
        (true, false) => format!("*,{named}"),
    };
    ask::others(caller, what, spot, &[("players", all)])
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
    let put = |plot: &mut Plot| {
        let sorted = sort(list.role, players, plot)?;
        let entries = plot.members.list(list.role).len()
            + usize::from(plot.members.everybody() == Some(list.role));
        if !sorted.new.is_empty() && most.is_some_and(|most| entries > most) {
            return Err(too_long(list, most.unwrap_or_default(), entries));
        }
        Ok((sorted, plot.clone()))
    };
    let (_, plot) = right.check(access::area(&seen.view, spot)?, spot.id)?;
    let (asked, _) = put(&mut plot.clone())?;
    tell(caller, what(list.role), spot, asked.everybody, asked.ids)?;
    let (sorted, plot) = seen.change_plot(spot, right, put)?;

    let id = Message::from(look::typed(&seen.view, spot));
    let mut lines = Vec::new();
    if !sorted.new.is_empty() {
        let line = Message::new(list.done)
            .arg(Message::listed(sorted.new))
            .arg(id);
        lines.push(line);
    }
    if !sorted.known.is_empty() {
        let line = Message::new(list.already).arg(Message::listed(sorted.known));
        lines.push(look::error(line));
    }
    if !sorted.owners.is_empty() {
        let line = Message::new("member.is-owner").arg(Message::listed(sorted.owners));
        lines.push(look::error(line));
    }
    if list.role != Role::Denied {
        return Ok(lines.into());
    }
    let (stay, trips) = out::denied(caller, spot, &plot, players)?;
    if !stay.is_empty() {
        let line = Message::new("member.deny.stays").arg(Message::listed(stay));
        lines.push(look::error(line));
    }
    if trips.is_empty() {
        return Ok(lines.into());
    }
    Ok(Outcome::Own(Effect::Travel { lines, trips }))
}

/// Puts everybody into the list who can be.
pub fn sort(role: Role, players: &Players, plot: &mut Plot) -> Result<Sorted, Message> {
    let mut sorted = Sorted::default();
    if players.everyone {
        let everybody = Message::text("*");
        if plot.members.everybody() == Some(role) {
            sorted.known.push(everybody);
        } else {
            plot.members.set_everybody(Some(role));
            sorted.new.push(everybody);
            sorted.everybody = true;
        }
    }
    for player in &players.known {
        let name = player.shown();
        if plot.is_owner(player.id) {
            sorted.owners.push(name);
            continue;
        }
        let put = plot.members.put(player.id, role);
        let is_new = put.map_err(|TooManyMembers| Message::new("access.too-many-members"))?;
        let names = if is_new {
            sorted.ids.push(player.id);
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
        Message::new("member.too-long").arg(most)
    };
    let needed = access::missing(&format!("{}.{entries}", list.node));
    Message::join([why, Message::text(" "), needed])
}
