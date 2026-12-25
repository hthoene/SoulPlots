//! What a plot begins with besides its ground: the schematic of its area.

use std::sync::Arc;

use soulkit::command::kind::Kind;
use soulkit::command::{Caller, Fault, Offers};
use soulkit::message::Message;
use soulplots_core::view::{AreaNo, OnClaim, View, WorkNo};
use soulplots_core::work::Asked;

use crate::access::{self, Spot};
use crate::{Asker, SoulPlots, begin, look};

/// The name of one the area offers.
#[derive(Clone, Copy, Debug)]
pub struct OneOfArea;

impl Kind<SoulPlots> for OneOfArea {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let area = access::area_here(caller);
        let Some(area) = area.and_then(|area| caller.own().view.area(area)) else {
            return;
        };
        let choice = area.rules.schematic.choice.iter();
        for name in choice.filter(|name| allowed(caller, name).is_ok()) {
            offers.add(name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("claim.kind.schematic")
    }
}

/// Whether the sender may have this one.
fn allowed(caller: Asker<'_>, name: &str) -> Result<(), Message> {
    if access::may(caller, "soulplots.admin.command.schematic") {
        return Ok(());
    }
    let name = name.to_ascii_lowercase();
    access::needs(caller, &format!("soulplots.claim.{name}"))
}

/// The schematic for a new plot: the one somebody has typed, or that of the area.
pub fn chosen(
    caller: Asker<'_>,
    area: AreaNo,
    typed: Option<&str>,
) -> Result<Option<String>, Message> {
    let area = caller.own().view.area(area).ok_or_else(access::no_area)?;
    let OnClaim { always, choice } = &*Arc::clone(&area.rules.schematic);
    let Some(typed) = typed else {
        return Ok(always.clone());
    };
    if choice.is_empty() {
        return Err(Message::new("claim.schematic.none"));
    }
    let mut names = choice.iter();
    let name = names.find(|name| name.eq_ignore_ascii_case(typed));
    let name = name.ok_or_else(|| {
        let names = Message::listed(choice.iter().map(|name| Message::text(&**name)));
        Message::new("claim.schematic.unknown")
            .arg(look::value(typed))
            .arg(names)
    })?;
    allowed(caller, name)?;
    Ok(Some(name.clone()))
}

/// Puts it on a plot that was claimed in the same step, and answers which work that is.
pub fn put(
    view: &mut View,
    spot: Spot,
    file: Option<&str>,
    asked: Asked,
) -> Result<Option<WorkNo>, Message> {
    let Some(file) = file else { return Ok(None) };
    let plot = view.area(spot.area).and_then(|area| area.plots.at(spot.id));
    let plot = plot.ok_or_else(|| Message::new("access.changed"))?;
    let pasted = view.paste(spot.area, plot, file, asked);
    pasted
        .map(Some)
        .map_err(|why| begin::refused(&why, view, spot))
}
