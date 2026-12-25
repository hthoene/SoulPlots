//! Changing what a plot has besides its ground.

use soulkit::command::players::Players;
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulplots_core::flag::Value;
use soulplots_core::outside;
use soulplots_core::plot::{AnyFlag, Home, Plot, Role};
use soulplots_core::set::{ChangeError, Place};
use soulplots_core::view::{Area, View};

use super::by::{By, Rights, Sent};
use super::reply::Refusal;
use crate::access::{self, Right, Spot};
use crate::arrive::Trip;
use crate::flag::{self, Values};
use crate::member::{listing, out};
use crate::{Asker, ask, begin, setting};

/// What shall be different at a plot. All of it is one change: if a part is not possible, nothing
/// changes.
#[derive(Clone, Debug, Default)]
pub struct Changes {
    /// Flags with their values as text; `None` takes one away.
    pub flags: Vec<(String, Option<String>)>,
    /// Who leaves all three lists, before anybody comes into one.
    pub remove: Players,
    /// Who can always build.
    pub trust: Players,
    /// Who can build while an owner is in the game.
    pub add: Players,
    /// Who has to stay outside.
    pub deny: Players,
    /// Another name; `Some(None)` takes it away.
    pub alias: Option<Option<String>>,
    /// Another place to arrive; `Some(None)` takes it away.
    pub home: Option<Option<Home>>,
    /// Another owner for all parts of it.
    pub owner: Option<u128>,
}

/// What has changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed {
    /// The keys of the event `soulplots:plot` that are different, in their order; none if all was so
    /// before.
    pub differs: Vec<String>,
    /// Who is denied now and has to be brought out.
    pub trips: Vec<Trip>,
    /// The plot as it was right after the change.
    pub plot: Plot,
}

/// Changes a plot with an owner. Other plugins are asked first about each thing that would be
/// different, as they are for the commands.
///
/// `is_seen` says whether everything is as the plugin has seen it. It is asked before anything else,
/// and once more in the state that is changed. If it says no, nothing changes.
pub fn change(
    caller: Asker<'_>,
    by: &By,
    spot: Spot,
    changes: &Changes,
    is_seen: &dyn Fn(&View) -> bool,
) -> Result<Changed, Refusal> {
    let rights = Rights::All;
    let sent = &Sent { caller, by, rights };
    let seen = caller.own();
    let look = |view: &View| {
        let has_changed = || Message::new("access.changed");
        is_seen(view).then_some(()).ok_or_else(has_changed)
    };
    look(&seen.view)?;
    let of_plot = |text| Refusal::of("plot", text);
    let spot = access::spot(sent, Some(spot))?;
    let area = access::area(&seen.view, spot)?;
    let right = Right::of_plugin();
    let (_, plot) = right.check(area, spot.id).map_err(of_plot)?;
    let flags = flags(sent, changes)?;
    if let Some(Some(name)) = &changes.alias
        && plot.alias() != Some(name)
    {
        setting::check_name(sent, name).map_err(|text| Refusal::of("alias", text))?;
    }
    if let Some(Some(home)) = &changes.home {
        is_inside(area, spot, home).map_err(|text| Refusal::of("home", text))?;
    }
    let values = Values::of(sent);
    // What of it is asked about, tried out on a copy.
    let mut tried = plot.clone();
    for (flag, value) in &flags {
        let is_new = flag.of_plot(&tried, &values.reading()) != *value;
        // Nobody knows of those a plugin only keeps for itself.
        if is_new && !flag.is_internal() {
            let told = flag::tell(sent, spot, flag, value.as_ref());
            told.map_err(|text| of_flag(flag.name(), text))?;
        }
    }
    let new_owner = changes.owner.filter(|owner| !is_all_of(plot, *owner));
    if let Some(owner) = new_owner {
        let owner = ("owner", outside::player(Some(owner)));
        let asked = ask::others(sent, "owner", spot, &[owner]);
        asked.map_err(|text| Refusal::of("owner", text))?;
    }
    apply(&mut tried, &flags, changes, |what, everybody, players| {
        listing::tell(sent, what, spot, everybody, players)
    })?;

    let mut to_blame = None;
    let done = seen.change(|view| {
        look(view)?;
        let place = view.area_mut(spot.area).ok_or_else(access::no_area)?;
        let (number, plot) = right.check(place, spot.id)?;
        let was = plot.clone();
        let edit = |plot: &mut Plot| apply(plot, &flags, changes, |_, _, _| Ok(()));
        let changed = place.plots.change(number, edit).map_err(|why| {
            if let ChangeError::NameTaken(_) = why {
                to_blame = Some("alias".to_owned());
            }
            access::refused(&why, place)
        });
        changed?.map_err(|refusal| {
            to_blame = refusal.field;
            refusal.text
        })?;
        if let Some(owner) = changes.owner.filter(|owner| !is_all_of(&was, *owner)) {
            // The sign on the ground follows.
            let given = view.give(spot.area, number, owner, by.player);
            given.map_err(|why| begin::refused(&why, view, spot))?;
        }
        let (_, is) = access::owned(access::area(view, spot)?, spot.id)?;
        Ok((was, is.clone()))
    });
    let (was, is) = done.map_err(|text| Refusal {
        field: to_blame,
        ..text.into()
    })?;
    let differs = outside::differences(&was, &is, seen.view.foreign());
    let trips = if differs.iter().any(|key| key == "denied") {
        out::denied(sent, spot, &is, &changes.deny)?.1
    } else {
        Vec::new()
    };
    Ok(Changed {
        differs,
        trips,
        plot: is,
    })
}

/// The flags with their values, read. Those only SoulPlots itself sets are not there for others.
fn flags(sent: &Sent<'_>, changes: &Changes) -> Result<Vec<(AnyFlag, Option<Value>)>, Refusal> {
    let view: &View = &sent.caller.own().view;
    let read = |(name, text): &(String, Option<String>)| {
        let flag = AnyFlag::find(name, view.foreign());
        let flag = flag.filter(|flag| match flag {
            AnyFlag::Own(flag) => !flag.is_internal(),
            AnyFlag::Foreign(_) => true,
        });
        let unknown = || Message::new("flag.unknown").arg(name.clone());
        let flag = flag.ok_or_else(unknown)?;
        let value = text.as_deref().map(|text| flag::read(sent, &flag, text));
        Ok((flag, value.transpose()?))
    };
    let read = |one| read(one).map_err(|text| of_flag(&one.0, text));
    changes.flags.iter().map(read).collect()
}

fn of_flag(name: &str, text: Message) -> Refusal {
    Refusal::of(format!("flags.{name}"), text)
}

/// Changes the plot. The new owner comes first, so that the old one can be in a list. `tell` hears what happens in the lists: what it is, whether `*`
/// is among them, and who.
fn apply(
    plot: &mut Plot,
    flags: &[(AnyFlag, Option<Value>)],
    changes: &Changes,
    mut tell: impl FnMut(&str, bool, Vec<u128>) -> Result<(), Message>,
) -> Result<(), Refusal> {
    if let Some(owner) = changes.owner.filter(|owner| !is_all_of(plot, *owner)) {
        plot.set_owner(owner);
    }
    for (flag, value) in flags {
        flag::put(plot, flag, value.clone()).map_err(|text| of_flag(flag.name(), text))?;
    }
    let everybody = changes.remove.everyone && plot.members.everybody().is_some();
    if everybody {
        plot.members.set_everybody(None);
    }
    let gone = changes.remove.known.iter().map(|player| player.id);
    let gone = gone.filter(|player| plot.members.remove(*player)).collect();
    let mut tell = |what: &str, everybody, players| {
        tell(what, everybody, players).map_err(|text| Refusal::of(what, text))
    };
    tell("remove", everybody, gone)?;
    for (role, players) in [
        (Role::Trusted, &changes.trust),
        (Role::Added, &changes.add),
        (Role::Denied, &changes.deny),
    ] {
        let what = listing::what(role);
        let sorted = listing::sort(role, players, plot).map_err(|text| Refusal::of(what, text))?;
        tell(what, sorted.everybody, sorted.ids)?;
    }
    match &changes.alias {
        Some(Some(name)) => {
            let named = setting::name_plot(plot, name);
            named.map_err(|text| Refusal::of("alias", text))?;
        }
        // Taking a name away does not fail.
        Some(None) => _ = plot.set_alias(None),
        None => {}
    }
    if let Some(home) = changes.home {
        plot.edit_more(|more| more.home = home);
    }
    Ok(())
}

fn is_all_of(plot: &Plot, owner: u128) -> bool {
    plot.lots().iter().all(|lot| lot.owner() == owner)
}

/// Whether one would arrive inside of the plot.
fn is_inside(area: &Area, spot: Spot, home: &Home) -> Result<(), Message> {
    let [x, y, z] = home.at;
    let [first_x, first_z] = area.plots.grid().plot(spot.id).min;
    let is_number = [x, y, z].iter().all(|at| at.is_finite());
    let is_number = is_number && home.yaw.is_finite() && home.pitch.is_finite();
    #[allow(
        clippy::cast_possible_truncation,
        reason = "what is too far away lies in no plot"
    )]
    let block = |first: i32, at: f64| (f64::from(first) + at).floor() as i32;
    let at = BlockPos::new(block(first_x, x), 0, block(first_z, z));
    let place = area.plots.find(at.x, at.z).map(|(_, place)| place);
    let plot = area.plots.at(spot.id);
    if is_number && plot.is_some() && place == plot.map(Place::Plot) {
        return Ok(());
    }
    Err(Message::new("setting.sethome.outside"))
}
