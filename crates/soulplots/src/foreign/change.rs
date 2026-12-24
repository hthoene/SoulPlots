//! Claiming and changing plots: from what another plugin sends to what the commands do.

use std::collections::BTreeSet;

use soulkit::command::Caller;
use soulkit::command::players::{KnownPlayer, Players};
use soulkit_api::{Fault, Wrong};
use soulkit_server::sdk::{Uuid, error};
use soulplots_api::{self as api, Changed, Claimed, Who};
use soulplots_commands::access::Spot;
use soulplots_commands::foreign::{self, By, Changes, Plots, Reply, Size};
use soulplots_core::plot::Home;

use super::caller::Call;
use super::{open_area, plot_id};

/// Changes a plot, and brings away whoever is denied there now.
pub fn change(call: &Call<'_>, asked: api::Change) -> Result<Changed, Fault> {
    let spot = spot(call, &asked.area, &asked.plot)?;
    let changes = changes(asked, &|id| call.player_name(id))?;
    let by = By {
        plugin: call.around.by.clone(),
        player: None,
    };
    let done = foreign::change(call, &by, spot, &changes);
    let done = done.map_err(|refusal| call.refused(&refusal))?;
    if let Some(travel) = call.around.travel.get() {
        for trip in done.trips {
            // The plot is changed all the same, and nobody denied gets far on it.
            if let Err(problem) = travel.go(trip) {
                error!("a player stays on a plot that denies them: {problem}");
            }
        }
    }
    Ok(Changed::new(done.differs))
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

fn spot(call: &Call<'_>, area: &str, plot: &str) -> Result<Spot, Fault> {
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
