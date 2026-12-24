//! Clusters: rectangles of plots in which only invited players may claim.

mod found;
mod people;

use soulkit::message::Message;
use soulplots_core::grid::Limits;
use soulplots_core::plot::Lot;
use soulplots_core::view::Area;

use crate::Command;

soulkit::area! {
    Command: overview, list, info, create, delete, resize, invite, kick, leave, helpers, tp, sethome
}

/// The owners of the plots between two ids, each once.
fn owners(area: &Area, limits: &Limits) -> Vec<u128> {
    let plots = area.plots.iter().filter(|(_, plot)| !plot.is_of_server());
    let lots = plots.flat_map(|(_, plot)| plot.lots());
    let inside = lots.filter(|lot| limits.has(lot.id()));
    let mut owners: Vec<_> = inside.map(Lot::owner).collect();
    owners.sort_unstable();
    owners.dedup();
    owners
}

fn too_many() -> Message {
    Message::new("access.too-many-members")
}

#[cfg(test)]
mod tests;
