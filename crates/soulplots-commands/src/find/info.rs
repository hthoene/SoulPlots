//! `/plot info`: whose a plot is and what holds there.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::caller::Sender;
use soulkit::command::kind::Choice;
use soulkit::command::{Before, Optional, Outcome, Switch};
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulplots_core::flag::{self, Value};
use soulplots_core::plot::{AnyFlag, Plot, Role, Standing, Whose};
use soulplots_core::view::Area;

use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::social::score;
use crate::{Asker, Command, Effect, PLOT, SoulPlots, look};

/// Reads what an owner hides.
const FORCE: &str = "soulplots.admin.info.force";
/// Builds on the plots of others.
const BUILD: &str = "soulplots.admin.build.other";
/// How many names a line has at most.
const NAMES: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Id,
    Alias,
    Owner,
    Biome,
    Size,
    Build,
    Seen,
    Flags,
    Trusted,
    Members,
    Denied,
    Rating,
    Description,
    Claimed,
}

/// In the order they are shown.
const PARTS: [Part; 14] = [
    Part::Id,
    Part::Alias,
    Part::Owner,
    Part::Biome,
    Part::Size,
    Part::Build,
    Part::Seen,
    Part::Flags,
    Part::Trusted,
    Part::Members,
    Part::Denied,
    Part::Rating,
    Part::Description,
    Part::Claimed,
];

const CATEGORY: Choice<Part> = Choice(&[
    (&["id"], Part::Id),
    (&["alias"], Part::Alias),
    (&["owner"], Part::Owner),
    (&["biome"], Part::Biome),
    (&["size"], Part::Size),
    (&["seen"], Part::Seen),
    (&["flags"], Part::Flags),
    (&["trusted"], Part::Trusted),
    (&["members"], Part::Members),
    (&["denied"], Part::Denied),
    (&["rating"], Part::Rating),
]);

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        category: Option<Part> = Optional(CATEGORY),
        id: Option<Spot> = Optional(OnePlot),
        force: bool = Switch('f'),
    }
}

pub const COMMAND: Command = Command::new(&["info", "i"], "soulplots.info", |given, call| {
    let input = Input::read(given)?;
    let caller = call.caller();
    if input.force {
        access::needs(caller, FORCE)?;
    }
    let spot = access::spot(caller, input.plot.or(input.id))?;
    let area = access::area(&call.own().view, spot)?;
    let id = look::value(look::typed(&call.own().view, spot));
    let Ok((_, plot)) = access::owned(area, spot.id) else {
        return Ok(unowned(caller, spot, id).into());
    };
    let standing = match call.sender() {
        Sender::Player(player) => Some(plot.standing(player)),
        _ => None,
    };
    let is_guest = matches!(standing, Some(Standing::Guest | Standing::Denied));
    let is_hidden = area.rules.flags.is_on(&plot.flags, flag::HIDE_INFO);
    if is_hidden && is_guest && !input.force {
        return Err(Message::new("find.info.hidden").into());
    }

    let mut lines = Vec::new();
    if input.category.is_none() {
        lines.push(Message::new("find.info.title").arg(id).heading());
    }
    let mut biome_at = None;
    for part in PARTS {
        if input.category.is_some_and(|only| only != part) {
            continue;
        }
        if part == Part::Biome {
            biome_at = Some(lines.len());
        } else {
            lines.extend(show(caller, area, plot, spot, part));
        }
    }
    let Some(line) = biome_at else {
        return Ok(lines.into());
    };
    let [x, z] = area.plots.grid().middle(spot.id);
    let [low, high] = area.rules.heights;
    Ok(Outcome::Own(Effect::Biome {
        world: area.world.clone(),
        at: BlockPos::new(x, 64.clamp(low, high.max(low)), z),
        answer: Box::new(move |biome| {
            let biome = biome.map_or_else(|| Message::new("find.info.far-away"), Message::text);
            lines.insert(line, Message::new("find.info.biome").arg(look::value(biome)));
            lines
        }),
    }))
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("find.info");

/// Nothing but that it can be claimed.
fn unowned(caller: Asker<'_>, spot: Spot, id: Message) -> Vec<Message> {
    let mut lines = vec![Message::new("find.info.unowned").arg(id)];
    let is_player = matches!(caller.sender(), Sender::Player(_));
    if is_player && access::may(caller, "soulplots.claim") {
        let command = format!("/plot {} claim", look::typed(&caller.own().view, spot));
        let shown = look::runs(
            look::value("/plot claim"),
            command,
            Message::new("find.info.claim-hover"),
        );
        lines.push(Message::new("find.info.claim").arg(shown));
    }
    lines
}

/// One line about a plot; `None` for what does not concern the sender.
fn show(
    caller: Asker<'_>,
    area: &Area,
    plot: &Plot,
    spot: Spot,
    part: Part,
) -> Option<Message> {
    let none = || Message::new("find.info.none");
    let settings = &caller.own().settings;
    let line = |key: &'static str, what: Message| Some(Message::new(key).arg(look::value(what)));
    let list = |key, role| line(key, members(caller, plot, role).unwrap_or_else(none));
    match part {
        Part::Id => line("find.info.id", spot.id.to_string().into()),
        Part::Alias => line("find.info.alias", plot.alias().map_or_else(none, Message::colored)),
        Part::Owner => line("find.info.owner", owners(caller, plot)),
        Part::Biome => None,
        Part::Size => {
            let [x, z] = area.plots.grid().size();
            let each = Message::new("find.info.each").arg(x).arg(z);
            let lots = plot.lots().len();
            let size = if lots > 1 {
                Message::new("find.info.merged").arg(lots).arg(each)
            } else {
                each
            };
            line("find.info.size", size)
        }
        Part::Build => line("find.info.build", may_build(caller, plot)?),
        Part::Seen => {
            let seen = seen(caller, plot).unwrap_or_else(none);
            line("find.info.seen", seen)
        }
        Part::Flags => line("find.info.flags", flags(caller, area, plot).unwrap_or_else(none)),
        Part::Trusted => list("find.info.trusted", Role::Trusted),
        Part::Members => list("find.info.members", Role::Added),
        Part::Denied => list("find.info.denied", Role::Denied),
        Part::Rating => line("find.info.rating", score::shown(plot, &settings.ratings).unwrap_or_else(none)),
        Part::Description => match area.rules.flags.value(&plot.flags, flag::DESCRIPTION) {
            Some(Value::Text(text)) => line("find.info.description", Message::colored(&**text)),
            _ => line("find.info.description", none()),
        },
        Part::Claimed => {
            let at = settings.timeformat.write(plot.claimed_ms);
            line("find.info.claimed", at.into())
        }
    }
}

/// Everybody who owns part of a plot.
pub fn owners(caller: Asker<'_>, plot: &Plot) -> Message {
    if plot.is_of_server() {
        return Message::new("find.info.server");
    }
    look::list(plot.owners().map(|owner| look::player(caller, owner)))
}

fn members(caller: Asker<'_>, plot: &Plot, role: Role) -> Option<Message> {
    let everybody = plot.members.everybody() == Some(role);
    let everybody = everybody.then(|| Message::new("find.info.everybody"));
    let named = plot.members.list(role);
    let more = named.len().saturating_sub(NAMES);
    let named = named.take(NAMES).map(|player| look::player(caller, player));
    let mut names: Vec<_> = everybody.into_iter().chain(named).collect();
    if more > 0 {
        names.push(Message::new("find.info.more").arg(more));
    }
    (!names.is_empty()).then(|| look::list(names))
}

fn may_build(caller: Asker<'_>, plot: &Plot) -> Option<Message> {
    let Sender::Player(player) = caller.sender() else {
        return None;
    };
    let online: Vec<_> = caller.players().iter().map(|player| player.id).collect();
    let answer = if plot.may_build(player, &|owner| online.contains(&owner)) {
        "find.info.yes"
    } else if access::may(caller, BUILD) {
        return Some(Message::new("find.info.by-permission").arg(BUILD));
    } else if plot.standing(player) == Standing::Added {
        "find.info.owner-away"
    } else {
        "find.info.no"
    };
    Some(Message::new(answer))
}

/// When an owner was in the game last.
fn seen(caller: Asker<'_>, plot: &Plot) -> Option<Message> {
    let online: Vec<_> = caller.players().iter().map(|player| player.id).collect();
    if plot.owners().any(|owner| online.contains(&owner)) {
        return Some(Message::new("find.info.now"));
    }
    let seen = caller.own();
    let last = plot.owners().filter_map(|owner| seen.server.last_seen(owner));
    let last = last.max()?;
    Some(seen.settings.timeformat.write(last).into())
}

/// The flags of a plot, then those of its area that hold because the plot says nothing.
fn flags(caller: Asker<'_>, area: &Area, plot: &Plot) -> Option<Message> {
    let of_area = area.rules.flags.flags().iter();
    let of_area = of_area.filter(|(flag, _)| !plot.flags.has(*flag));
    let own = plot.flags.iter().map(|entry| (entry, "find.info.own-flag"));
    let all = own.chain(of_area.map(|entry| (entry, "find.info.area-flag")));
    let all = all.filter(|((flag, _), _)| !flag.is_internal() && *flag != flag::DESCRIPTION);
    let all = all.map(|((flag, value), from)| (flag.name().to_owned(), value.to_string(), from));
    let of_others = caller.own().view.foreign().visible().filter_map(|flag| {
        let flag = AnyFlag::Foreign(Arc::clone(flag));
        let (value, whose) = flag.shown(Some(plot), &area.rules.flags)?;
        let from = match whose {
            Whose::Plot => "find.info.own-flag",
            Whose::Area => "find.info.area-flag",
            Whose::Default => return None,
        };
        Some((flag.name().to_owned(), value, from))
    });
    let shown: Vec<_> = all
        .chain(of_others)
        .map(|(name, value, from)| {
            let about = format!("/plot flag info {name}");
            look::runs(Message::text(format!("{name}={value}")), about, Message::new(from))
        })
        .collect();
    (!shown.is_empty()).then(|| look::list(shown))
}
