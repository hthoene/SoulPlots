//! `/plot area info`: what an area is like.

use soulkit::arguments;
use soulkit::command::{Optional, Outcome};
use soulkit::message::Message;
use soulplots_core::settings::{AreaKind, TERRAIN};
use soulplots_core::view::AreaNo;

use super::make;
use crate::kind::OneArea;
use crate::{Asker, Command, PLOT, SoulPlots, access, look};

arguments! {
    struct Input for SoulPlots {
        area: Option<AreaNo> = Optional(OneArea),
    }
}

pub const COMMAND: Command = Command::new(
    &["area info", "world info"],
    "soulplots.area.info",
    |given, call| {
        let area = Input::read(given)?.area;
        let area = area.or_else(|| access::area_here(call.caller()));
        let area = area.ok_or_else(|| Message::new("setup.which-area"))?;
        // Looks at each plot.
        Ok(Outcome::later(move |caller| Ok(show(caller, area)?.into())))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("setup.info");

fn show(caller: Asker<'_>, number: AreaNo) -> Result<Vec<Message>, Message> {
    let seen = caller.own();
    let area = seen.view.area(number).ok_or_else(access::no_area)?;
    let title = Message::new("setup.info.title").arg(&*area.name);
    let mut lines = vec![title.heading()];
    if !area.is_open {
        lines.push(look::error(Message::new("setup.info.closed")));
    } else if seen.view.world_of(number).is_none() {
        lines.push(look::error(Message::new("setup.info.not-loaded")));
    }
    let claimed: u64 = area
        .plots
        .iter()
        .map(|(_, plot)| plot.lots().len() as u64)
        .sum();
    let grid = area.plots.grid();
    let is_partial = grid.extent().is_some();
    let kind = if area.is_single() {
        AreaKind::Single
    } else if is_partial {
        AreaKind::Partial
    } else {
        AreaKind::Normal
    };
    let kind = Message::from(AreaKind::ALL.of(kind));
    lines.push(if !area.is_single() {
        let line = Message::new("setup.info.kind").arg(kind);
        line.arg(TERRAIN.of(area.rules.terrain))
    } else if area.is_unsure {
        Message::new("setup.info.single-unnoted").arg(kind)
    } else {
        Message::new("setup.info.single").arg(kind)
    });
    if area.is_single() {
        lines.push(Message::new("setup.info.single-claimed").arg(claimed.to_string()));
    } else if is_partial {
        let limits = grid.limits();
        let all = make::count(limits);
        lines.push(
            Message::new("setup.info.plots")
                .arg(all.to_string())
                .arg(limits.min.to_string())
                .arg(limits.max.to_string()),
        );
        let share = (claimed * 100 / all.max(1)).to_string();
        lines.push(
            Message::new("setup.info.share")
                .arg(claimed.to_string())
                .arg(share),
        );
    } else {
        lines.push(Message::new("setup.info.claimed").arg(claimed.to_string()));
    }
    let areas = seen.server.areas();
    if let Some(settings) = areas.get(&area.name) {
        let shown = |key: &str| Message::from(settings.shown(key));
        let line = |text: &'static str, keys: &[&str]| {
            keys.iter()
                .fold(Message::new(text), |line, key| line.arg(shown(key)))
        };
        if area.is_single() {
            let keys = ["plot.size", "plot.depth", "plot.height"];
            lines.push(line("setup.info.single-sizes", &keys));
            return Ok(lines);
        }
        lines.push(line(
            "setup.info.sizes",
            &["plot.size", "road.width", "plot.height"],
        ));
        if settings.is_wild() {
            lines.push(Message::new(if settings.generator.restore_terrain {
                "setup.info.restores"
            } else {
                "setup.info.keeps"
            }));
        } else {
            let keys = ["plot.floor", "plot.filling", "plot.biome"];
            lines.push(line("setup.info.blocks", &keys));
            let keys = ["wall.filling", "wall.block", "wall.block_claimed", "road.block"];
            lines.push(line("setup.info.roads", &keys));
        }
    }
    Ok(lines)
}
