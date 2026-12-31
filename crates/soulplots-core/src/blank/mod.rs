//! What untouched ground looks like: the one answer to "which block belongs here if nobody has
//! built?". The generator, clearing, unlinking and backups ask it, so they always agree.
//!
//! | File | For |
//! |---|---|
//! | `bucket` | the texts that name blocks, such as `stone:50,andesite:30` |
//! | `ground` | [`Blank`]: the ground of an area, for sections of the engine and for new chunks |
//! | `chunk` | what a chunk consists of when it is made |
//! | `design` | [`Designs`]: schematics of roads and plots over it |
//! | `repeated` | [`Blank::describe`]: the same for a world the server makes without the plugin |
//!
//! Everything depends only on the settings, the area's name and the place, never on the order in
//! which it is asked. Schematics are laid over the settings' blocks inside of it, so nobody else
//! has to know about them.
//!
//! | Whoever | asks |
//! |---|---|
//! | makes a chunk | [`Blank::write`], then [`Blank::contents`] and [`Blank::beings`] |
//! | puts back what was there | [`Blank::fill`] |
//! | builds a wall anew | [`Blank::fill_wall`], [`Blank::fill_top`] |
//! | puts roads and plots into a natural chunk | [`Blank::settle`] |
//! | changes which plots are joined | [`Blank::fill_as`]: a road between joined plots is [`Cover::Plot`] |

mod bucket;
mod chunk;
mod design;
#[cfg(test)]
mod design_tests;
mod ground;
mod repeated;
#[cfg(test)]
mod repeated_tests;

use soulkit::files::Problem;
use soulkit::message::Message;

pub(crate) use bucket::parse as parse_blocks;
pub(crate) use design::is_from_design;
pub use design::{BEING, Base, Designs, Misfit};
#[cfg(test)]
pub(crate) use design_tests::clip;
#[cfg(test)]
pub(crate) use ground::tests::{tables, tables_of};
pub use ground::{Blank, Cover, Levels, ores};
pub(crate) use ground::{columns, layers};
pub use repeated::{Mixing, Unrepeatable};

use crate::grid::{GridError, MAX_SIZE};
use crate::settings::Areas;

/// Why settings describe no ground on this server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlankError {
    /// There is no such grid.
    Grid(GridError),
    /// The server does not know these blocks, or they are written wrongly.
    Blocks {
        /// The setting.
        key: &'static str,
        /// Its value from the mistake on.
        from: String,
    },
    /// The server has no such biome.
    Biome(String),
    /// A height does not fit the lowest and the highest layer.
    Height {
        /// The setting.
        key: &'static str,
        /// The lowest value possible.
        min: i32,
        /// The highest value possible.
        max: i32,
    },
}

impl BlankError {
    /// The mistake as the log shows it, for the area with this name.
    pub fn problem(&self, area: &str) -> Problem {
        let (key, what) = self.about();
        Areas::problem(area, Some(key), what)
    }

    /// The setting that is wrong, and what is wrong with it.
    pub fn about(&self) -> (&'static str, Message) {
        let whole = |min: i64, max: i64| Message::new("common.config.not-whole").arg(min).arg(max);
        match self {
            Self::Grid(GridError::Road) => ("road.width", whole(0, MAX_SIZE.into())),
            Self::Grid(_) => ("plot.size", whole(1, MAX_SIZE.into())),
            Self::Blocks { key, from } => {
                let what = Message::new("setup.not-blocks").arg(from.clone());
                (*key, what)
            }
            Self::Biome(name) => {
                let what = Message::new("setup.no-biome").arg(name.clone());
                ("plot.biome", what)
            }
            Self::Height { key, min, max } => (*key, whole((*min).into(), (*max).into())),
        }
    }
}
