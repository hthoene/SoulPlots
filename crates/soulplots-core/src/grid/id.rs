//! Numbers of plots, and the parts of their cells.

use std::fmt;

/// The furthest a block can be from the middle of a world, rounded up. No id is larger.
pub(super) const EDGE: i32 = 30_000_000;

/// The two numbers of a plot in its area, written `X;Z`. The lowest one is that with the lowest X,
/// among equal ones that with the lowest Z.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlotId {
    /// Grows to the east.
    pub x: i32,
    /// Grows to the south.
    pub z: i32,
}

/// One of the four neighbours of a plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// Lower z.
    North,
    /// Higher x.
    East,
    /// Higher z.
    South,
    /// Lower x.
    West,
}

/// Part of a cell, seen from its plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// The plot itself.
    Plot,
    /// The road between it and this neighbour.
    Side(Side),
    /// The crossing between this neighbour and the next one clockwise: `Corner(North)` is in the
    /// north-east.
    Corner(Side),
}

/// Some of the four sides, such as those a plot is joined at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Sides(u8);

/// Which parts of the road in its cell belong to a merged plot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Joins(pub(crate) u8);

impl PlotId {
    /// The plot with these numbers.
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    /// Reads `X;Z`. `None` as well for numbers no world has room for.
    pub fn parse(text: &str) -> Option<Self> {
        let (x, z) = text.split_once(';')?;
        let number = |text: &str| {
            let number: i32 = text.trim().parse().ok()?;
            (-EDGE..=EDGE).contains(&number).then_some(number)
        };
        Some(Self::new(number(x)?, number(z)?))
    }

    /// The neighbour at a side.
    #[must_use]
    pub const fn next(self, side: Side) -> Self {
        let [x, z] = side.step();
        Self::new(self.x.saturating_add(x), self.z.saturating_add(z))
    }
}

impl fmt::Display for PlotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{};{}", self.x, self.z)
    }
}

impl Side {
    /// All sides, clockwise.
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    /// The way there in x and z.
    pub const fn step(self) -> [i32; 2] {
        match self {
            Self::North => [0, -1],
            Self::East => [1, 0],
            Self::South => [0, 1],
            Self::West => [-1, 0],
        }
    }

    /// The side across.
    #[must_use]
    pub const fn opposite(self) -> Self {
        self.clockwise().clockwise()
    }

    /// The next side clockwise.
    #[must_use]
    pub const fn clockwise(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }
}

impl Sides {
    /// No side.
    pub const NONE: Self = Self(0);

    /// These sides.
    pub fn of(sides: &[Side]) -> Self {
        sides.iter().fold(Self::NONE, |all, &side| all.with(side))
    }

    /// The same with one more side.
    #[must_use]
    pub const fn with(self, side: Side) -> Self {
        Self(self.0 | 1 << side as u8)
    }

    /// Whether this side is among them.
    pub const fn has(self, side: Side) -> bool {
        self.0 >> side as u8 & 1 == 1
    }

    /// Whether there is none.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The sides, clockwise from the north.
    pub fn iter(self) -> impl Iterator<Item = Side> {
        Side::ALL.into_iter().filter(move |&side| self.has(side))
    }
}

impl Joins {
    /// The same with one more part.
    #[must_use]
    pub(crate) const fn with(self, part: Part) -> Self {
        Self(self.0 | Self::bit(part))
    }

    /// Whether this part belongs to the plot. The plot itself always does.
    #[inline]
    pub const fn has(self, part: Part) -> bool {
        matches!(part, Part::Plot) || self.0 & Self::bit(part) != 0
    }

    #[inline]
    const fn bit(part: Part) -> u8 {
        match part {
            Part::Plot => 0,
            Part::Side(side) => 1 << side as u8,
            Part::Corner(side) => 16 << side as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_read_as_it_is_written() {
        for id in [PlotId::new(3, -2), PlotId::new(-EDGE, EDGE)] {
            assert_eq!(PlotId::parse(&id.to_string()), Some(id));
        }
        for wrong in ["", "3", "3;", "3,2", "3;2;1", "30000001;0", "a;b"] {
            assert_eq!(PlotId::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_side_leads_back_across() {
        let id = PlotId::new(4, 7);
        for side in Side::ALL {
            assert_eq!(id.next(side).next(side.opposite()), id);
        }
        let some = Sides::of(&[Side::West, Side::East]);
        assert_eq!(some.iter().collect::<Vec<_>>(), [Side::East, Side::West]);
    }
}
