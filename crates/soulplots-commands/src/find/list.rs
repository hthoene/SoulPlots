//! `/plot list`: plots by whose they are, where they lie, or what is said of them.

use std::collections::{BTreeMap, HashSet};

use soulkit::arguments;
use soulkit::command::caller::Sender;
use soulkit::command::kind::{Kind, PAGE};
use soulkit::command::page::page_turned;
use soulkit::command::run::Answer;
use soulkit::command::{Caller, Fault, Offers, Optional, Outcome};
use soulkit::message::Message;
use soulplots_core::expiry;
use soulplots_core::flag;
use soulplots_core::plot::{Plot, Role};
use soulplots_core::view::{Area, AreaNo, View};

use super::{info, own};
use crate::access::{self, Spot};
use crate::social::score;
use crate::{Asker, Command, PLOT, SoulPlots, look};

const NODE: &str = "soulplots.list";
/// How many unowned plots are listed. There are as many as the world has room for.
const UNOWNED: usize = 1000;

/// What can be asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    Mine,
    Shared,
    World,
    Area,
    All,
    Top,
    ForSale,
    Unowned,
    Unknown,
    Done,
    Expired,
    Fuzzy,
}

/// With the text that explains each one.
const FILTERS: [(&str, Filter, &str); 12] = [
    ("mine", Filter::Mine, "find.list.mine"),
    ("shared", Filter::Shared, "find.list.shared"),
    ("world", Filter::World, "find.list.world"),
    ("area", Filter::Area, "find.list.area"),
    ("all", Filter::All, "find.list.all"),
    ("top", Filter::Top, "find.list.top"),
    ("forsale", Filter::ForSale, "find.list.forsale"),
    ("unowned", Filter::Unowned, "find.list.unowned"),
    ("unknown", Filter::Unknown, "find.list.unknown"),
    ("done", Filter::Done, "find.list.done"),
    ("expired", Filter::Expired, "find.list.expired"),
    ("fuzzy", Filter::Fuzzy, "find.list.fuzzy"),
];

/// A filter, the name of a world, or that of a player.
#[derive(Debug)]
struct OneFilter;

impl Kind<SoulPlots> for OneFilter {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        for (name, ..) in FILTERS {
            if access::may(caller, &format!("{NODE}.{name}")) {
                offers.add(name);
            }
        }
        for (_, area) in caller.own().view.areas() {
            offers.add(&area.world);
        }
        for player in caller.players() {
            offers.add(&player.name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("find.kind.filter")
    }
}

/// What is looked for in names. A number alone is the page.
#[derive(Debug)]
struct Sought;

impl Kind<SoulPlots> for Sought {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, _: &dyn Caller<SoulPlots>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("find.kind.sought")
    }

    fn fits(&self, text: &str, _: &dyn Caller<SoulPlots>) -> bool {
        !text.bytes().all(|letter| letter.is_ascii_digit())
    }
}

arguments! {
    struct Input for SoulPlots {
        filter: Option<String> = Optional(OneFilter),
        text: Option<String> = Optional(Sought),
        page: Option<usize> = Optional(PAGE),
    }
}

pub const COMMAND: Command =
    Command::new(&["list", "l", "find", "search"], NODE, |given, call| {
        let input = Input::read(given)?;
        let caller = call.caller();
        let Some(name) = input.filter else {
            return Ok(filters(caller).into());
        };
        let filter = FILTERS.iter().find(|(own, ..)| own.eq_ignore_ascii_case(&name));
        let filter = filter.map(|(_, filter, _)| *filter);
        match (filter, &input.text) {
            (Some(Filter::Fuzzy), None) => return Err(Message::new("find.list.no-text").into()),
            (Some(Filter::Fuzzy), Some(_)) | (_, None) => {}
            (_, Some(text)) => {
                let what = Message::new("find.list.surplus").arg(look::value(&**text));
                return Err(what.into());
            }
        }
        let asked = Asked {
            name,
            text: input.text.unwrap_or_default(),
            page: input.page,
            here: access::area_here(caller),
        };
        // Everything below may look at each plot there is.
        Ok(Outcome::later(move |caller| match filter {
            Some(filter) => by_filter(&asked, filter, caller),
            None => by_name(&asked, caller),
        }))
    })
    .within(&PLOT)
    .takes(Input::PARAMS)
    .text("find.list");

/// What was typed, and where.
struct Asked {
    name: String,
    text: String,
    page: Option<usize>,
    here: Option<AreaNo>,
}

/// What can be asked for by the sender, to click on.
fn filters(caller: Asker<'_>) -> Vec<Message> {
    let is_player = matches!(caller.sender(), Sender::Player(_));
    let shown = FILTERS.iter().filter(|(name, filter, _)| {
        (is_player || !matches!(filter, Filter::Mine | Filter::Shared))
            && access::may(caller, &format!("{NODE}.{name}"))
    });
    let names = shown.map(|(name, filter, about)| {
        let (name, about) = (Message::text(*name), Message::new(*about));
        if *filter == Filter::Fuzzy {
            look::writes(name, "/plot list fuzzy ", about)
        } else {
            let command = format!("/plot list {}", name.render(&|_| None));
            look::runs(name, command, about)
        }
    });
    vec![
        Message::new("find.list.filters").arg(look::list(names)),
        Message::new("find.list.others"),
    ]
}

/// The names of players, each looked for once.
struct Names<'a> {
    caller: Asker<'a>,
    known: BTreeMap<u128, Option<String>>,
}

impl Names<'_> {
    fn of(&mut self, player: u128) -> Option<&str> {
        let caller = self.caller;
        let name = self.known.entry(player);
        let name = name.or_insert_with(|| caller.player_name(player));
        name.as_deref()
    }
}

/// Plots of the open areas that fulfil something, the oldest first.
fn plots(
    view: &View,
    is_meant: impl Fn(AreaNo, &Area) -> bool,
    mut has: impl FnMut(&Area, &Plot) -> bool,
) -> Vec<(Spot, Option<&Plot>)> {
    let mut found = Vec::new();
    for (number, area) in view.areas() {
        if !area.is_open || !is_meant(number, area) {
            continue;
        }
        for (_, plot) in area.plots.iter() {
            if has(area, plot) {
                let id = plot.id();
                found.push((Spot { area: number, id }, Some(plot)));
            }
        }
    }
    found.sort_by_key(|(spot, plot)| (plot.map(|plot| plot.claimed_ms), spot.area, spot.id));
    found
}

fn by_filter(asked: &Asked, filter: Filter, caller: Asker<'_>) -> Answer<SoulPlots> {
    let name = asked.name.to_ascii_lowercase();
    access::needs(caller, &format!("{NODE}.{name}"))?;
    let seen = caller.own();
    let view = &*seen.view;
    let me = match (filter, caller.sender()) {
        (_, Sender::Player(player)) => player,
        (Filter::Mine | Filter::Shared, _) => {
            return Err(Message::new("common.players-only").into());
        }
        _ => 0,
    };
    let here = || {
        let which = || Message::new("find.list.which-area");
        asked.here.and_then(|area| view.area(area)).ok_or_else(which)
    };
    let everywhere = |_: AreaNo, _: &Area| true;
    let mut names = Names {
        caller,
        known: BTreeMap::new(),
    };
    let found = match filter {
        Filter::Mine => {
            let own = own::plots_of(seen, me, None).into_iter();
            own.map(|(spot, plot)| (spot, Some(plot))).collect()
        }
        Filter::Shared => plots(view, everywhere, |_, plot| {
            matches!(
                plot.members.named(me),
                Some(Role::Added | Role::Trusted)
            )
        }),
        Filter::World => {
            let world = &here()?.world;
            plots(view, |_, area| area.world == *world, |_, _| true)
        }
        Filter::Area => {
            here()?;
            plots(view, |number, _| Some(number) == asked.here, |_, _| true)
        }
        Filter::All => plots(view, everywhere, |_, _| true),
        Filter::Top => {
            let mut rated = plots(view, everywhere, |_, plot| score::is_rated(plot));
            score::best_first(&mut rated);
            rated
        }
        Filter::ForSale => plots(view, everywhere, |_, plot| plot.flags.has(flag::PRICE)),
        Filter::Unowned => unowned(view, asked.here),
        Filter::Unknown => plots(view, everywhere, |_, plot| {
            plot.owners().any(|owner| names.of(owner).is_none())
        }),
        Filter::Done => plots(view, everywhere, |_, plot| plot.flags.has(flag::DONE)),
        Filter::Expired => {
            let found = seen.server.due();
            let found = found.ok_or_else(|| Message::new("find.list.no-expiry"))?;
            // Meanwhile some are gone, or somebody has decided to keep them.
            let now_ms = seen.server.now_ms();
            let due: HashSet<_> = found.due.iter().map(|due| (due.area, due.id)).collect();
            plots(view, everywhere, |area, plot| {
                let area_no = view.find(&area.name).map(|(number, _)| number);
                area_no.is_some_and(|area_no| due.contains(&(area_no, plot.id())))
                    && expiry::can_go(area, plot, now_ms)
            })
        }
        Filter::Fuzzy => {
            let text = asked.text.to_lowercase();
            plots(view, everywhere, |_, plot| {
                let has = |name: &str| name.to_lowercase().contains(&text);
                plot.alias().is_some_and(has)
                    || has(&plot.id().to_string())
                    || plot.owners().any(|owner| names.of(owner).is_some_and(has))
            })
        }
    };
    show(asked, &found, caller)
}

/// The next ones `/plot auto` would take.
fn unowned(view: &View, here: Option<AreaNo>) -> Vec<(Spot, Option<&Plot>)> {
    let areas = view.areas();
    let areas = areas.filter(|(number, area)| {
        area.is_open && here.is_none_or(|here| here == *number)
    });
    let free = areas.flat_map(|(area, found)| {
        let free = found.plots.free();
        free.map(move |id| (Spot { area, id }, None))
    });
    free.take(UNOWNED).collect()
}

/// The plots of a world or of a player.
fn by_name(asked: &Asked, caller: Asker<'_>) -> Answer<SoulPlots> {
    let seen = caller.own();
    let view = &*seen.view;
    let is_world = |area: &Area| area.world.eq_ignore_ascii_case(&asked.name);
    if view.areas().any(|(_, area)| is_world(area)) {
        access::needs(caller, &format!("{NODE}.world.{}", asked.name.to_lowercase()))?;
        let found = plots(view, |_, area| is_world(area), |_, _| true);
        return show(asked, &found, caller);
    }
    access::needs(caller, "soulplots.list.player")?;
    let player = caller.find_player(&asked.name);
    let player = player.map_err(|_| {
        let name = look::value(&*asked.name);
        Message::new("find.list.unknown-name").arg(name)
    })?;
    let own = own::plots_of(seen, player.id, None).into_iter();
    let found: Vec<_> = own.map(|(spot, plot)| (spot, Some(plot))).collect();
    show(asked, &found, caller)
}

fn show(
    asked: &Asked,
    found: &[(Spot, Option<&Plot>)],
    caller: Asker<'_>,
) -> Answer<SoulPlots> {
    if found.is_empty() {
        return Err(Message::new("find.list.nothing").into());
    }
    let view = &caller.own().view;
    let mut typed = asked.name.clone();
    if !asked.text.is_empty() {
        typed = format!("{typed} \"{}\"", asked.text.replace('"', ""));
    }
    let title = Message::new("find.list.title")
        .arg(look::value(&*asked.name))
        .arg(look::value(found.len()));
    let turn = |page| format!("/plot list {typed} {page}");
    let lines = page_turned(title, found, asked.page, turn, |(spot, plot)| {
        let id = look::typed(view, *spot);
        let shown = look::runs(
            look::value(&*id),
            format!("/plot visit {id}"),
            Message::new("find.list.visit"),
        );
        let Some(plot) = plot else {
            return Message::new("find.list.free").arg(shown);
        };
        let owners = look::value(info::owners(caller, plot));
        match plot.alias() {
            Some(name) => Message::new("find.list.named")
                .arg(shown)
                .arg(look::value(Message::colored(name)))
                .arg(owners),
            None => Message::new("find.list.plot").arg(shown).arg(owners),
        }
    })?;
    Ok(lines.into())
}
