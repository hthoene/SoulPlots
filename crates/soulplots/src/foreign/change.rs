//! Claiming and changing plots: from what another plugin sends to what the commands do.

use std::cell::RefCell;
use std::collections::BTreeSet;

use soulkit::command::Caller;
use soulkit::command::players::{KnownPlayer, Players};
use soulkit_api::{Conflict, Conflicts, Fault, Refused, Wrong};
use soulkit_server::sdk::Uuid;
use soulplots_api::{self as api, Changed, Claimed, Seen, Version, Versions, Who};
use soulplots_commands::access::Spot;
use soulplots_commands::foreign::{self, By, Changes, Plots, Reply, Size};
use soulplots_core::plot::Home;
use soulplots_core::view::View;

use super::caller::Call;
use super::values::{Field, PARTS, Values};
use super::{open_area, plot_id};
use crate::changers::Changers;

/// Changes a plot, and brings away whoever is denied there now.
pub fn change(
    call: &Call<'_>,
    changers: &Changers,
    mut asked: api::Change,
) -> Result<Changed, Fault> {
    let spot = spot(call, &asked.area, &asked.plot)?;
    let expects = std::mem::take(&mut asked.expects);
    let has_versions = asked.versions;
    let expected = expected(
        Values::at(&call.view(), spot, call.view().foreign()),
        expects,
    )?;
    let changes = changes(asked, &|id| call.player_name(id))?;
    let by = By {
        plugin: call.around.by.clone(),
        player: None,
    };
    // The state that is not as it was seen. What the refusal says is put together without the lock.
    let other = RefCell::new(None);
    let is_seen = |view: &View| {
        let is_seen = is_seen(&expected, Values::at(view, spot, view.foreign()));
        if !is_seen {
            *other.borrow_mut() = Some(view.clone());
        }
        is_seen
    };
    let done = foreign::change(call, &by, spot, &changes, &is_seen);
    let done = done.map_err(|refusal| match other.take() {
        Some(view) => {
            let last = |field: &_| changers.last(spot.area, spot.id, field);
            conflict(&view, spot, &expected, last)
        }
        None => call.refused(&refusal),
    })?;
    call.bring_away(done.trips);
    let mut changed = Changed::new(done.differs);
    if has_versions {
        let view = call.view();
        let values = Values {
            plot: Some(&done.plot),
            foreign: view.foreign(),
        };
        let area = view.area(spot.area).map(|area| area.name.to_string());
        changed.plots = Some(vec![Seen {
            area: area.unwrap_or_default(),
            plot: done.plot.id().to_string(),
            versions: seen(values, &changes, expected),
        }]);
    }
    Ok(changed)
}

/// A value as the plugin has seen it.
#[derive(Debug)]
pub struct Expected {
    /// As the plugin has written it.
    name: String,
    field: Field,
    version: Version,
}

/// Reads what somebody has seen of a plot.
pub fn expected(plot: Values<'_>, expects: Versions) -> Result<Vec<Expected>, Fault> {
    let read = |(name, version): (String, Version)| {
        let field = field(&name).map_err(|wrong| wrong.within("expects"))?;
        if let Field::Flag(flag) = &field
            && !plot.knows(flag)
        {
            return Err(Refused::not_found(&format!("flag {flag}"))
                .with("field", name)
                .into());
        }
        Ok(Expected {
            name,
            field,
            version,
        })
    };
    expects.into_iter().map(read).collect()
}

/// The value with this name.
pub fn field(name: &str) -> Result<Field, Wrong> {
    if let Some((_, field, _)) = PARTS.iter().find(|(part, ..)| *part == name) {
        return Ok(field.clone());
    }
    match name.strip_prefix("flags.") {
        Some(flag) if !flag.is_empty() => Ok(Field::Flag(flag.to_ascii_lowercase().into())),
        _ => {
            let what = "a plot has no such value; there are owners, trusted, added, denied, alias, \
                        home, flags and flags.<name>";
            Err(Wrong::new(what).within(name))
        }
    }
}

pub fn is_seen(expected: &[Expected], values: Values<'_>) -> bool {
    let mut all = expected.iter();
    all.all(|one| values.version(&one.field) == one.version)
}

/// The refusal for whoever has seen other values than these; `last` says who has changed one.
pub fn conflict(
    view: &View,
    spot: Spot,
    expected: &[Expected],
    last: impl Fn(&Field) -> Option<soulkit_api::By>,
) -> Refused {
    let values = Values::at(view, spot, view.foreign());
    let mut conflicts = Conflicts::default();
    let mut text = None;
    for Expected {
        name,
        field,
        version,
    } in expected
    {
        let now = values.version(field);
        if now == *version {
            continue;
        }
        text.get_or_insert_with(|| format!("{name} of the plot {} is not as it was seen", spot.id));
        let mut conflict = Conflict::new(name.clone());
        if let Some(value) = values.get(field) {
            conflict = conflict.now(value, now);
        }
        conflict.by = last(field);
        conflicts.add(conflict);
    }
    conflicts.refused(text.unwrap_or_default())
}

/// The versions of what a call names.
pub fn seen(values: Values<'_>, changes: &Changes, expected: Vec<Expected>) -> Versions {
    let has = |people: &Players| people.everyone || !people.known.is_empty();
    let Changes {
        remove,
        trust,
        add,
        deny,
        ..
    } = changes;
    // Whoever comes into a list leaves the others, and so does an owner.
    let people = changes.owner.is_some() || [remove, trust, add, deny].into_iter().any(has);
    let is_named = |field: &Field| match field {
        Field::Owners => changes.owner.is_some(),
        Field::Trusted | Field::Added | Field::Denied => people,
        Field::Alias => changes.alias.is_some(),
        Field::Home => changes.home.is_some(),
        Field::Flags | Field::Flag(_) => !changes.flags.is_empty(),
    };
    let parts = PARTS.iter().filter(|(_, field, _)| is_named(field));
    let parts = parts.map(|(name, field, _)| ((*name).to_owned(), values.version(field)));
    let flags = changes.flags.iter().map(|(name, _)| {
        let field = Field::Flag(name.to_ascii_lowercase().into());
        (format!("flags.{name}"), values.version(&field))
    });
    let expected = expected.into_iter();
    let expected = expected.map(|one| (one.name, values.version(&one.field)));
    parts.chain(flags).chain(expected).collect()
}

/// Claims a plot. What costs money goes on in the background.
pub fn claim(call: &Call<'_>, asked: &api::Claim) -> Result<Claimed, Fault> {
    let plots = match (&asked.plot, &asked.auto) {
        (Some(plot), None) => Plots::At(spot(call, &asked.area, plot)?),
        (None, Some(size)) => {
            let (area, _) = open_area(&call.view(), &asked.area)?;
            Plots::Next(area, Size([size.x, size.z]))
        }
        (Some(_), Some(_)) => {
            let wrong = Wrong::new("there is `plot` already, only one of them is possible");
            return Err(wrong.within("auto").into());
        }
        (None, None) => {
            let wrong = Wrong::new("it is missing, and so is `auto`");
            return Err(wrong.within("plot").into());
        }
    };
    let wish = foreign::Claim {
        player: asked.player.to_u128(),
        plots,
        is_free: asked.free,
    };
    let reply = foreign::claim(call, &call.around.by, wish);
    let (spot, reply) = reply.map_err(|refusal| call.refused(&refusal))?;
    let mut is_paying = false;
    if let Reply::Later(rest) = reply {
        // It can also be that only joining it with the plots beside it costs something.
        let newest = call.own().server.newest();
        let area = newest.area(spot.area);
        is_paying = area.is_none_or(|area| area.plots.at(spot.id).is_none());
        call.around.clone().go_on(rest)?;
    }
    Ok(Claimed::new(spot.id.to_string(), is_paying))
}

/// The plot of an area that is there and open.
pub fn spot(call: &Call<'_>, area: &str, plot: &str) -> Result<Spot, Fault> {
    let view = call.view();
    let (number, area) = open_area(&view, area)?;
    let id = plot_id(area, plot)?;
    Ok(Spot { area: number, id })
}

/// Reads what shall be different. `name` knows the names of players.
pub fn changes(
    asked: api::Change,
    name: &dyn Fn(u128) -> Option<String>,
) -> Result<Changes, Wrong> {
    let people = |all: Vec<Who>, field| {
        let (mut players, mut seen) = (Players::default(), BTreeSet::new());
        for (index, who) in all.into_iter().enumerate() {
            match who {
                Who::Everybody => players.everyone = true,
                Who::Player(player) => {
                    let id = player.to_u128();
                    // Each once: a list says who comes into it.
                    if seen.insert(id) {
                        players.known.push(KnownPlayer { id, name: name(id) });
                    }
                }
                _ => {
                    let wrong = Wrong::new("nobody knows this kind of people");
                    return Err(wrong.at(index).within(field));
                }
            }
        }
        Ok(players)
    };
    let home = |home: api::Home| {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a direction needs no more digits"
        )]
        let turn = |degrees: f64| degrees as f32;
        Home {
            at: [home.x, home.y, home.z],
            yaw: turn(home.yaw),
            pitch: turn(home.pitch),
        }
    };
    Ok(Changes {
        flags: asked.flags.into_iter().collect(),
        remove: people(asked.remove, "remove")?,
        trust: people(asked.trust, "trust")?,
        add: people(asked.add, "add")?,
        deny: people(asked.deny, "deny")?,
        alias: asked.alias,
        home: asked.home.map(|to| to.map(home)),
        owner: asked.owner.map(Uuid::to_u128),
    })
}
