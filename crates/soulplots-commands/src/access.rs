//! Which plot a command is about, who may use it there, and how much somebody may have.
//!
//! A command first finds its [`spot`] and asks [`manage`] for the right to change it. The [`Right`]
//! is checked again when the change is made, because names may have to be looked up in between.

use soulkit::command::{Failure, Sender};
use soulkit::message::{Message, Tone};
use soulplots_core::grid::PlotId;
use soulplots_core::plot::{Lot, Plot};
use soulplots_core::set::{ChangeError, Place, PlotNo};
use soulplots_core::view::{Area, AreaNo, View, WorkNo};
use soulplots_core::work::{Order, Stage};

use crate::{Asker, packs};

/// Contains all permissions that begin like it.
const ADMIN: &str = "soulplots.admin";

/// A plot, whether anybody owns it or not. Of a merged one it is the lowest id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// In which area.
    pub area: AreaNo,
    /// Which one.
    pub id: PlotId,
}

/// Why somebody may change a plot.
#[derive(Clone, Copy, Debug)]
pub struct Right {
    /// Who, if they have to own it.
    owner: Option<u128>,
    /// The permission that would do otherwise.
    node: &'static str,
    /// A work that may run there, as it belongs to the same command.
    pub before: Option<WorkNo>,
}

impl Right {
    /// The right to a plot that a player has got just now, by a command that has begun this work there.
    pub const fn of_new_owner(player: u128, node: &'static str, before: Option<WorkNo>) -> Self {
        Self {
            owner: Some(player),
            node,
            before,
        }
    }

    /// The right to any plot, for other plugins.
    pub const fn of_plugin() -> Self {
        Self {
            owner: None,
            node: "",
            before: None,
        }
    }

    /// The plot with this id, if the right holds there and nothing keeps it from being changed.
    pub fn check(self, area: &Area, id: PlotId) -> Result<(PlotNo, &Plot), Message> {
        let (number, plot) = at_rest_but(area, id, self.before)?;
        if self.owner.is_some_and(|player| !plot.is_owner(player)) {
            let not_yours = Message::new("access.not-yours").arg(id.to_string());
            return Err(Message::join([
                not_yours,
                Message::text(" "),
                missing(self.node),
            ]));
        }
        Ok((number, plot))
    }
}

/// The plot with this id if it has an owner, its area is open, and no work runs there.
pub fn at_rest(area: &Area, id: PlotId) -> Result<(PlotNo, &Plot), Message> {
    at_rest_but(area, id, None)
}

/// The same if one work does not count.
fn at_rest_but(area: &Area, id: PlotId, but: Option<WorkNo>) -> Result<(PlotNo, &Plot), Message> {
    is_open(area)?;
    let (number, plot) = owned(area, id)?;
    let is_locked = |lot: &Lot| {
        area.locks
            .by(lot.id())
            .is_some_and(|work| Some(work) != but)
    };
    if plot.lots().iter().any(is_locked) {
        return Err(working(id));
    }
    Ok((number, plot))
}

/// Whether the sender has a permission, alone or with all others for admins.
pub fn may(caller: Asker<'_>, node: &str) -> bool {
    let has = |node| {
        caller.own().server.know(node);
        caller.may(node)
    };
    has(node) || (is_admin(node) && has(ADMIN))
}

/// The same for another player in the game.
pub fn may_other(caller: Asker<'_>, player: u128, node: &str) -> bool {
    let server = &caller.own().server;
    let has = |node| {
        server.know(node);
        server.may(player, node)
    };
    has(node) || (is_admin(node) && has(ADMIN))
}

fn is_admin(node: &str) -> bool {
    let rest = node.strip_prefix(ADMIN);
    rest.is_some_and(|rest| rest.starts_with('.'))
}

/// An error that names the permission if the sender does not have it.
pub fn needs(caller: Asker<'_>, node: &str) -> Result<(), Message> {
    if may(caller, node) {
        Ok(())
    } else {
        Err(Message::join([
            Message::new("access.no-permission"),
            Message::text(" "),
            missing(node),
        ]))
    }
}

/// Names a permission somebody lacks.
pub fn missing(node: &str) -> Message {
    Message::new("access.missing").arg(node).tone(Tone::Quiet)
}

/// The highest number behind a permission that the sender has, such as 5 of `soulplots.plot.5`;
/// `None` without a limit.
pub fn limit(caller: Asker<'_>, node: &str) -> Option<usize> {
    let is_player = matches!(caller.sender(), Sender::Player(_));
    if !is_player || may(caller, &format!("{node}.*")) || may(caller, ADMIN) {
        return None;
    }
    let most = caller.own().settings.limit.max_plots;
    let has = |number: &u32| may(caller, &format!("{node}.{number}"));
    let highest = (1..=most).rev().find(has);
    let highest = highest.or_else(|| packs::number(caller, node)).unwrap_or(0);
    Some(usize::try_from(highest).unwrap_or(usize::MAX))
}

/// The plot a command is about: the one named in front of it, or else the one the sender is in.
/// Never one of a closed area.
pub fn spot(caller: Asker<'_>, named: Option<Spot>) -> Result<Spot, Message> {
    let spot = named.map_or_else(|| here(caller), Ok)?;
    let area = area(&caller.own().view, spot)?;
    let id = area.plots.at(spot.id).and_then(|plot| area.plots.get(plot));
    let id = id.map_or(spot.id, Plot::id);
    Ok(Spot { id, ..spot })
}

/// The plot the sender is in.
fn here(caller: Asker<'_>) -> Result<Spot, Message> {
    let view = &caller.own().view;
    let (Some(world), Some(at)) = (caller.world(), caller.position()) else {
        return Err(Message::new("access.name-plot"));
    };
    let world = caller.own().server.world(&world);
    let here = world.and_then(|world| view.here(world, at));
    let here = here.ok_or_else(|| Message::new("access.no-area-here"))?;
    let id = match here.place {
        Place::Unowned(id) => id,
        Place::Plot(plot) => view
            .area(here.area)
            .and_then(|area| area.plots.get(plot))
            .map(Plot::id)
            .ok_or_else(no_area)?,
        Place::Road | Place::Outside => return Err(Message::new("access.on-road")),
    };
    let area = here.area;
    Ok(Spot { area, id })
}

/// The area a command is about if nobody names one: the one the sender is in, the only one of their
/// world, or the only one there is.
pub fn area_here(caller: Asker<'_>) -> Option<AreaNo> {
    let seen = caller.own();
    let view = &seen.view;
    let world = caller.world().and_then(|world| seen.server.world(&world));
    if let Some(world) = world {
        let here = caller.position().and_then(|at| view.here(world, at));
        if let Some(here) = here {
            return Some(here.area);
        }
        if let Some([only]) = view.world(world) {
            return Some(*only);
        }
    }
    let mut areas = view.areas();
    let (first, _) = areas.next()?;
    areas.next().is_none().then_some(first)
}

/// An area by its full name, or by that of its world if the world has no other.
pub fn find_area(view: &View, name: &str) -> Option<AreaNo> {
    if let Some((area, _)) = view.find(name) {
        return Some(area);
    }
    let mut areas = view
        .areas()
        .filter(|(_, area)| area.world.eq_ignore_ascii_case(name));
    let (first, _) = areas.next()?;
    areas.next().is_none().then_some(first)
}

/// The open area of a plot.
pub fn area(view: &View, spot: Spot) -> Result<&Area, Message> {
    let area = view.area(spot.area).ok_or_else(no_area)?;
    is_open(area)?;
    Ok(area)
}

/// An error if the plots of an area are not known, whoever asks.
pub fn is_open(area: &Area) -> Result<(), Message> {
    if area.is_open {
        Ok(())
    } else {
        Err(Message::new("access.closed"))
    }
}

/// The plot with this id, which has to have an owner.
pub fn owned(area: &Area, id: PlotId) -> Result<(PlotNo, &Plot), Message> {
    let number = area.plots.at(id);
    let plot = number.and_then(|number| Some((number, area.plots.get(number)?)));
    plot.ok_or_else(|| Message::new("access.unowned").arg(id.to_string()))
}

/// The right of the sender to change a plot: they own it, or have the permission for those of
/// others. The error says why not.
pub fn manage(caller: Asker<'_>, spot: Spot, node: &'static str) -> Result<Right, Failure> {
    let view = &caller.own().view;
    let area = area(view, spot)?;
    let (_, plot) = owned(area, spot.id)?;
    let mut lots = plot.lots().iter();
    if let Some(work) = lots.find_map(|lot| area.locks.by(lot.id())) {
        return Err(busy(view, work, spot.id).into());
    }
    let player = match caller.sender() {
        Sender::Player(player) => Some(player),
        _ => None,
    };
    let is_owner = player.is_some_and(|player| plot.is_owner(player));
    let is_free = !is_owner && may(caller, node);
    let right = Right {
        owner: player.filter(|_| !is_free),
        node,
        before: None,
    };
    right.check(area, spot.id)?;
    Ok(right)
}

/// Said of an area that was taken away meanwhile.
pub fn no_area() -> Message {
    Message::new("access.no-area")
}

/// Said while work runs on a plot.
pub fn working(id: PlotId) -> Message {
    Message::new("access.working").arg(id.to_string())
}

/// The same with what is being done.
pub fn busy(view: &View, work: WorkNo, id: PlotId) -> Message {
    let Some(work) = view.works().get(work) else {
        return working(id);
    };
    let what = match work.order {
        _ if work.stage == Stage::Landed => "access.work.landing",
        Order::Clear | Order::Delete => "access.work.clear",
        Order::Merge => "access.work.merge",
        Order::Unlink | Order::Release => "access.work.unlink",
        Order::Biome(_) => "access.work.biome",
        Order::Ground => "access.work.ground",
        Order::Set { .. } | Order::Frame | Order::Signs => "access.work.set",
        Order::Copy { .. } => "access.work.copy",
        Order::Move { .. } | Order::Condense { .. } => "access.work.move",
        Order::Swap { .. } => "access.work.swap",
        Order::Save => "access.work.save",
        Order::Note => "access.work.note",
        Order::Load { .. } => "access.work.load",
        Order::Paste { .. } => "access.work.paste",
        Order::Roads { .. } => "access.work.roads",
        Order::Unowned { .. } => "access.work.unowned",
    };
    let line = Message::new("access.busy").arg(id.to_string());
    line.arg(Message::new(what))
}

/// Why plots could not be changed, for the player.
pub fn refused(why: &ChangeError, area: &Area) -> Message {
    let named = |key: &'static str, id: PlotId| Message::new(key).arg(id.to_string());
    match why {
        ChangeError::Gone | ChangeError::Shape => Message::new("access.changed"),
        ChangeError::Outside(id) => named("access.no-such-plot", *id),
        ChangeError::Taken(id) => named("access.taken", *id),
        ChangeError::Unowned(id) => named("access.unowned", *id),
        ChangeError::NameTaken(plot) => match area.plots.get(*plot) {
            Some(plot) => named("access.name-taken", plot.id()),
            None => Message::new("access.changed"),
        },
        ChangeError::Joined => Message::new("access.joined"),
        ChangeError::TooManyMembers => Message::new("access.too-many-members"),
        ChangeError::Full => Message::new("access.full"),
    }
}
