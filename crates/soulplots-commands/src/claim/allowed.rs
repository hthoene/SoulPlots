//! How many plots somebody can have, and the one way to get more: within the limit, for grants and
//! for money.

use soulkit::command::run::Answer;
use soulkit::message::Message;
use soulplots_core::flag;
use soulplots_core::grid::{Limits, PlotId};
use soulplots_core::plot::Plot;
use soulplots_core::view::{Area, AreaNo, View, WorkNo};

use crate::access::{self, Spot};
use crate::pay::{self, Deal};
use crate::{Asker, SoulPlots, ask, begin, look};

/// Says how many plots a player can have.
const NODE: &str = "soulplots.plot";

/// How many plots somebody can have.
#[derive(Clone, Copy, Debug)]
struct Allowed {
    player: u128,
    /// `None` without a limit.
    most: Option<usize>,
    /// Whether the plots of all areas count together.
    is_global: bool,
    /// Whether those that are done count as well.
    counts_done: bool,
    /// How many they may have beyond that.
    grants: u32,
}

/// Plots somebody wants.
#[derive(Clone, Debug)]
pub struct Wish {
    /// Who gets them.
    pub player: u128,
    /// In which area.
    pub area: AreaNo,
    /// Which one; of several the lowest one.
    pub plot: PlotId,
    /// How many.
    pub count: usize,
    /// Who sells them, and for how much; `None` if nobody owns them.
    pub seller: Option<(u128, f64)>,
    /// The command.
    pub command: &'static str,
    /// What other plugins are told besides, by key.
    pub more: Vec<(&'static str, String)>,
}

/// Gives somebody plots, and answers which work this has begun there.
pub trait Getting: FnOnce(&mut View) -> Result<Option<WorkNo>, Message> + Send + 'static {}
impl<F> Getting for F where F: FnOnce(&mut View) -> Result<Option<WorkNo>, Message> + Send + 'static {}

/// A wish that limit, grants, money and other plugins allow.
#[derive(Clone, Copy, Debug)]
pub struct Agreed {
    allowed: Allowed,
    /// How many plots counted for them then.
    has: usize,
    count: usize,
    /// What it costs.
    pub deal: Deal,
}

impl Allowed {
    fn new(caller: Asker<'_>, player: u128) -> Self {
        let settings = &caller.own().settings;
        Self {
            player,
            most: access::limit(caller, NODE),
            is_global: settings.limit.global,
            counts_done: settings.done.counts_towards_limit,
            grants: 0,
        }
    }

    /// How many plots count for them. Each id of a merged plot does.
    fn has(self, view: &View, area: AreaNo) -> usize {
        let plots = view.plots_of(self.player);
        let plots = plots.filter(|(number, plot)| {
            (self.is_global || *number == area) && (self.counts_done || !plot.flags.has(flag::DONE))
        });
        let own = |plot: &Plot| {
            let lots = plot.lots().iter();
            lots.filter(|lot| lot.owner() == self.player).count()
        };
        plots.map(|(_, plot)| own(plot)).sum()
    }

    /// How many grants it takes to get so many more, or why not even those help.
    fn check(self, view: &View, area: AreaNo, more: usize) -> Result<u32, Message> {
        let Some(most) = self.most else {
            return Ok(0);
        };
        let has = self.has(view, area);
        let beyond = (has + more).saturating_sub(most).min(more);
        let beyond = u32::try_from(beyond).unwrap_or(u32::MAX);
        if beyond <= self.grants {
            return Ok(beyond);
        }
        let needed = access::missing(&format!("{NODE}.{}", has + more));
        let why = if most == 0 {
            Message::new("claim.no-number")
        } else {
            Message::new("claim.too-many")
                .arg(look::value(has))
                .arg(look::value(most))
        };
        Err(Message::join([why, Message::text(" "), needed]))
    }
}

/// How many plots a player has and may have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    /// How many count for them.
    pub has: usize,
    /// How many they may have; `None` without a limit.
    pub most: Option<usize>,
    /// How many they can get beyond that.
    pub grants: u32,
}

impl Limit {
    /// Of a player in an area. The permissions are those of `caller`.
    pub fn of(caller: Asker<'_>, player: u128, area: AreaNo) -> Self {
        let seen = caller.own();
        let allowed = Allowed::new(caller, player);
        let profile = seen.server.profile(player);
        Self {
            has: allowed.has(&seen.view, area),
            most: allowed.most,
            grants: profile.map_or(0, |profile| profile.grants),
        }
    }
}

/// Whether a plot that did not count, because it is done, has room again.
pub fn has_room(caller: Asker<'_>, player: u128, area: AreaNo, lots: usize) -> Result<(), Message> {
    let allowed = Allowed::new(caller, player);
    allowed.check(&caller.own().view, area, lots).map(drop)
}

/// Changes the plots so that somebody gets what they wish, if their limit, grants and money
/// allow it. The grants are used up and the money is taken first, and both come back if the change
/// fails.
pub fn obtain<R: Send + 'static>(
    caller: Asker<'_>,
    wish: &Wish,
    change: impl FnOnce(&mut View) -> Result<R, Message> + Send + 'static,
    then: impl FnOnce(Asker<'_>, R, Vec<Message>) -> Answer<SoulPlots> + Send + 'static,
) -> Answer<SoulPlots> {
    let agreed = agree(caller, wish)?;
    pay::run(
        caller,
        agreed.deal,
        move |caller| agreed.make(caller, change),
        move |caller, (result, used), mut lines| {
            if used > 0 {
                lines.push(Message::new("claim.grants-used").arg(look::value(used)));
            }
            then(caller, result, lines)
        },
    )
}

/// Whether somebody can have what they wish. Nothing is paid or changed yet.
pub fn agree(caller: Asker<'_>, wish: &Wish) -> Result<Agreed, Message> {
    let Wish {
        player,
        area,
        count,
        ..
    } = *wish;
    let seen = caller.own();
    let mut allowed = Allowed::new(caller, player);
    let profile = seen.server.profile(player);
    allowed.grants = profile.map_or(0, |profile| profile.grants);
    allowed.grants = allowed.check(&seen.view, area, count)?;
    let has = allowed.has(&seen.view, area);
    let (to, amount) = if let Some((seller, amount)) = wish.seller {
        (Some(seller), amount)
    } else {
        let place = seen.view.area(area).ok_or_else(access::no_area)?;
        (
            None,
            pay::price(caller, place, |prices| &prices.claim, has, count)?,
        )
    };
    let deal = Deal {
        from: Some(player),
        to,
        amount,
        command: wish.command,
        area,
        plot: Some(wish.plot),
    };
    pay::check(caller, &deal)?;
    let spot = Spot {
        area,
        id: wish.plot,
    };
    ask::others(caller, wish.command, spot, &wish.more)?;
    Ok(Agreed {
        allowed,
        has,
        count,
        deal,
    })
}

impl Agreed {
    /// Changes the plots and answers how many grants that has used up. If it fails, the grants come
    /// back.
    pub fn make<R>(
        self,
        caller: Asker<'_>,
        change: impl FnOnce(&mut View) -> Result<R, Message>,
    ) -> Result<(R, u32), Message> {
        let Self {
            allowed,
            has,
            count,
            deal,
        } = self;
        let Allowed { player, .. } = allowed;
        let server = &caller.own().server;
        let taken = allowed.grants;
        let mut is_taken = taken == 0;
        if !is_taken {
            server.change_profile(player, &mut |profile| is_taken = profile.take(taken));
        }
        if !is_taken {
            return Err(Message::new("access.changed"));
        }
        let done = caller.own().change(|view| {
            // A price that grows with the plots is for the number they had.
            if deal.amount > 0.0 && allowed.has(view, deal.area) != has {
                return Err(Message::new("access.changed"));
            }
            let used = allowed.check(view, deal.area, count)?;
            Ok((change(view)?, used))
        });
        let back = done.as_ref().map_or(taken, |(_, used)| taken - used);
        if back > 0 {
            server.change_profile(player, &mut |profile| profile.grants += back);
        }
        done
    }
}

/// The ids of an area that lie inside the border of its world with the whole plot; an error if
/// there are none.
pub fn within_border(caller: Asker<'_>, area: AreaNo) -> Result<Limits, Message> {
    let seen = caller.own();
    let place = seen.view.area(area).ok_or_else(access::no_area)?;
    let grid = place.plots.grid();
    let border = seen.view.world_of(area);
    let border = border.and_then(|world| seen.server.border(world));
    border.map_or(Ok(*grid.limits()), |border| {
        let within = grid.within(&border);
        within.ok_or_else(|| Message::new("claim.none-within"))
    })
}

/// Whether a player may claim a plot, or the cluster around it is closed to them.
pub fn is_invited(view: &View, spot: Spot, player: u128) -> Result<(), Message> {
    let cluster = access::area(view, spot)?.closed_to(spot.id, player);
    cluster.map_or(Ok(()), |cluster| {
        let id = look::value(spot.id.to_string());
        let name = look::value(&*cluster.name);
        Err(Message::new("claim.cluster").arg(id).arg(name))
    })
}

/// Gives somebody a plot nobody has owned until now, and has its walls and sign follow.
pub fn insert(view: &mut View, spot: Spot, plot: Plot, by: Option<u128>) -> Result<(), Message> {
    access::area(view, spot)?;
    let area: &mut Area = view.area_mut(spot.area).ok_or_else(access::no_area)?;
    if let Some(work) = area.locks.by(spot.id) {
        return Err(access::busy(view, work, spot.id));
    }
    let inserted = area.plots.insert(plot);
    inserted.map_err(|why| access::refused(&why, area))?;
    let framed = view.frame(spot.area, &[spot.id], by);
    framed.map_err(|why| begin::refused(&why, view, spot))?;
    Ok(())
}
