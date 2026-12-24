//! What is at a place: which plot, and what flags come to.

use std::collections::BTreeMap;

use soulkit_api::sdk::{BlockPos, Ctx};
use soulkit_api::{Fault, Function, record, words};

use crate::SOULPLOTS;

/// How many places one call can ask about.
pub const MOST_PLACES: usize = 1000;

record! {
    /// One place, or many of them in the same world: either `at` or `places`. Heights do not matter.
    pub struct At {
        /// The id of the world, `minecraft:overworld`.
        world: String,
        /// One block.
        at: Option<BlockPos>,
        /// Up to 1000 blocks.
        places: Option<Vec<BlockPos>>,
    }
}

words! {
    /// What a block of an area belongs to.
    pub enum On {
        /// A plot, whether somebody owns it or not. The former road inside of a merged one is part of it.
        Plot = "plot",
        /// The road, with walls and crossings.
        Road = "road",
    }
}

record! {
    /// A place in an area.
    #[non_exhaustive]
    pub struct Place {
        /// The name of the area.
        area: String,
        /// What is there.
        on: On,
        /// The id of the plot, `3;-2`; the same one everywhere in a merged plot. Missing on the road.
        plot: Option<String>,
        /// Whether the plot belongs to somebody, or to the server.
        owned: bool,
    }
}

impl Place {
    /// On the road of an area.
    pub const fn road(area: String) -> Self {
        Self {
            area,
            on: On::Road,
            plot: None,
            owned: false,
        }
    }

    /// In a plot.
    pub const fn plot(area: String, plot: String, owned: bool) -> Self {
        Self {
            area,
            on: On::Plot,
            plot: Some(plot),
            owned,
        }
    }
}

record! {
    /// What is at places.
    #[non_exhaustive]
    pub struct Places {
        /// With `at`: what is there. Missing outside of all areas.
        place: Option<Place>,
        /// With `places`: the same for each of the blocks, `null` outside of all areas.
        places: Option<Vec<Option<Place>>>,
    }
}

impl Places {
    /// At one block.
    pub const fn at(place: Option<Place>) -> Self {
        Self {
            place,
            places: None,
        }
    }

    /// At each of many blocks.
    pub const fn of_places(places: Vec<Option<Place>>) -> Self {
        Self {
            place: None,
            places: Some(places),
        }
    }
}

record! {
    /// Flags of a place or of a plot: either `world` and `at`, or `area` and `plot`.
    pub struct Flags {
        /// The names of the flags, such as `pvp`.
        flags: Vec<String>,
        /// The id of the world.
        world: Option<String>,
        /// One block.
        at: Option<BlockPos>,
        /// The name of the area.
        area: Option<String>,
        /// The id of the plot. It need not have an owner.
        plot: Option<String>,
    }
}

record! {
    /// What flags come to.
    #[non_exhaustive]
    pub struct Values {
        /// Each flag by its name, with its value as players type it: that of the plot, or else that of
        /// the area, or else the default of the flag. `null` if there is none of them, and everywhere
        /// outside of all areas. On roads the settings of the area for roads count.
        flags: BTreeMap<String, Option<String>>,
    }
}

impl Values {
    /// These.
    pub const fn new(flags: BTreeMap<String, Option<String>>) -> Self {
        Self { flags }
    }
}

/// What is at a place; [`plot_at`] asks for it.
pub const PLOTS_AT: Function<At, Places> =
    Function::open("plots.at", "Which plot a block belongs to.");

/// What flags come to; [`flag_at`] and [`flag_of`] ask for one.
pub const FLAGS_AT: Function<Flags, Values> = Function::open(
    "flags.at",
    "What flags come to at a place or on a plot. `not-found` if there is no such flag.",
);

/// What is at a block; `None` outside of all areas.
pub fn plot_at(ctx: &Ctx<'_>, world: &str, at: BlockPos) -> Result<Option<Place>, Fault> {
    let request = At {
        world: world.to_owned(),
        at: Some(at),
        places: None,
    };
    Ok(SOULPLOTS.call(ctx, &PLOTS_AT, request)?.place)
}

/// What a flag comes to at a block.
pub fn flag_at(
    ctx: &Ctx<'_>,
    flag: &str,
    world: &str,
    at: BlockPos,
) -> Result<Option<String>, Fault> {
    let request = Flags {
        flags: vec![flag.to_owned()],
        world: Some(world.to_owned()),
        at: Some(at),
        area: None,
        plot: None,
    };
    one(ctx, request)
}

/// What a flag comes to on a plot.
pub fn flag_of(ctx: &Ctx<'_>, flag: &str, area: &str, plot: &str) -> Result<Option<String>, Fault> {
    let request = Flags {
        flags: vec![flag.to_owned()],
        world: None,
        at: None,
        area: Some(area.to_owned()),
        plot: Some(plot.to_owned()),
    };
    one(ctx, request)
}

fn one(ctx: &Ctx<'_>, request: Flags) -> Result<Option<String>, Fault> {
    let values = SOULPLOTS.call(ctx, &FLAGS_AT, request)?;
    Ok(values.flags.into_values().next().flatten())
}
