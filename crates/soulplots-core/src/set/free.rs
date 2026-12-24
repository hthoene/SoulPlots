//! Which places in the order of `/plot auto` are taken.

use std::ops::Range;

use super::tree::Tree;

/// Places beyond are looked up in the table of cells instead. They begin 512 plots away from the
/// middle.
pub(super) const KNOWN: u64 = 1 << 20;

/// One bit per place, so that the first free one among 100,000 is found in 1,600 steps.
#[derive(Clone, Debug, Default)]
pub(super) struct Taken(Tree<u64>);

#[allow(clippy::cast_possible_truncation, reason = "far below the limit")]
const fn word(place: u64) -> usize {
    (place / 64) as usize
}

impl Taken {
    pub(super) fn put(&mut self, place: u64, is_taken: bool) {
        if place >= KNOWN {
            return;
        }
        let bits = self.0.entry(word(place));
        if is_taken {
            *bits |= 1 << (place % 64);
        } else {
            *bits &= !(1 << (place % 64));
        }
    }

    /// The first free place in a range that ends at [`KNOWN`] at the latest.
    pub(super) fn first(&self, places: Range<u64>) -> Option<u64> {
        let mut place = places.start;
        while place < places.end {
            let bits = self.0.get(word(place)).copied().unwrap_or(0);
            let free = !bits >> (place % 64);
            if free != 0 {
                place += u64::from(free.trailing_zeros());
                return (place < places.end).then_some(place);
            }
            place = (place / 64 + 1) * 64;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_free_place_is_found() {
        let mut taken = Taken::default();
        for place in (0..1000).filter(|place| ![130, 131, 700].contains(place)) {
            taken.put(place, true);
        }
        let first = |places| taken.first(places);
        assert_eq!(first(0..KNOWN), Some(130));
        assert_eq!(first(131..KNOWN), Some(131));
        assert_eq!(first(132..KNOWN), Some(700));
        assert_eq!(first(701..KNOWN), Some(1000));
        assert_eq!(first(132..700), None);
        assert_eq!(first(701..1000), None);
    }
}
