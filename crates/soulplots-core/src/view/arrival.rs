//! Where somebody arrives at a plot.

use std::fmt;

/// Where visitors arrive at plots without a home of their own: the settings `home.default` and, for
/// strangers, `home.nonmembers` of an area. [`fmt::Display`] writes it as [`Arrival::parse`] reads
/// it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arrival {
    /// `side`: on the road in front of the plot.
    #[default]
    Side,
    /// `center`: in the middle, on the highest block.
    Middle,
    /// `x,z` or `x,y,z`: x and z from the first block of the base plot, y of the world. Without y it
    /// is the highest block.
    At {
        /// To the east.
        x: i32,
        /// The height.
        y: Option<i32>,
        /// To the south.
        z: i32,
    },
}

impl Arrival {
    /// Reads a setting; `None` if it is none of these.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let is = |name: &str| text.eq_ignore_ascii_case(name);
        if is("side") {
            return Some(Self::Side);
        }
        if is("center") || is("middle") {
            return Some(Self::Middle);
        }
        let numbers: Option<Vec<i32>> = text
            .split(',')
            .map(|part| part.trim().parse().ok())
            .collect();
        match *numbers?.as_slice() {
            [x, z] => Some(Self::At { x, y: None, z }),
            [x, y, z] => Some(Self::At { x, y: Some(y), z }),
            _ => None,
        }
    }
}

impl fmt::Display for Arrival {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Side => f.write_str("side"),
            Self::Middle => f.write_str("center"),
            Self::At { x, y: None, z } => write!(f, "{x},{z}"),
            Self::At { x, y: Some(y), z } => write!(f, "{x},{y},{z}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_as_it_is_written() {
        for (text, written) in [
            ("Side", "side"),
            ("middle", "center"),
            ("5, 6", "5,6"),
            ("-1,70,3", "-1,70,3"),
        ] {
            let arrival = Arrival::parse(text).unwrap();
            assert_eq!(arrival.to_string(), written);
            assert_eq!(Arrival::parse(written), Some(arrival));
        }
        for wrong in ["", "5", "1,2,3,4", "a,b", "1.5,2"] {
            assert_eq!(Arrival::parse(wrong), None, "{wrong}");
        }
    }
}
