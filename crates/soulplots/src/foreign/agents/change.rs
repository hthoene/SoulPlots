//! Claiming plots, and changing what they have.

use soulkit::command::Caller as _;
use soulkit::uuid;
use soulkit_api::tools::{Bound, Caller, Instead, Tool};
use soulkit_api::{Fault, Reason, Refused, Wrong};
use soulkit_server::sdk::{Ctx, Uuid};
use soulkit_server::worlds;
use soulplots_api as api;
use soulplots_commands::access::Spot;
use soulplots_commands::foreign::{self, Behalf, Plots, Reply, Size};
use soulplots_core::plot::AnyFlag;
use soulplots_core::view::View;

use super::super::caller::Call;
use super::super::change as values;
use super::super::values::Values;
use super::super::{follow, open_area, world_of};
use super::records::{Change, Claim, Claimed, Edited};
use super::{Offered, behalf, is_within, player, spot};
use crate::plugin::SoulPlots;

/// Letters of the name of a player.
const MOST_LETTERS: usize = 16;

pub fn tools(tools: Offered<'_>) -> Offered<'_> {
    tools
        .add_by(
            Tool::change(
                "claim",
                "Gives a player a plot that nobody owns: the one you name, or the next free one. Limit \
                 and price of the player count unless it is free. They are not taken there.",
            )
            .title("Claim a plot")
            .long()
            .heeds([Bound::Player])
            .foreign(),
            |plugin, ctx, caller, input| claim(plugin, ctx, caller, &input),
        )
        .add_by(
            Tool::change(
                "change",
                "Changes what a plot has: who may build there or has to stay outside, its flags and its \
                 name. Only what you name changes. The ground stays as it is.",
            )
            .title("Change a plot")
            .long()
            .heeds([Bound::Player, Bound::Area, Bound::Blocks])
            .foreign(),
            change,
        )
}

fn claim(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    caller: &Caller<'_>,
    input: &Claim,
) -> Result<Claimed, Instead> {
    let call = Call::new(plugin, Some(ctx), caller.plugin);
    let named = input.player.as_deref().map(player).transpose()?;
    if let Some(own) = caller.player {
        if input.free || named.is_some_and(|named| named != own.to_u128()) {
            let text = "for a player only they themself can get a plot, with their limit and price";
            return Err(Refused::new(Reason::NotAllowed, text).into());
        }
        return claim_as(&call, caller, own, input);
    }
    let player = named.ok_or_else(|| Wrong::new("it is missing").within("player"))?;
    let plots = match &input.plot {
        Some(plot) => Plots::At(spot(&call, &input.area, plot)?),
        None => Plots::Next(open_area(&call.view(), &input.area)?.0, Size([1, 1])),
    };
    let wish = foreign::Claim {
        player,
        plots,
        is_free: input.free,
    };
    let claimed =
        foreign::claim(&call, &call.around.by, wish).and_then(|(spot, reply)| match reply {
            Reply::Now(_) => Ok(spot),
            // The payment, which is waited for here.
            Reply::Later(rest) => rest(&call),
        });
    let spot = claimed.map_err(|why| call.refused(&why))?;
    Ok(claimed_there(&call, spot, None))
}

fn claimed_there(call: &Call<'_>, spot: Spot, text: Option<String>) -> Claimed {
    let view = call.own().server.newest();
    let area = view.area(spot.area).map(|area| area.name.to_string());
    Claimed {
        area: area.unwrap_or_default(),
        plot: super::orders::base(&view, spot).to_string(),
        text,
    }
}

/// As `/plot claim` and `/plot auto` do it.
fn claim_as(
    call: &Call<'_>,
    caller: &Caller<'_>,
    own: Uuid,
    input: &Claim,
) -> Result<Claimed, Instead> {
    if let Some(plot) = &input.plot {
        let spot = spot(call, &input.area, plot)?;
        let lines = behalf::run(call, own, (spot, ["claim", ""]), caller.confirmed)?;
        return Ok(claimed_there(call, spot, Some(lines.join(" "))));
    }
    behalf::may(call, caller, &["soulplots.auto"])?;
    let view = call.view();
    let (number, area) = open_area(&view, &input.area)?;
    // The command takes the area in which the player is.
    let [x, z] = area.plots.grid().middle(area.plots.grid().limits().min);
    let world = view
        .world_of(number)
        .and_then(|world| worlds::name(world_of(world)));
    let world = world.ok_or_else(|| {
        let text = format!("the world {} is not loaded", area.world);
        Refused::new(Reason::NotLoaded, text)
    })?;
    let has = |view: &View| -> Vec<Spot> {
        let plots = view.plots_of(own.to_u128());
        let plots = plots.filter(|(area, _)| *area == number);
        let lots =
            plots.flat_map(|(area, plot)| plot.lots().iter().map(move |lot| (area, lot.id())));
        lots.map(|(area, id)| Spot { area, id }).collect()
    };
    let before = has(&call.own().server.newest());
    let there = Behalf::new(call, &call.around.by, own.to_u128());
    let there = there.standing(world.id, soulkit::pos::BlockPos::new(x, 0, z));
    let said = there.run(["", "auto", ""], caller.confirmed);
    let lines = behalf::carry_out(call, own, said)?;
    let mut now = has(&call.own().server.newest()).into_iter();
    let new = now.find(|spot| !before.contains(spot));
    let new = new.ok_or_else(|| Refused::new(Reason::NotFound, lines.join(" ")))?;
    Ok(claimed_there(call, new, Some(lines.join(" "))))
}

fn change(
    plugin: &SoulPlots,
    ctx: &Ctx<'_>,
    caller: &Caller<'_>,
    input: Change,
) -> Result<Edited, Instead> {
    follow(plugin, !input.expects.is_empty());
    let call = Call::new(plugin, Some(ctx), caller.plugin);
    let spot = spot(&call, &input.area, &input.plot)?;
    is_within(&call, caller, spot, input.alias.is_some())?;
    if input.alias.is_some()
        && caller
            .blocks
            .is_some_and(|most| most < signs(&call.view(), spot))
    {
        let text =
            "the signs of the plot would change, and they are more blocks than you may change";
        return Err(Refused::new(Reason::Limit, text).into());
    }
    if let Some(own) = caller.player {
        is_seen(plugin, &call, spot, &input)?;
        return change_as((plugin, ctx), caller, own, (spot, &input));
    }
    let changed = values::change(&call, plugin.areas.changers(), wanted(input)?)?;
    Ok(Edited {
        changed: !changed.differs.is_empty(),
        done: changed.differs,
        failed: Vec::new(),
    })
}

/// Each part of a plot has one sign at most.
fn signs(view: &View, spot: Spot) -> u64 {
    let area = view.area(spot.area);
    let plot = area.and_then(|area| area.plots.get(area.plots.at(spot.id)?));
    plot.map_or(1, |plot| {
        u64::try_from(plot.lots().len()).unwrap_or(u64::MAX)
    })
}

/// The change as other plugins send it.
fn wanted(input: Change) -> Result<api::Change, Fault> {
    let people = |all: Vec<String>, field| {
        let one = |(at, who): (usize, String)| {
            if who == "*" {
                return Ok(api::Who::Everybody);
            }
            let id = player(&who).map_err(|why| why.with("field", format!("{field}[{at}]")))?;
            Ok(api::Who::Player(Uuid::from_u128(id)))
        };
        all.into_iter()
            .enumerate()
            .map(one)
            .collect::<Result<Vec<_>, Refused>>()
    };
    let mut change = api::Change::of(input.area, input.plot);
    change.remove = people(input.remove, "remove")?;
    change.trust = people(input.trust, "trust")?;
    change.add = people(input.add, "add")?;
    change.deny = people(input.deny, "deny")?;
    change.flags = input.flags;
    change.alias = input
        .alias
        .map(|alias| Some(alias).filter(|alias| !alias.is_empty()));
    change.expects = input.expects;
    Ok(change)
}

/// Refuses if a value is not as it was seen.
fn is_seen(plugin: &SoulPlots, call: &Call<'_>, spot: Spot, input: &Change) -> Result<(), Fault> {
    let view = call.view();
    let now = Values::at(&view, spot, view.foreign());
    let expected = values::expected(now, input.expects.clone())?;
    if values::is_seen(&expected, now) {
        return Ok(());
    }
    let changers = plugin.areas.changers();
    let last = |field: &_| changers.last(spot.area, spot.id, field);
    Err(values::conflict(&view, spot, &expected, last).into())
}

/// One command after the other, as the player would type them. What one refuses keeps the next ones from
/// nothing.
fn change_as(
    (plugin, ctx): (&SoulPlots, &Ctx<'_>),
    caller: &Caller<'_>,
    own: Uuid,
    (spot, input): (Spot, &Change),
) -> Result<Edited, Instead> {
    let lines = lines(&plugin.areas.get(), input)?;
    if lines.is_empty() {
        return Err(Wrong::new("nothing is named that shall be different").into());
    }
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    let mut first = None;
    for (name, behind) in &lines {
        // Each has to see what the one before has changed.
        let call = Call::new(plugin, Some(ctx), caller.plugin);
        match behalf::run(&call, own, (spot, [name, behind]), caller.confirmed) {
            Ok(told) => done.push(told.join(" ")),
            Err(Instead::Fault(Fault::Refused(why))) => {
                failed.push(format!("{name} {behind}: {}", why.text));
                first.get_or_insert(why);
            }
            Err(other) if done.is_empty() && failed.is_empty() => return Err(other),
            // A question would have the whole request repeated.
            Err(_) => failed.push(format!("{name} {behind}: it has to be done by itself")),
        }
    }
    match first {
        Some(why) if done.is_empty() => Err(why.into()),
        _ => Ok(Edited {
            changed: !done.is_empty(),
            done,
            failed,
        }),
    }
}

/// The commands that make a change. Nothing in them can become another argument than it is meant for.
pub fn lines(view: &View, input: &Change) -> Result<Vec<(&'static str, String)>, Fault> {
    let mut lines = Vec::new();
    let people = [
        ("remove", &input.remove),
        ("trust", &input.trust),
        ("add", &input.add),
        ("deny", &input.deny),
    ];
    for (name, who) in people {
        for (at, who) in who.iter().enumerate() {
            let is_letter = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let is_name = (1..=MOST_LETTERS).contains(&who.len()) && who.chars().all(is_letter);
            if !(is_name || who == "*" || uuid::read(who).is_some()) {
                let wrong = Wrong::new("it is neither a name nor a UUID nor *");
                return Err(wrong.at(at).within(name).into());
            }
        }
        if !who.is_empty() {
            lines.push((name, who.join(",")));
        }
    }
    for (name, value) in &input.flags {
        let flag = AnyFlag::find(name, view.foreign());
        let flag = flag.filter(|flag| !flag.is_internal());
        let flag = flag.ok_or_else(|| Refused::not_found(&format!("flag {name}")))?;
        lines.push(match value {
            None => ("flag remove", flag.name().to_owned()),
            Some(value) if value.trim().is_empty() || value.contains(['\n', '\r']) => {
                let wrong = Wrong::new("it is one line, and null takes a flag away");
                return Err(wrong.within(name).within("flags").into());
            }
            Some(value) => ("flag set", format!("{} {value}", flag.name())),
        });
    }
    match input.alias.as_deref() {
        None => {}
        Some("") => lines.push(("alias", "remove".to_owned())),
        Some(alias) if alias.contains(|c: char| c.is_whitespace() || "\"'\\".contains(c)) => {
            let wrong = Wrong::new("it is one word without quotes");
            return Err(wrong.within("alias").into());
        }
        Some(alias) => lines.push(("alias", format!("set {alias}"))),
    }
    Ok(lines)
}
