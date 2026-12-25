//! Works on the ground of plots, which go on as orders.

use std::sync::Arc;

use soulkit::command::Caller as _;
use soulkit::uuid;
use soulkit_api::orders::new_id;
use soulkit_api::tools::{Bound, Caller, Follow, Instead, Progress, Tool};
use soulkit_api::{Reason, Refused, Wrong};
use soulkit_server::api::Gate;
use soulkit_server::sdk::{Ctx, Uuid};
use soulkit_server::who;
use soulplots_api::{self as api, Deed, Side};
use soulplots_commands::access::{self, Right, Spot};
use soulplots_core::plot::Plot;
use soulplots_core::work;

use super::super::caller::Call;
use super::super::orders;
use super::records::{Joined, Ordered, Worked};
use super::{Names, Offered, behalf, is_within, name, spot};
use crate::plugin::SoulPlots;

pub fn tools<'a>(tools: Offered<'a>, gate: &Arc<Gate>) -> Offered<'a> {
    let most = || {
        let gate = Arc::clone(gate);
        move || gate.most_open_orders()
    };
    let (clear, delete, merge, unlink) = (most(), most(), most(), most());
    let bounds = || [Bound::Player, Bound::Area];
    tools
        .add_by(
            Tool::danger(
                "clear",
                "Puts the untouched ground of a plot back. Everything built on it is lost and cannot be \
                 brought back here; owners, members and flags stay.",
            )
            .title("Clear a plot")
            .long()
            .preview()
            .heeds(bounds())
            .foreign(),
            move |plugin, ctx, caller, input: Ordered| {
                let asked = (Deed::Clear, None);
                order((plugin, ctx, clear()), caller, asked, [&input.area, &input.plot])
            },
        )
        .add_by(
            Tool::danger(
                "delete",
                "Takes a plot away from its owners and puts the untouched ground back. Everything built on \
                 it, its members and flags are lost and cannot be brought back here. Anybody can claim it \
                 then.",
            )
            .title("Delete a plot")
            .long()
            .preview()
            .heeds(bounds())
            .foreign(),
            move |plugin, ctx, caller, input: Ordered| {
                let asked = (Deed::Delete, None);
                order((plugin, ctx, delete()), caller, asked, [&input.area, &input.plot])
            },
        )
        .add_by(
            Tool::change(
                "merge",
                "Joins a plot with the plots of the same owner beside it to one plot. The road between \
                 them becomes a part of it. unlink takes them apart again.",
            )
            .title("Join plots")
            .long()
            .heeds([Bound::Player])
            .foreign(),
            move |plugin, ctx, caller, input: Joined| {
                let asked = (Deed::Merge, Some(input.way));
                order((plugin, ctx, merge()), caller, asked, [&input.area, &input.plot])
            },
        )
        .add_by(
            Tool::danger(
                "unlink",
                "Makes single plots of a joined one again. The roads between them come back, and what is \
                 built where they lie is lost.",
            )
            .title("Take joined plots apart")
            .long()
            .preview()
            .heeds(bounds())
            .foreign(),
            move |plugin, ctx, caller, input: Ordered| {
                let asked = (Deed::Unlink, None);
                order((plugin, ctx, unlink()), caller, asked, [&input.area, &input.plot])
            },
        )
        .orders(|plugin, _, caller, input| progress(plugin, caller, &input))
}

/// Begins a work. `most` orders can be open.
fn order(
    (plugin, ctx, most): (&SoulPlots, &Ctx<'_>, usize),
    caller: &Caller<'_>,
    (deed, way): (Deed, Option<Side>),
    [area, plot]: [&String; 2],
) -> Result<Worked, Instead> {
    let call = Call::new(plugin, Some(ctx), caller.plugin);
    let spot = spot(&call, area, plot)?;
    is_within(&call, caller, spot, true)?;
    if let Some(player) = caller.player {
        return order_as(plugin, &call, caller, (player, most), (spot, &deed, way));
    }
    if (caller.preview || !caller.confirmed)
        && let Some(question) = question(&call, spot, &deed, &who::name)?
    {
        return if caller.preview {
            Ok(previewed(&call, spot, &deed, question))
        } else {
            Err(Instead::Ask(question))
        };
    }
    let mut work = api::Work::clear(area, plot);
    (work.work, work.way) = (deed, way);
    let id = work.id;
    let taken = orders::work(&call, &plugin.orders, most, work)?;
    match taken.end {
        Some(end) => {
            ended(end).map_err(|why| Refused::new(Reason::Other("failed".into()), why).into())
        }
        None => Err(Instead::Order(uuid::write(id.to_u128()))),
    }
}

/// The same as the player's own command, whose work becomes an order then.
fn order_as(
    plugin: &SoulPlots,
    call: &Call<'_>,
    caller: &Caller<'_>,
    (player, most): (Uuid, usize),
    (spot, deed, way): (Spot, &Deed, Option<Side>),
) -> Result<Worked, Instead> {
    let by = &call.around.by;
    let open = plugin.orders.open(&call.own().server.newest(), by);
    if open >= most {
        let text = format!("{open} orders are open, at most {most} may be");
        return Err(Refused::new(Reason::Limit, text).into());
    }
    let way = way.as_ref().map_or("", Side::word);
    if !["", "north", "east", "south", "west", "all"].contains(&way) {
        return Err(Wrong::new("nobody knows this word").within("way").into());
    }
    // The command asks each player before it begins, so a preview changes nothing.
    let is_agreed = caller.confirmed && !caller.preview;
    match behalf::run(call, player, (spot, [deed.word(), way]), is_agreed) {
        Err(Instead::Ask(what)) if caller.preview => {
            return Ok(previewed(call, spot, deed, what));
        }
        done => done?,
    };
    let order = Arc::new(work::Ordered {
        id: new_id().to_u128(),
        plugin: by.as_ref().into(),
    });
    let noted = call.own().change(|view| {
        let area = view.area(spot.area);
        let Some(work) = area.and_then(|area| area.locks.by(spot.id)) else {
            return Ok(false);
        };
        view.order_work(work, &order);
        Ok(true)
    });
    if noted.map_err(|why| call.refused(&why.into()))? {
        return Err(Instead::Order(uuid::write(order.id)));
    }
    // It was over before it could be noted.
    Ok(worked(call, spot, deed))
}

fn worked(call: &Call<'_>, spot: Spot, deed: &Deed) -> Worked {
    let view = call.view();
    let area = view.area(spot.area).map(|area| area.name.to_string());
    Worked {
        work: deed.word().to_owned(),
        area: area.unwrap_or_default(),
        plot: spot.id.to_string(),
        text: None,
    }
}

fn previewed(call: &Call<'_>, spot: Spot, deed: &Deed, what: String) -> Worked {
    let text = Some(what);
    let worked = worked(call, spot, deed);
    Worked { text, ..worked }
}

/// What a person has to agree to; `None` where nothing is lost. What is refused anyway is refused here.
fn question(
    call: &Call<'_>,
    spot: Spot,
    deed: &Deed,
    names: Names<'_>,
) -> Result<Option<String>, Refused> {
    let view = call.view();
    let area = access::area(&view, spot);
    let found = area.and_then(|area| Ok((area, Right::of_plugin().check(area, spot.id)?.1)));
    let (area, plot) = found.map_err(|why| call.refused(&why.into()))?;
    let what = match deed {
        Deed::Clear => "Clear the plot",
        Deed::Delete => "Delete the plot",
        Deed::Unlink => "Take apart the joined plot",
        _ => return Ok(None),
    };
    let lost = match deed {
        Deed::Clear => "Everything built on it is lost.",
        Deed::Delete => "Its owners lose it with everything built on it.",
        _ => "The roads come back, and what is built where they lie is lost.",
    };
    let (id, area, owners) = (spot.id, &area.name, whose(plot, names));
    Ok(Some(format!(
        "{what} {id} in the area {area}, which belongs to {owners}? {lost}"
    )))
}

fn whose(plot: &Plot, names: Names<'_>) -> String {
    let owners: Vec<_> = plot.owners().map(|owner| name(names, owner)).collect();
    if owners.is_empty() {
        return "the server".to_owned();
    }
    owners.join(", ")
}

fn ended(end: api::Done) -> Result<Worked, String> {
    if !end.is_done() {
        return Err(end.text.unwrap_or_else(|| "it has failed".to_owned()));
    }
    Ok(Worked {
        work: end.work.word().to_owned(),
        area: end.area,
        plot: end.plot,
        text: None,
    })
}

fn progress(plugin: &SoulPlots, caller: &Caller<'_>, input: &Follow) -> Result<Progress, Instead> {
    let id = uuid::read(&input.order).ok_or_else(|| Refused::not_found("order"))?;
    let far = orders::progress(plugin, caller.plugin, Uuid::from_u128(id))?;
    Ok(told(far, input.cancel))
}

/// How far a work is, in words.
pub fn told(far: api::Progress, is_to_stop: bool) -> Progress {
    if let Some(end) = far.end {
        return ended(end).map_or_else(Progress::failed, Progress::done);
    }
    let mut text = match far.state {
        api::State::Waiting => "waits for earlier work".to_owned(),
        api::State::Failing => {
            let why = far.text.unwrap_or_default();
            format!("it did not work and is tried again: {why}")
        }
        _ => "works on the ground".to_owned(),
    };
    if is_to_stop {
        text.push_str("; work on a plot cannot be stopped");
    }
    Progress::at(None).doing(text)
}
