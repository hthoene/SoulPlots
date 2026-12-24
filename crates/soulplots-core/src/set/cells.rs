//! From an id to its plot.

use std::sync::Arc;

use super::tree::Tree;
use crate::grid::{Joins, PlotId};

/// Into so many parts the table is divided. A change copies one of them.
const PART_BITS: u32 = 10;

/// How many plots can have a number of their own.
pub(super) const MOST: u32 = (1 << 24) - 1;

/// A claimed cell. Hashed, so that finding one takes the same time however many there are.
#[derive(Clone, Copy, Debug)]
struct Cell {
    id: PlotId,
    /// The plot in the lower 24 bits, all ones for an empty place; its joins above.
    plot: u32,
}

const EMPTY: Cell = Cell {
    id: PlotId::new(0, 0),
    plot: MOST,
};

/// The claimed cells of an area.
#[derive(Clone, Debug, Default)]
pub(super) struct Cells(Tree<Option<Arc<[Cell]>>>);

/// Spreads a number, so that neighbours lie far apart.
#[inline]
pub(super) const fn spread(mut number: u64) -> u64 {
    number = (number ^ number >> 32).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    number = (number ^ number >> 29).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    number ^ number >> 32
}

/// The part of the table a hash belongs to.
#[inline]
#[allow(clippy::cast_possible_truncation, reason = "ten bits are left")]
pub(super) const fn part(hash: u64) -> usize {
    (hash >> (64 - PART_BITS)) as usize
}

#[allow(clippy::cast_sign_loss, reason = "only the bits count")]
const fn hash(id: PlotId) -> u64 {
    spread((id.x as u32 as u64) << 32 | id.z as u32 as u64)
}

/// The first place to look at in a part of this length.
#[allow(clippy::cast_possible_truncation, reason = "below the length")]
const fn first(hash: u64, len: usize) -> usize {
    (((hash & 0xFFFF_FFFF) * len as u64) >> 32) as usize
}

impl Cell {
    const fn is_empty(&self) -> bool {
        self.plot & MOST == MOST
    }
}

impl Cells {
    /// The plot of a cell and what of the road around it belongs to it.
    #[inline]
    #[allow(clippy::cast_possible_truncation, reason = "eight bits are left")]
    pub(super) fn get(&self, id: PlotId) -> Option<(u32, Joins)> {
        let hash = hash(id);
        let cells = self.0.get(part(hash))?.as_deref()?;
        let mut at = first(hash, cells.len());
        // There is always an empty place.
        loop {
            let cell = &cells[at];
            if cell.is_empty() {
                return None;
            }
            if cell.id == id {
                return Some((cell.plot & MOST, Joins((cell.plot >> 24) as u8)));
            }
            at = if at + 1 == cells.len() { 0 } else { at + 1 };
        }
    }

    /// Writes what belongs to a cell, or takes it out.
    pub(super) fn put(&mut self, id: PlotId, plot: Option<(u32, Joins)>) {
        let part = self.0.entry(part(hash(id)));
        let old = part.as_deref().unwrap_or_default();
        let others = old
            .iter()
            .filter(|cell| !cell.is_empty() && cell.id != id)
            .copied();
        let new = plot.map(|(plot, joins)| Cell {
            id,
            plot: plot & MOST | u32::from(joins.0) << 24,
        });
        let cells: Vec<Cell> = others.chain(new).collect();
        *part = (!cells.is_empty()).then(|| {
            // Three of four places are taken.
            let len = cells.len() + cells.len() / 3 + 1;
            let mut table = vec![EMPTY; len];
            for cell in cells {
                let mut at = first(hash(cell.id), len);
                while !table[at].is_empty() {
                    at = (at + 1) % len;
                }
                table[at] = cell;
            }
            table.into()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_is_found_again() {
        let ids = (-60..60).flat_map(|x| (-60..60).map(move |z| PlotId::new(x, z)));
        let mut cells = Cells::default();
        let joins = |number: u32| Joins(number.to_le_bytes()[0]);
        for (number, id) in (0..).zip(ids.clone()) {
            cells.put(id, Some((number, joins(number))));
        }
        for (number, id) in (0..).zip(ids.clone()) {
            assert_eq!(cells.get(id), Some((number, joins(number))));
        }
        assert_eq!(cells.get(PlotId::new(60, 0)), None);
        for id in ids.clone().step_by(2) {
            cells.put(id, None);
        }
        for (number, id) in (0..).zip(ids) {
            assert_eq!(cells.get(id).is_some(), number % 2 == 1);
        }
    }
}
