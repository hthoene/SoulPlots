//! `/plot auto`: takes the next plot nobody owns, or a square of them.

use soulkit::arguments;
use soulkit::command::kind::Kind;
use soulkit::command::{Caller, Fault, Offers, Optional};
use soulkit::message::Message;
use soulplots_core::grid::{Limits, PlotId, Side};
use soulplots_core::plot::Plot;
use soulplots_core::view::{Area, AreaNo, View, WorkNo};

use super::allowed::{self, Getting, Wish};
use super::done;
use super::schematic::{self, OneOfArea};
use crate::access::{self, Spot};
use crate::{Asker, Command, PLOT, SoulPlots, begin, kind, look};

/// Claims several at once.
const MEGA: &str = "soulplots.auto.mega";
/// Behind it stands how many plots a merged one can have.
const MERGE: &str = "soulplots.merge";
/// How many free places are tried for a square before the answer is that there is none.
const TRIED: usize = 100_000;

/// How many plots in x and z.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size(pub [u32; 2]);

/// The type of a [`Size`]: `2,2`.
#[derive(Debug)]
struct OneSize;

impl Kind<SoulPlots> for OneSize {
    type Value = Size;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<Size, Fault> {
        let number = |text: &str| text.parse().ok().filter(|&number| number > 0);
        let sides = text.split_once(',');
        let sides = sides.and_then(|(x, z)| Some(Size([number(x)?, number(z)?])));
        sides.ok_or_else(|| Fault::all(text, Message::new("claim.not-size")))
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        if access::may(caller, MEGA) {
            offers.add("2,2");
        }
    }

    fn explain(&self) -> Message {
        Message::new("claim.kind.size")
    }

    fn fits(&self, text: &str, _: &dyn Caller<SoulPlots>) -> bool {
        text.contains(',')
    }
}

arguments! {
    struct Input for SoulPlots {
        size: Option<Size> = Optional(OneSize),
        schematic: Option<String> = Optional(OneOfArea),
    }
}

pub const COMMAND: Command = Command::new(&["auto", "a"], "soulplots.auto", |given, call| {
    let input = Input::read(given)?;
    let size = input.size.unwrap_or(Size([1, 1]));
    let caller = call.caller();
    let player = call.player()?;
    let area = access::area_here(caller)
        .ok_or_else(|| Message::new("claim.which-area").arg(kind::area_names(caller)))?;
    if size != Size([1, 1]) {
        access::needs(caller, MEGA)?;
    }
    let (spot, wish, change) = next(caller, player, area, size, input.schematic.as_deref())?;
    let cause = call.own().settings.teleport.on_auto.then_some("auto");
    allowed::obtain(caller, &wish, change, move |caller, work, more| {
        done(caller, player, (spot, work), cause, more)
    })
})
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("claim.auto");

/// Which plots a player gets who claims the next free ones, what they wish then, and the change that
/// gives them these, if nothing but limit, money and other plugins can keep them from it.
pub fn next(
    caller: Asker<'_>,
    player: u128,
    area: AreaNo,
    size: Size,
    schematic: Option<&str>,
) -> Result<(Spot, Wish, impl Getting + use<>), Message> {
    if caller.own().view.area(area).is_some_and(Area::is_single) {
        return Err(Message::new("claim.single"));
    }
    let count = check(caller, size)?;
    let schematic = match (count, schematic) {
        (1, typed) => schematic::chosen(caller, area, typed)?,
        // It is made for one plot.
        (_, Some(_)) => return Err(Message::new("claim.schematic.one")),
        (_, None) => None,
    };
    let asked = begin::asked(caller);
    let limits = allowed::within_border(caller, area)?;
    let seen = caller.own();
    // Others may have claimed plots since this line was typed.
    let spot = choose(&seen.server.newest(), area, size, limits, player)?;
    let chosen: Vec<_> = ids(spot.id, size).map(|id| id.to_string()).collect();
    let mut more = vec![("plots", chosen.join(" "))];
    more.extend(schematic.clone().map(|name| ("schematic", name)));
    let now_ms = seen.server.now_ms();
    let wish = Wish {
        player,
        area,
        plot: spot.id,
        count,
        seller: None,
        command: "auto",
        more,
    };
    let change = move |view: &mut View| {
        let joined = claim(view, spot, size, (player, now_ms))?;
        let pasted = schematic::put(view, spot, schematic.as_deref(), asked)?;
        Ok(pasted.or(joined))
    };
    Ok((spot, wish, change))
}

/// How many plots a size has, if the sender may have as many at once.
fn check(caller: Asker<'_>, Size([x, z]): Size) -> Result<usize, Message> {
    let count = x.saturating_mul(z);
    if count == 1 {
        return Ok(1);
    }
    let most = caller.own().settings.claim.max_auto_area;
    if count > most {
        return Err(Message::new("claim.too-large").arg(look::value(most)));
    }
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    if access::limit(caller, MERGE).is_some_and(|most| count > most) {
        let needed = access::missing(&format!("{MERGE}.{count}"));
        let why = Message::new("access.no-permission");
        return Err(Message::join([why, Message::text(" "), needed]));
    }
    Ok(count)
}

/// The next free place that is large enough, by its lowest id.
fn choose(
    view: &View,
    area: AreaNo,
    size: Size,
    limits: Limits,
    player: u128,
) -> Result<Spot, Message> {
    let found = view.area(area).ok_or_else(access::no_area)?;
    access::is_open(found)?;
    // A plot in a cluster is as good as taken for everybody who is not invited.
    let is_free =
        |id: PlotId| limits.has(id) && is_free(found, id) && found.closed_to(id, player).is_none();
    let is_free = |id: &PlotId| ids(*id, size).all(is_free);
    let mut places = found.plots.free_within(limits).take(TRIED);
    let id = places.find(is_free);
    let id = id.ok_or_else(|| Message::new("claim.none-left"))?;
    Ok(Spot { area, id })
}

/// Claims a place and joins its plots, and answers which work that is. An error if somebody else was
/// faster.
fn claim(
    view: &mut View,
    spot: Spot,
    size: Size,
    (player, now_ms): (u128, i64),
) -> Result<Option<WorkNo>, Message> {
    let Spot { area, id } = spot;
    for id in ids(id, size) {
        let plot = Plot::new(id, player, now_ms);
        allowed::insert(view, Spot { area, id }, plot, Some(player))?;
    }
    let end = |id: PlotId, side: Side| {
        let Size([x, z]) = size;
        let next = id.next(side);
        next.x.abs_diff(spot.id.x) < x && next.z.abs_diff(spot.id.z) < z
    };
    let joins = ids(id, size).flat_map(|id| [(id, Side::East), (id, Side::South)]);
    let joins: Vec<_> = joins.filter(|(id, side)| end(*id, *side)).collect();
    if joins.is_empty() {
        return Ok(None);
    }
    let merged = view.merge(area, &joins, true, Some(player));
    merged
        .map(Some)
        .map_err(|why| begin::refused(&why, view, spot))
}

/// The plots of a square whose lowest id this is.
fn ids(first: PlotId, Size([x, z]): Size) -> impl Iterator<Item = PlotId> {
    let along = |from: i32, count: u32| (0..count).map(move |by| from.saturating_add_unsigned(by));
    along(first.x, x).flat_map(move |x| along(first.z, z).map(move |z| PlotId::new(x, z)))
}

fn is_free(area: &Area, id: PlotId) -> bool {
    area.plots.at(id).is_none() && area.locks.by(id).is_none()
}
