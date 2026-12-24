//! The order in which free plots are given away: in rings around 0;0, each from the south towards
//! the west.

use std::ops::Range;

use super::{Limits, PlotId};

/// The number of the first plot of a ring. A ring from 1 on has eight times its number of plots.
const fn start(ring: i64) -> i64 {
    if ring == 0 {
        0
    } else {
        (2 * ring - 1) * (2 * ring - 1)
    }
}

/// The place of a plot in the order, beginning with 0.
#[allow(clippy::cast_sign_loss, reason = "never below 0")]
pub fn number(id: PlotId) -> u64 {
    let (x, z) = (i64::from(id.x), i64::from(id.z));
    let ring = x.abs().max(z.abs());
    let along = match () {
        () if ring == 0 => 0,
        () if z == ring && x < ring => ring - 1 - x,
        () if x == -ring => 3 * ring - 1 - z,
        () if z == -ring => 5 * ring - 1 + x,
        () => 7 * ring - 1 + z,
    };
    (start(ring) + along) as u64
}

/// The plot at a place in the order. Far beyond any world it stays at the last one.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "cut to what an id can be"
)]
pub fn nth(number: u64) -> PlotId {
    let number = number.min(1 << 56) as i64;
    let ring = (number.isqrt() + 1) / 2;
    let along = number - start(ring);
    let (x, z) = match along {
        _ if ring == 0 => (0, 0),
        n if n < 2 * ring => (ring - 1 - n, ring),
        n if n < 4 * ring => (-ring, 3 * ring - 1 - n),
        n if n < 6 * ring => (n - 5 * ring + 1, -ring),
        n => (ring, n - 7 * ring + 1),
    };
    PlotId::new(x as i32, z as i32)
}

/// The places in the order that belong to ids within limits, as ranges in their order.
#[allow(clippy::cast_sign_loss, reason = "never below 0")]
pub(crate) fn runs(limits: Limits) -> impl Iterator<Item = Range<u64>> {
    let wide = |n: i32| i64::from(n);
    let (low, high) = (
        [wide(limits.min.x), wide(limits.min.z)],
        [wide(limits.max.x), wide(limits.max.z)],
    );
    let nearest = |axis: usize| low[axis].max(-high[axis]).max(0);
    let furthest = |axis: usize| high[axis].abs().max(low[axis].abs());
    let rings = nearest(0).max(nearest(1))..=furthest(0).max(furthest(1));
    rings.flat_map(move |ring| {
        // Each side of a ring: the axis along it, the other one's value, the first and last value
        // along it, and the numbers of the plots there.
        let sides = [
            (0, ring, -ring, ring - 1, ring - 1, -1),
            (1, -ring, -ring, ring - 1, 3 * ring - 1, -1),
            (0, -ring, 1 - ring, ring, 5 * ring - 1, 1),
            (1, ring, 1 - ring, ring, 7 * ring - 1, 1),
        ];
        let count = if ring == 0 { 0 } else { 4 };
        let run = move |(axis, across, from, to, base, step): (usize, i64, i64, i64, i64, i64)| {
            let other = 1 - axis;
            let (from, to) = (from.max(low[axis]), to.min(high[axis]));
            let is_in = low[other] <= across && across <= high[other] && from <= to;
            let (first, last) = if step < 0 { (to, from) } else { (from, to) };
            let at = |n: i64| (start(ring) + base + step * n) as u64;
            is_in.then(|| at(first)..at(last) + 1)
        };
        let middle = (ring == 0).then_some(0..1);
        middle
            .into_iter()
            .chain(sides.into_iter().take(count).filter_map(run))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_plots_come_in_the_observed_order() {
        let first = [
            (0, 0),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (1, 2),
            (0, 2),
        ];
        for (place, (x, z)) in (0..).zip(first) {
            assert_eq!(nth(place), PlotId::new(x, z));
        }
        for place in (0..5000).chain([1 << 40, (1 << 40) + 12345]) {
            assert_eq!(number(nth(place)), place);
        }
    }

    #[test]
    fn limits_leave_out_everything_else_and_keep_the_order() {
        for [x0, z0, x1, z1] in [
            [-2, -2, 2, 2],
            [1, 1, 4, 3],
            [-5, 2, -3, 9],
            [0, 0, 0, 0],
            [-1, -7, 6, -4],
        ] {
            let limits = Limits {
                min: PlotId::new(x0, z0),
                max: PlotId::new(x1, z1),
            };
            let all: Vec<u64> = (0..1000).filter(|&n| limits.has(nth(n))).collect();
            let found: Vec<u64> = runs(limits).flatten().collect();
            assert_eq!(found, all);
        }
    }
}
