//! Areas and plots with everything they have, one by one and in lists.

use std::collections::BTreeMap;
use std::fmt::{self, Display};

use soulkit_api::sdk::calls::Data;
use soulkit_api::sdk::{Ctx, Uuid};
use soulkit_api::{
    Fault, Form, Function, Page, Unknown, Value, Version, Versions, Wrong, record, words,
};

use crate::SOULPLOTS;

/// Somebody in a list of a plot. As text a UUID, or `*` for everybody.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Who {
    /// A player.
    Player(Uuid),
    /// Everybody.
    Everybody,
    /// A kind this version does not know, as it was sent. Only in answers.
    Other(String),
}

impl PartialEq for Who {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Player(one), Self::Player(two)) => one.to_u128() == two.to_u128(),
            (Self::Everybody, Self::Everybody) => true,
            (Self::Other(one), Self::Other(two)) => one == two,
            _ => false,
        }
    }
}

impl From<Uuid> for Who {
    fn from(player: Uuid) -> Self {
        Self::Player(player)
    }
}

impl Display for Who {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Player(uuid) => {
                let hex = format!("{:032x}", uuid.to_u128());
                let [a, b, c, d, e] = [0..8, 8..12, 12..16, 16..20, 20..32].map(|part| &hex[part]);
                write!(f, "{a}-{b}-{c}-{d}-{e}")
            }
            Self::Everybody => f.write_str("*"),
            Self::Other(text) => f.write_str(text),
        }
    }
}

impl Value for Who {
    fn form() -> Form {
        Form::new("a UUID as text, or `*` for everybody")
    }

    fn into_data(self) -> Data {
        Data::Text(self.to_string())
    }

    fn read(data: &Data, unknown: Unknown) -> Result<Self, Wrong> {
        let text = String::read(data, unknown)?;
        if text == "*" {
            return Ok(Self::Everybody);
        }
        match Uuid::read(data, unknown) {
            Ok(uuid) => Ok(Self::Player(uuid)),
            Err(_) if unknown == Unknown::Skipped => Ok(Self::Other(text)),
            Err(_) => Err(Wrong::new("it is neither a UUID nor *")),
        }
    }

    fn size(&self) -> usize {
        5 + match self {
            Self::Player(_) => 36,
            Self::Everybody => 1,
            Self::Other(text) => text.len(),
        }
    }
}

words! {
    /// What an area is in its world.
    pub enum Kind {
        /// All of it.
        Normal = "normal",
        /// All of it, with a landscape.
        Augmented = "augmented",
        /// Some plots in it.
        Partial = "partial",
        /// One plot in it, with the ground that was there.
        Single = "single",
    }
}

record! {
    /// The heights of the ground in an area, each layer included.
    #[non_exhaustive]
    pub struct Heights {
        /// The lowest layer that is not bedrock.
        lowest: i32,
        /// The floor of the plots.
        floor: i32,
        /// The highest layer of the wall without its top.
        wall: i32,
        /// The lowest layer where players may build.
        build_from: i32,
        /// The highest layer where players may build.
        build_to: i32,
    }
}

impl Heights {
    /// The ground, from the lowest layer to that of the wall, and where players may build.
    pub const fn new([lowest, floor, wall]: [i32; 3], [build_from, build_to]: [i32; 2]) -> Self {
        Self {
            lowest,
            floor,
            wall,
            build_from,
            build_to,
        }
    }
}

record! {
    /// An area with plots.
    #[non_exhaustive]
    pub struct Area {
        /// Its name: that of its world, or `world:name` for one of several there.
        area: String,
        /// The name of its world.
        world: String,
        /// The id of the world, `minecraft:overworld`, which other functions take. Missing as long as
        /// the world is not loaded.
        world_id: Option<String>,
        /// What it is in its world.
        kind: Kind,
        /// Blocks of a plot in x.
        size_x: u32,
        /// Blocks of a plot in z.
        size_z: u32,
        /// Blocks of the road between two plots, walls included.
        road: u32,
        /// The plot with the lowest numbers there can be.
        first: String,
        /// The plot with the highest numbers there can be.
        last: String,
        /// How many plots have an owner. A merged one counts once.
        plots: u32,
        /// Heights of its ground. Missing if they are not known.
        heights: Option<Heights>,
        /// Whether its plots are known. As long as they are not, everything is refused there.
        open: bool,
    }
}

impl Area {
    /// An area without plots, open and without what need not be known.
    pub fn new(
        (area, world): (impl Into<String>, impl Into<String>),
        kind: Kind,
        ([size_x, size_z], road): ([u32; 2], u32),
        [first, last]: [String; 2],
    ) -> Self {
        Self {
            area: area.into(),
            world: world.into(),
            world_id: None,
            kind,
            size_x,
            size_z,
            road,
            first,
            last,
            plots: 0,
            heights: None,
            open: true,
        }
    }
}

record! {
    /// The areas.
    #[non_exhaustive]
    pub struct Areas {
        /// All of them.
        areas: Vec<Area>,
    }
}

impl Areas {
    /// These.
    pub const fn new(areas: Vec<Area>) -> Self {
        Self { areas }
    }
}

record! {
    /// The blocks of a part of a plot, from the lowest to the highest one of the world. The former road
    /// between two parts belongs to the plot as well, but to no box.
    pub struct Ground {
        /// The lowest x.
        min_x: i32,
        /// The lowest z.
        min_z: i32,
        /// The highest x.
        max_x: i32,
        /// The highest z.
        max_z: i32,
    }
}

record! {
    /// Where one arrives at a plot.
    pub struct Home {
        /// x, counted from the lowest block of the plot whose id the merged plot has.
        x: f64,
        /// The height in the world.
        y: f64,
        /// z, counted like x.
        z: f64,
        /// The direction one looks, in degrees.
        yaw: f64,
        /// How far down one looks, in degrees.
        pitch: f64,
    }
}

record! {
    /// A plot.
    #[non_exhaustive]
    pub struct Plot {
        /// The name of its area.
        area: String,
        /// The name of its world.
        world: String,
        /// Its id, `3;-2`; the lowest one of a merged plot.
        plot: String,
        /// The ids of all its parts. One that is not merged has only itself.
        plots: Vec<String> = Vec::new(),
        /// The blocks of each part, in the same order. The event does not say them.
        boxes: Vec<Ground>,
        /// Whether it belongs to somebody, or to the server. If not, it has nothing of what follows.
        owned: bool,
        /// Its owners. A plot of the server has none.
        owners: Vec<Uuid>,
        /// Who can always build.
        trusted: Vec<Who> = Vec::new(),
        /// Who can build while an owner is in the game.
        added: Vec<Who> = Vec::new(),
        /// Who has to stay outside.
        denied: Vec<Who> = Vec::new(),
        /// When it was claimed, in milliseconds since 1970.
        claimed: Option<i64>,
        /// Its name.
        alias: Option<String>,
        /// Where one arrives, if somebody has chosen a place. The event does not say yaw and pitch.
        home: Option<Home>,
        /// How many ratings it has.
        ratings: u32 = 0,
        /// The flags set on the plot itself: each by its name, with its value as players type it. What
        /// they come to with the area says `flags.at`.
        flags: BTreeMap<String, String> = BTreeMap::new(),
        /// Only in answers, if they were asked for: the versions of `owners`, `trusted`, `added`,
        /// `denied`, `alias` and `home`, of each flag that is set, `flags.pvp`, and of `flags`, which
        /// stands for all flags together. What is not in it is not there: its version is `none`.
        versions: Versions = Versions::new(),
    }
}

impl Plot {
    /// A plot nobody owns.
    pub fn new(area: impl Into<String>, world: impl Into<String>, plot: impl Into<String>) -> Self {
        Self {
            area: area.into(),
            world: world.into(),
            plot: plot.into(),
            plots: Vec::new(),
            boxes: Vec::new(),
            owned: false,
            owners: Vec::new(),
            trusted: Vec::new(),
            added: Vec::new(),
            denied: Vec::new(),
            claimed: None,
            alias: None,
            home: None,
            ratings: 0,
            flags: BTreeMap::new(),
            versions: Versions::new(),
        }
    }

    /// The version of one of its values, `flags.pvp`, if versions were asked for.
    pub fn version(&self, field: &str) -> Version {
        let version = self.versions.get(field).cloned();
        version.unwrap_or_else(Version::none)
    }

    /// Whether this player is one of its owners.
    pub fn is_owner(&self, player: Uuid) -> bool {
        let mut owners = self.owners.iter();
        owners.any(|owner| owner.to_u128() == player.to_u128())
    }
}

record! {
    /// Which plot is meant.
    pub struct Which {
        /// The name of the area, or that of its world if there is no other area.
        area: String,
        /// The id of the plot or of any part of it.
        plot: String,
        /// Whether the answer has the versions of its values.
        versions: bool = false,
    }
}

impl Which {
    /// The plot with this id.
    pub fn of(area: impl Into<String>, plot: impl Into<String>) -> Self {
        Self {
            area: area.into(),
            plot: plot.into(),
            versions: false,
        }
    }

    /// With the versions of its values.
    #[must_use]
    pub fn with_versions(self) -> Self {
        Self {
            versions: true,
            ..self
        }
    }
}

words! {
    /// A part of what is told of a plot.
    pub enum Part {
        /// `plots` and `boxes`.
        Ground = "ground",
        /// `owners`.
        Owners = "owners",
        /// `trusted`, `added` and `denied`.
        Members = "members",
        /// `flags`.
        Flags = "flags",
        /// `claimed`, `alias`, `home` and `ratings`.
        Rest = "rest",
    }
}

record! {
    /// Which plots to list, of those that somebody owns. [`List::all`] means all of them. Several
    /// conditions hold together.
    pub struct List {
        /// Only those of this area.
        area: Option<String>,
        /// Only those this player owns or owns a part of.
        owner: Option<Uuid>,
        /// Only those this player is trusted on or added to by name.
        member: Option<Uuid>,
        /// Where to go on: `next` of the part before. It counts until the plots are read again.
        after: Option<String>,
        /// How many at most, up to 1000. There can be fewer although others follow.
        count: u32 = 100,
        /// Only these parts of each plot, besides its place, which saves time. What is left out looks as
        /// if the plot had none. Missing: everything.
        only: Option<Vec<Part>>,
        /// Whether each plot has the versions of these parts.
        versions: bool = false,
    }
}

impl List {
    /// All plots of all areas.
    pub const fn all() -> Self {
        Self {
            area: None,
            owner: None,
            member: None,
            after: None,
            count: 100,
            only: None,
            versions: false,
        }
    }
}

record! {
    /// A player in an area.
    pub struct Limited {
        /// Who. They have to be in the game.
        player: Uuid,
        /// The name of the area.
        area: String,
    }
}

record! {
    /// How many plots a player has and may have.
    #[non_exhaustive]
    pub struct Limit {
        /// How many count for them, in this area or in all of them, as the settings say. Each part of a
        /// merged plot counts.
        has: u32,
        /// How many they may have. Missing without a limit.
        most: Option<u32>,
        /// How many they can claim beyond that, because somebody has granted them.
        grants: u32,
    }
}

impl Limit {
    /// These numbers.
    pub const fn new(has: u32, most: Option<u32>, grants: u32) -> Self {
        Self { has, most, grants }
    }

    /// How many more they can claim; `None` without a limit. A price can still keep them from it.
    pub fn left(&self) -> Option<u32> {
        let left = self.most?.saturating_sub(self.has);
        Some(left.saturating_add(self.grants))
    }
}

/// All areas; [`areas`] asks for them.
pub const AREAS: Function<(), Areas> =
    Function::restricted("areas.list", "All areas, with their sizes and heights.");

/// One plot; [`plot`] asks for it.
pub const GET: Function<Which, Plot> = Function::restricted(
    "plot.get",
    "A plot with everything it has, also one without an owner. `not-found` if the area has none with \
     this id.",
);

/// A part of the plots; [`plots`] asks for all parts.
pub const LIST: Function<List, Page<Plot>> = Function::restricted(
    "plots.list",
    "The plots that have an owner, in parts, the longest known first. One that is there all the time \
     comes in some part, whatever is claimed or given up meanwhile; one that is merged or taken \
     apart can come twice.",
);

/// How many plots somebody may have; [`limit`] asks for it.
pub const LIMIT: Function<Limited, Limit> = Function::restricted(
    "player.limit",
    "How many plots a player has and may have. `offline` if they are not in the game, because the \
     server knows permissions of nobody else.",
);

/// All areas.
pub fn areas(ctx: &Ctx<'_>) -> Result<Vec<Area>, Fault> {
    Ok(SOULPLOTS.call(ctx, &AREAS, ())?.areas)
}

/// The plot with this id, whether somebody owns it or not.
pub fn plot(ctx: &Ctx<'_>, area: &str, plot: &str) -> Result<Plot, Fault> {
    SOULPLOTS.call(ctx, &GET, Which::of(area, plot))
}

/// All plots a list asks for, one part after another.
pub fn plots(ctx: &Ctx<'_>, list: &List) -> Result<Vec<Plot>, Fault> {
    Page::all(|after| {
        let after = after.or_else(|| list.after.clone());
        let list = list.clone();
        SOULPLOTS.call(ctx, &LIST, List { after, ..list })
    })
}

/// How many plots a player has and may have in an area.
pub fn limit(ctx: &Ctx<'_>, player: Uuid, area: &str) -> Result<Limit, Fault> {
    let area = area.to_owned();
    SOULPLOTS.call(ctx, &LIMIT, Limited { player, area })
}
