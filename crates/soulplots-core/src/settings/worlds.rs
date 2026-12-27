//! The areas of `worlds.toml`: what shapes their ground, and the rules that hold in them.

mod edit;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use soulkit::config::{
    self, Choice, Id, List, Named, Own, Rule, Section as _, Shape, Switch, Table, Text, Whole,
};
use soulkit::files::{self, Problem};
use soulkit::message::{Message, Tone};
use soulkit::settings;
use soulkit_protect::Origin;
use soulkit_protect::effect::GameMode;

use super::social::AreaEconomy;
use crate::flag::{Defaults, Flag, Flags, ForeignFlags, Reading, Unread, Value, Wrong};
use crate::grid::{Grid, GridError, Limits, MAX_SIZE, Plan, PlotId};
use crate::schematic::Name;
use crate::store::Planned;
use crate::view::{Arrival, Chat, OnClaim, Origins, Rules, Strict, Terrain};
pub use edit::{Edit, Stored, is_ground};

/// The name of the file.
const FILE: &str = "worlds.toml";
/// The table that holds a section for each area.
const AREAS: &str = "worlds";
/// The section of `config.toml` with what holds where an area says nothing.
const BASE: &str = "area-defaults";

/// Where the game can have blocks at all.
const HEIGHT: Whole<i32> = Whole(-2032, 2031);
/// Where somebody may build; above the highest block there is room for one more, as in the
/// original's default.
const BUILDING: Whole<i32> = Whole(-2032, 2032);
/// Where a grid can begin.
const OFFSET: Whole<i32> = Whole(-30_000_000, 30_000_000);
/// The game modes, or none.
const MODES: Choice<Option<GameMode>> = Choice(&[
    ("survival", Some(GameMode::Survival)),
    ("creative", Some(GameMode::Creative)),
    ("adventure", Some(GameMode::Adventure)),
    ("spectator", Some(GameMode::Spectator)),
    ("none", None),
]);
/// Flags of an area, more than there are.
const FLAGS: Table<FlagText> = Table(FlagText, 200);

/// What shapes the ground. A world that exists keeps these values, whatever the files say later.
const GROUND: [&str; 22] = [
    "generator.type",
    "generator.terrain",
    "generator.min",
    "generator.max",
    "plot.size",
    "plot.depth",
    "plot.height",
    "plot.filling",
    "plot.floor",
    "plot.bedrock",
    "plot.biome",
    "wall.filling",
    "wall.height",
    "wall.block",
    "wall.place_top_block",
    "road.block",
    "road.height",
    "road.width",
    "road.offset.x",
    "road.offset.z",
    "world.min_gen_height",
    "world.max_gen_height",
];
/// Those of [`GROUND`] that mean something only for areas inside of another world.
const LIMITS: [&str; 2] = ["generator.min", "generator.max"];
/// The one that means something only for a single plot.
const DEPTH: &str = "plot.depth";
/// All other settings and tables of an area. They can change at any time, and a mistake in one
/// does no harm to the ground. Any other key may be a mistyped one of the ground.
const RULES: [&str; 22] = [
    "generator.restore_terrain",
    "natural_mob_spawning",
    "mob_spawner_spawning",
    "misc_spawn_unowned",
    "new_world_starts_empty",
    "flags",
    "home",
    "event",
    "economy",
    "strict",
    "schematic",
    "plot.auto_merge",
    "plot.create_signs",
    "plot.sign_material",
    "wall.block_claimed",
    "road.flags",
    "world.min_height",
    "world.max_height",
    "world.gamemode",
    "world.border",
    "world.border_size",
    "chat",
];

settings! {
    /// What shapes the ground (plot, wall, road, and the heights of generation) cannot change any more
    /// once the world exists: new chunks would not fit the old ones. Therefore it is written into the
    /// section of each area when its world is made. Everything else can change at any time.
    #[underscores]
    pub struct AreaSettings {
        /// Whether animals and monsters appear by themselves.
        natural_mob_spawning: bool = false => Switch; mark(careful),
        /// Whether spawners make beings.
        mob_spawner_spawning: bool = false => Switch; mark(careful),
        /// Whether item frames, armour stands and the like can be put up on plots nobody owns.
        misc_spawn_unowned: bool = false => Switch; mark(normal),
        /// Whether another world that is loaded under a known name begins without plots, such as one that
        /// was deleted and made anew. Those of the old one are put aside then, and are back once it is;
        /// /plot takeback brings them back, too. Otherwise plots go by the name of the world.
        new_world_starts_empty: bool = false => Switch; mark(careful),
        /// Flags for all plots that do not say otherwise, such as { pvp = true, use = "stone_button" }.
        flags: BTreeMap<String, String> = BTreeMap::new() => FLAGS; mark(power),
        generator: Generation,
        plot: PlotGround,
        wall: WallGround,
        road: RoadGround,
        world: WorldGround,
        home: HomeSettings,
        chat: AreaChat,
        event: Events,
        economy: AreaEconomy,
        schematic: ClaimSettings,
        strict: StrictSettings,
    }
}

settings! {
    /// Where the area lies.
    #[underscores]
    pub struct Generation {
        /// "normal" for a world of its own, which has the name of the area. "augmented" for a whole world
        /// of the server's own generator, also with the name of the area: new chunks get what the terrain
        /// below says, and those that are there already stay as they are. "partial" for some plots in a
        /// world that is there already; such an area is called [worlds."world:name"]. "single" for one plot
        /// in such a world, which /plot area single makes; the ground it had is kept in a file.
        r#type: AreaKind = AreaKind::Normal => AreaKind::ALL; mark(careful),
        /// "none": the ground is what the settings below say. "ore": the same, with the ores the world
        /// has there below the floor of the plots. "road": plots have the landscape of the world, with
        /// the roads and walls of the settings through it. "all": all of it stays as the world has it, and
        /// the plots are only borders in it. Everything but "none" is only for "augmented" and "partial".
        terrain: Terrain = Terrain::None => TERRAIN; mark(careful),
        /// Only for the terrain "all": whether clearing and deleting a plot bring back the landscape as the
        /// generator of the world makes it. Otherwise what is there stays, since nobody knows whether the
        /// landscape was built by hand. Areas made with a command have this on. In the WASM build only
        /// with /wasm grant soulplots worldgen.areas.
        restore_terrain: bool = false => Switch; mark(careful),
        /// The lowest plot of a "partial" area.
        min: PlotId = PlotId::new(1, 1) => PlotRule; mark(careful),
        /// Its highest plot.
        max: PlotId = PlotId::new(1, 1) => PlotRule; mark(careful),
    }
}

settings! {
    /// Blocks are given as one, as several in equal parts ("stone,andesite"), or by weight
    /// ("stone:50,andesite:30"). Which one comes where depends only on the place. Chests, signs and
    /// other blocks with data stay without it in new chunks, so that a chest cannot be opened.
    #[underscores]
    pub struct PlotGround {
        /// Blocks along each side of a plot.
        size: u32 = 42 => Whole(1, MAX_SIZE); mark(careful) unit "blocks",
        /// Blocks along the sides from north to south, if there are not as many. 0: there are. Only for
        /// "single", whose north-west corner is road.offset.
        depth: u32 = 0 => Whole(0, MAX_SIZE); mark(careful) unit "blocks",
        /// The height of the floor.
        height: i32 = 62 => HEIGHT; mark(careful),
        /// The blocks below the floor.
        filling: String = "minecraft:stone".to_owned() => Text; mark(careful),
        /// The blocks of the floor.
        floor: String = "minecraft:grass_block".to_owned() => Text; mark(careful),
        /// Whether the lowest layer of the whole area is bedrock.
        bedrock: bool = true => Switch; mark(careful),
        /// The biome of the whole area.
        biome: String = "minecraft:forest".to_owned() => Text; mark(careful),
        /// Whether a plot is joined with those of the same owner beside it as soon as it is claimed, for
        /// economy.prices.merge and with at most as many as the player may join. If that is refused, the
        /// plot is claimed all the same.
        auto_merge: bool = false => Switch; mark(careful),
        /// Whether a sign at the corner of each claimed plot names its owner.
        create_signs: bool = true => Switch; mark(normal),
        /// The block of that sign, one that hangs on a wall.
        sign_material: String = "minecraft:oak_wall_sign".to_owned() => Id; mark(normal),
    }
}

settings! {
    /// The outermost line of the road around each plot.
    #[underscores]
    pub struct WallGround {
        /// The blocks from the bottom up to the height.
        filling: String = "minecraft:stone".to_owned() => Text; mark(careful),
        /// Up to where the wall is filled.
        height: i32 = 62 => HEIGHT; mark(careful),
        /// The blocks on top of it while nobody owns the plot.
        block: String = "minecraft:stone_slab".to_owned() => Text; mark(careful),
        /// The same as soon as somebody owns it.
        block_claimed: String = "minecraft:sandstone_slab".to_owned() => Text; mark(normal),
        /// Whether there is anything on top of it.
        place_top_block: bool = true => Switch; mark(careful),
    }
}

settings! {
    #[underscores]
    pub struct RoadGround {
        /// The blocks from the bottom up to the height.
        block: String = "minecraft:quartz_block".to_owned() => Text; mark(careful),
        /// The height of its surface.
        height: i32 = 62 => HEIGHT; mark(careful),
        /// Blocks from one plot to the next, walls included. 0: no roads and no walls.
        width: u32 = 7 => Whole(0, MAX_SIZE); mark(careful) unit "blocks",
        /// Flags for the roads. Without them nothing is permitted there.
        flags: BTreeMap<String, String> = BTreeMap::new() => FLAGS; mark(power),
        offset: RoadOffset,
    }
}

settings! {
    /// Where the grid begins, in blocks: 0, 0 is the outer corner of the road around plot 1;1.
    #[underscores]
    pub struct RoadOffset {
        /// To the east.
        x: i32 = 0 => OFFSET; mark(careful),
        /// To the south.
        z: i32 = 0 => OFFSET; mark(careful),
    }
}

settings! {
    #[underscores]
    pub struct WorldGround {
        /// The lowest layer that is generated.
        min_gen_height: i32 = -64 => HEIGHT; mark(careful),
        /// The highest layer that may be generated.
        max_gen_height: i32 = 319 => HEIGHT; mark(careful),
        /// The lowest layer where players may build.
        min_height: i32 = -63 => BUILDING; mark(careful),
        /// The highest layer where players may build.
        max_height: i32 = 320 => BUILDING; mark(careful),
        /// The game mode of everybody in the area: "survival", "creative", "adventure" or "spectator".
        /// Whoever leaves gets back the one they had. "none": everybody keeps their own. Not for
        /// players with the permission soulplots.gamemode.bypass.
        gamemode: Option<GameMode> = Some(GameMode::Creative) => MODES; mark(careful),
        /// Whether the world ends somewhere: it grows with the plots that are claimed. Players with the
        /// permission soulplots.admin.border.bypass can go further.
        border: bool = false => Switch; mark(careful),
        /// How many plots there are between the farthest one that has an owner and the end.
        border_size: u32 = 1 => Whole(0, 1_000_000); mark(careful) unit "plots",
    }
}

settings! {
    /// Plot chat: what somebody says is heard only in the same plot.
    #[underscores]
    pub struct AreaChat {
        /// Whether players can turn it on for themselves, with /plot toggle chat.
        enabled: bool = true => Switch; mark(normal),
        /// Whether it is on for everybody. Not for players with the permission
        /// soulplots.admin.chat.bypass.
        forced: bool = false => Switch; mark(careful),
    }
}

settings! {
    /// Where one arrives at a plot without a home of its own: "side" for the road in front of it,
    /// "center" for its middle, or a place such as "5,5" or "5,63,5". That is x and z from its corner in
    /// the north-west, and the height between them. Without a height it is the highest block.
    #[underscores]
    pub struct HomeSettings {
        /// For its owner and members.
        default: Arrival = Arrival::Side => ArrivalRule; mark(normal),
        /// For everybody else.
        nonmembers: Arrival = Arrival::Side => ArrivalRule; mark(normal),
    }
}

settings! {
    /// Schematics on new plots. They lie in the folder of schematics, and are given here by their names.
    #[underscores]
    pub struct ClaimSettings {
        /// Whether each plot gets a schematic when it is claimed. Not those of /plot auto 2,2, which are
        /// joined at once.
        on_claim: bool = false => Switch; mark(careful),
        /// That schematic.
        file: String = String::new() => Text; mark(careful),
        /// Whether players can choose one of those below with /plot claim <schematic>. Each needs the
        /// permission soulplots.claim.<schematic>.
        specify_on_claim: bool = false => Switch; mark(careful),
        /// The schematics to choose from.
        schematics: Vec<String> = Vec::new() => List(Text, 1000); mark(careful),
    }
}

settings! {
    #[underscores]
    pub struct Events {
        spawn: SpawnEvents,
    }
}

settings! {
    /// Which other beings may appear.
    #[underscores]
    pub struct SpawnEvents {
        /// From spawn eggs, also out of dispensers.
        egg: bool = false => Switch; mark(careful),
        /// By breeding.
        breeding: bool = false => Switch; mark(careful),
        /// Made by plugins.
        custom: bool = true => Switch; mark(careful),
    }
}

settings! {
    /// Switches that close gaps PlotSquared has as well.
    pub struct StrictSettings {
        /// Whether walking into a boat or minecart moves it only if one may use it (vehicle-use).
        pushing_vehicles: bool = false => Switch; mark(normal),
        /// Whether placing a chest beside one of another plot, and breaking one half of a double chest,
        /// are asked at the other half, too. Matters only without a road between the plots.
        double_chests: bool = false => Switch; mark(normal),
        /// Whether the smash of a mace pushes only those beside its target whom the player may hurt.
        mace_pushes: bool = false => Switch; mark(normal),
    }
}

settings! {
    /// The areas of SoulPlots, each with a world of the same name: [worlds.plotworld]. A section says
    /// only what differs from [area-defaults] in config.toml, where all settings are explained. If the
    /// world does not exist, it is made at the next start. An area inside of another world has
    /// generator.type = "partial" and is called [worlds."world:name"]. /plot setup and /plot area create
    /// write their areas here.
    struct File {
        worlds: Named<AreaSettings>,
    }
}

/// What an area is in its world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AreaKind {
    /// All of it. The world consists of plots without end.
    #[default]
    Normal,
    /// All of it, in a landscape the server itself generates.
    Augmented,
    /// Some plots in it.
    Partial,
    /// One plot in it, with the ground that was there.
    Single,
}

impl AreaKind {
    /// Those one can choose, with the original's number for each.
    pub const NAMES: Names<Self> = Names(&[
        ("normal", Self::Normal),
        ("augmented", Self::Augmented),
        ("partial", Self::Partial),
    ]);
    /// All of them. A single plot has a command of its own.
    pub const ALL: Names<Self> = Names(&[
        ("normal", Self::Normal),
        ("augmented", Self::Augmented),
        ("partial", Self::Partial),
        ("single", Self::Single),
    ]);
}

/// The original's names for the [`Terrain`] of an area, each at the place of its number.
pub const TERRAIN: Names<Terrain> = Names(&[
    ("none", Terrain::None),
    ("ore", Terrain::Ore),
    ("road", Terrain::Road),
    ("all", Terrain::All),
]);

/// Names the original has, with what they mean here. In a file it is a rule for them.
#[derive(Clone, Copy, Debug)]
pub struct Names<T: 'static>(&'static [(&'static str, T)]);

impl<T: Copy + PartialEq> Names<T> {
    /// Those that can be chosen.
    pub fn all(self) -> impl Iterator<Item = &'static str> {
        self.0.iter().map(|(name, _)| *name)
    }

    /// The name of a value.
    pub fn of(self, value: T) -> &'static str {
        let mut all = self.0.iter();
        let found = all.find(|(_, known)| *known == value);
        found.map_or("", |(name, _)| name)
    }

    /// Reads a name.
    pub fn parse(self, text: &str) -> Result<T, Message> {
        let mut all = self.0.iter();
        let found = all.find(|(name, _)| name.eq_ignore_ascii_case(text));
        if let Some((_, value)) = found {
            return Ok(*value);
        }
        let names: Vec<_> = self.all().map(|name| format!("\"{name}\"")).collect();
        Err(Message::new("common.not-in-list").arg(names.join(", ")))
    }

    /// The same, or the number older guides show.
    pub fn parse_numbered(self, text: &str) -> Result<T, Message> {
        let number = text.parse().ok().and_then(|at: usize| self.0.get(at));
        self.parse(number.map_or(text, |(name, _)| name))
    }
}

impl<T: Copy + PartialEq> Rule for Names<T> {
    type Value = T;

    fn read(&self, value: &config::Value<'_>) -> Result<T, Message> {
        self.parse(value.as_str().unwrap_or_default())
    }

    fn write(&self, value: &T) -> String {
        format!("\"{}\"", self.of(*value))
    }

    fn shape(&self) -> Shape {
        Shape::words(self.all())
    }
}

/// The rule for a [`PlotId`].
struct PlotRule;

impl Rule for PlotRule {
    type Value = PlotId;

    fn read(&self, value: &config::Value<'_>) -> Result<PlotId, Message> {
        let id = value.as_str().and_then(PlotId::parse);
        id.ok_or_else(|| Message::new("setup.not-plot"))
    }

    fn write(&self, id: &PlotId) -> String {
        format!("\"{id}\"")
    }
}

/// The rule for an [`Arrival`].
struct ArrivalRule;

impl Rule for ArrivalRule {
    type Value = Arrival;

    fn read(&self, value: &config::Value<'_>) -> Result<Arrival, Message> {
        let place = value.as_str().and_then(Arrival::parse);
        place.ok_or_else(|| Message::new("setup.not-place"))
    }

    fn write(&self, place: &Arrival) -> String {
        format!("\"{place}\"")
    }
}

/// The value of a flag. Switches and numbers can stand without quotes.
#[derive(Clone, Copy, Debug)]
pub struct FlagText;

impl Rule for FlagText {
    type Value = String;

    fn read(&self, value: &config::Value<'_>) -> Result<String, Message> {
        let switch = value.as_bool().map(|is_on| is_on.to_string());
        let whole = || value.as_whole().map(|number| number.to_string());
        let decimal = || value.as_decimal().map(|number| number.to_string());
        match switch.or_else(whole).or_else(decimal) {
            Some(text) => Ok(text),
            None => Text.read(value),
        }
    }

    fn write(&self, value: &String) -> String {
        Text.write(value)
    }

    fn shape(&self) -> Shape {
        Text.shape()
    }
}

impl AreaSettings {
    /// Whether it is some plots in a world that is there without it.
    pub fn is_partial(&self) -> bool {
        matches!(self.generator.r#type, AreaKind::Partial | AreaKind::Single)
    }

    /// Whether it is a whole world the server itself generates.
    pub fn is_augmented(&self) -> bool {
        self.generator.r#type == AreaKind::Augmented
    }

    /// Whether it is one plot whose ground was there before it.
    pub fn is_single(&self) -> bool {
        self.generator.r#type == AreaKind::Single
    }

    /// Whether the ground is the world's own.
    pub fn is_wild(&self) -> bool {
        !self.is_single() && self.generator.terrain == Terrain::All
    }

    /// Whether something of the landscape stays that the world has without the area.
    pub fn is_natural(&self) -> bool {
        !self.is_single() && self.generator.terrain != Terrain::None
    }

    /// The name of the world an area with this name lies in.
    pub fn world_of<'a>(&self, name: &'a str) -> &'a str {
        match name.rsplit_once(':') {
            Some((world, _)) if self.is_partial() => world,
            _ => name,
        }
    }

    /// The same with one setting as somebody has typed it, or what is wrong with that.
    pub fn with(&self, key: &str, typed: &str) -> Result<Self, Message> {
        let is_text = self.value(key).is_none_or(|value| value.starts_with('"'));
        let is_plain = typed.parse::<bool>().is_ok() || typed.parse::<i64>().is_ok();
        let value = if is_text || !is_plain {
            Text.write(&typed.to_owned())
        } else {
            typed.to_owned()
        };
        let (settings, problems) = Self::read_over(self, "", &format!("{key} = {value}"));
        match problems.into_iter().next() {
            Some(problem) => Err(problem.what),
            None => Ok(settings),
        }
    }

    /// A setting as somebody would type it.
    pub fn shown(&self, key: &str) -> String {
        let value = self.value(key).unwrap_or_default();
        value.trim_matches('"').to_owned()
    }

    /// A setting as TOML; `None` if there is none.
    fn value(&self, key: &str) -> Option<String> {
        self.parts("").into_iter().find_map(|part| {
            let entries = part.entries.iter();
            let mut entries = entries.filter(|entry| match key.rsplit_once('.') {
                Some((table, name)) => part.path == table && entry.name == name,
                None => part.path.is_empty() && entry.name == key,
            });
            entries.next().map(|entry| entry.value.clone())
        })
    }

    /// The blocks an area takes in its world; `None` for all of them, or if it has no plots.
    pub fn extent(&self) -> Option<Plan> {
        self.grid().ok().filter(|_| self.is_partial())?.extent()
    }

    /// These rules with the ground of another area.
    fn on_ground_of(&self, other: &Self) -> Self {
        Self {
            generator: Generation {
                restore_terrain: self.generator.restore_terrain,
                ..other.generator.clone()
            },
            plot: PlotGround {
                auto_merge: self.plot.auto_merge,
                create_signs: self.plot.create_signs,
                sign_material: self.plot.sign_material.clone(),
                ..other.plot.clone()
            },
            wall: WallGround {
                block_claimed: self.wall.block_claimed.clone(),
                ..other.wall.clone()
            },
            road: RoadGround {
                flags: self.road.flags.clone(),
                ..other.road.clone()
            },
            world: WorldGround {
                min_height: self.world.min_height,
                max_height: self.world.max_height,
                gamemode: self.world.gamemode,
                border: self.world.border,
                border_size: self.world.border_size,
                ..other.world.clone()
            },
            ..self.clone()
        }
    }

    /// Where the cells lie, or why there is no such grid.
    pub fn grid(&self) -> Result<Grid, GridError> {
        let Generation { min, max, .. } = self.generator;
        let RoadOffset { x, z } = self.road.offset;
        if self.is_single() {
            let PlotGround { size, depth, .. } = self.plot;
            let sides = [size, if depth == 0 { size } else { depth }];
            let only = PlotId::new(1, 1);
            let limits = Limits {
                min: only,
                max: only,
            };
            return Grid::of_sides([x, z], sides, 0, Some(limits));
        }
        let limits = self.is_partial().then_some(Limits { min, max });
        Grid::at([x, z], self.plot.size, self.road.width, limits)
    }

    /// The rules, ready for decisions, or what is wrong with which setting.
    fn rules(
        &self,
        common: Common,
        reading: &Reading<'_>,
    ) -> Result<Rules, Vec<(String, Message)>> {
        let mut wrong = Vec::new();
        let [flags, roads] = [("flags", &self.flags), ("road.flags", &self.road.flags)]
            .map(|(key, texts)| Defaults::new(flags(key, texts, reading, &mut wrong)));
        let world = &self.world;
        if world.min_height > world.max_height {
            let what = Message::new("common.config.not-whole");
            let what = what.arg(world.min_height).arg(BUILDING.1);
            wrong.push(("world.max_height".to_owned(), what));
        }
        let schematic = &self.schematic;
        let names = schematic.schematics.iter().map(|name| ("schematics", name));
        let names = names.chain([("file", &schematic.file)]);
        for (key, name) in names.filter(|(_, name)| !name.is_empty()) {
            if let Err(what) = Name::parse(name) {
                wrong.push((format!("schematic.{key}"), what));
            }
        }
        let spawn = &self.event.spawn;
        let origins = [
            (self.natural_mob_spawning, Origin::Nature),
            (self.mob_spawner_spawning, Origin::Spawner),
            (spawn.egg, Origin::Egg),
            (spawn.breeding, Origin::Breeding),
            (spawn.custom, Origin::Plugin),
        ];
        let origins = origins.iter().filter(|(is_on, _)| *is_on);
        let origins: Vec<_> = origins.map(|(_, origin)| *origin).collect();
        if wrong.is_empty() {
            Ok(Rules {
                flags,
                roads,
                heights: [world.min_height, world.max_height],
                terrain: if self.is_single() {
                    Terrain::Kept
                } else {
                    self.generator.terrain
                },
                restores_terrain: self.generator.restore_terrain,
                is_augmented: self.is_augmented(),
                floor: self.is_single().then_some(self.plot.height),
                bedrock: (self.plot.bedrock && !self.is_wild()).then_some(world.min_gen_height),
                done_restricts_building: common.done_restricts_building,
                origins: Origins::of(&origins),
                has_things_unowned: self.misc_spawn_unowned,
                game_mode: world.gamemode,
                border: world.border.then_some(world.border_size),
                chat: Chat {
                    is_enabled: self.chat.enabled,
                    is_forced: self.chat.forced,
                },
                strict: Strict {
                    pushing_vehicles: self.strict.pushing_vehicles,
                    double_chests: self.strict.double_chests,
                    mace_pushes: self.strict.mace_pushes,
                },
                home: self.home.default,
                guest_home: self.home.nonmembers,
                prices: self.economy.prices().map(Arc::new),
                joins_claimed: self.plot.auto_merge,
                new_world_starts_empty: self.new_world_starts_empty,
                schematic: Arc::new(OnClaim {
                    always: (schematic.on_claim && !schematic.file.is_empty())
                        .then(|| schematic.file.clone()),
                    choice: if schematic.specify_on_claim {
                        schematic.schematics.clone()
                    } else {
                        Vec::new()
                    },
                }),
            })
        } else {
            Err(wrong)
        }
    }
}

/// Settings of the whole server that are rules of every area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Common {
    /// `done.restrict-building`.
    pub done_restricts_building: bool,
}

fn flags(
    key: &str,
    texts: &BTreeMap<String, String>,
    reading: &Reading<'_>,
    wrong: &mut Vec<(String, Message)>,
) -> Flags {
    let mut flags = Flags::default();
    let mut unread = Vec::new();
    for (name, text) in texts {
        let mut refuse = |what| wrong.push((format!("{key}.{name}"), what));
        let Some(flag) = Flag::find(name) else {
            unread.push(Unread {
                name: name.as_str().into(),
                text: text.as_str().into(),
            });
            continue;
        };
        match Value::parse(flag.kind(), text, reading) {
            // The value is always of the flag's kind.
            Ok(value) => drop(flags.set(flag, value)),
            Err(why) => refuse(match why {
                Wrong::Form => Message::new("setup.no-value").arg(flag.name()),
                Wrong::TooMany => Message::new("setup.many-values").arg(flag.name()),
                Wrong::UnknownBlock(name) => Message::new("setup.no-block").arg(name.to_string()),
                Wrong::UnknownTag(name) => Message::new("setup.no-tag").arg(name.to_string()),
                Wrong::Everything => Message::new("setup.not-everything"),
            }),
        }
    }
    flags.set_unread(unread);
    flags
}

/// The areas of the file. One with a mistake is there but closed; if its ground is not known for
/// certain, its world is not even loaded: it would be generated wrongly, and for good.
#[derive(Clone, Debug)]
pub struct Areas {
    file: File,
    /// The text of the file, for the lines of mistakes.
    text: String,
    problems: Vec<Problem>,
    /// Those of `area-defaults`.
    base_problems: Vec<Problem>,
    /// Whether the file is TOML and all areas in it are known.
    is_whole: bool,
    /// Areas that had no certain ground at the start, so their worlds are not loaded.
    without_ground: BTreeSet<String>,
}

impl Areas {
    /// Reads the file in the plugin's folder, and writes an empty one if there is none. `base`
    /// holds where an area says nothing; `problems` are those of the file it is from. Touches
    /// files.
    pub fn load(folder: &Path, base: &AreaSettings, problems: &[Problem]) -> Self {
        let path = folder.join(FILE);
        let areas = Self::read(folder, base, problems);
        if areas.is_whole && areas.text.is_empty() && !path.exists() {
            // Only the comment is missing if this fails.
            let _ = files::write(&path, File::default().text().as_bytes());
        }
        areas
    }

    /// The same without writing a file.
    pub fn read(folder: &Path, base: &AreaSettings, problems: &[Problem]) -> Self {
        match fs::read_to_string(folder.join(FILE)) {
            Ok(text) => Self::parse(text, base, problems),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                Self::parse(String::new(), base, problems)
            }
            Err(error) => {
                let mut areas = Self::parse(String::new(), base, problems);
                areas.problems.push(Problem::failed(FILE, &error));
                areas.is_whole = false;
                areas
            }
        }
    }

    fn parse(text: String, base: &AreaSettings, base_problems: &[Problem]) -> Self {
        let base = File {
            worlds: Named::over(base.clone()),
        };
        let (file, mut problems) = File::read_over(&base, FILE, &text);
        let is_whole = !problems.iter().any(|problem| problem.key.is_empty());
        let mut names = BTreeMap::new();
        for (name, _) in file.worlds.iter() {
            if let Some(first) = names.insert(name.to_ascii_lowercase(), name) {
                for name in [first, name] {
                    let what = Message::new("setup.twice");
                    problems.push(config::mistake(FILE, &text, &path(name, None), what));
                }
            }
        }
        let mut refuse = |name: &str, key, what| {
            problems.push(config::mistake(FILE, &text, &path(name, Some(key)), what));
        };
        let areas: Vec<_> = file.worlds.iter().collect();
        for (at, (name, area)) in areas.iter().enumerate() {
            if !area.is_partial() {
                if area.is_natural() && !area.is_augmented() {
                    refuse(
                        name,
                        "generator.terrain",
                        Message::new("setup.only-partial"),
                    );
                }
                continue;
            }
            if area.extent().is_none() {
                refuse(name, "generator.max", Message::new("setup.no-plots"));
            }
            // Of two inside a world both are in doubt, and a plot world is itself without them.
            let others = areas.iter().enumerate().filter(|(other, _)| *other != at);
            let mut others = others.filter(|(_, (other, _))| !other.eq_ignore_ascii_case(name));
            if let Some((_, (other, _))) = others.find(|(_, other)| overlap((name, area), **other))
            {
                let what = Message::new("setup.overlap").arg((*other).to_owned());
                refuse(name, "generator.min", what);
            }
        }
        let of_base = base_problems.iter().filter(|problem| {
            let is_base = problem.key.is_empty() || problem.key.starts_with(BASE);
            is_base && !problem.is_notice()
        });
        Self {
            file,
            text,
            problems,
            base_problems: of_base.cloned().collect(),
            is_whole,
            without_ground: BTreeSet::new(),
        }
    }

    /// What is wrong in the file.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Whether all areas are known. If not, the file cannot be read.
    pub const fn is_whole(&self) -> bool {
        self.is_whole
    }

    /// The names of all areas, also of those that are closed.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.file.worlds.iter().map(|(name, _)| name)
    }

    /// The settings of an area; upper and lower case do not matter. `None` if the file does not
    /// name it.
    pub fn get(&self, name: &str) -> Option<&AreaSettings> {
        let mut areas = self.file.worlds.iter();
        let found = areas.find(|(own, _)| own.eq_ignore_ascii_case(name));
        found.map(|(_, area)| area)
    }

    /// Why there cannot be such an area besides the others; `None` if there can.
    pub fn refusal(&self, name: &str, new: &AreaSettings) -> Option<Message> {
        if !self.is_whole {
            return Some(Message::new("setup.unreadable"));
        }
        if self.get(name).is_some() {
            return Some(Message::new("setup.name-taken").arg(name.to_owned()));
        }
        let other = self.overlapped(name, new)?;
        Some(Message::new("setup.overlaps").arg(other.to_owned()))
    }

    /// The area that has blocks a new one with this name would take as well.
    fn overlapped(&self, name: &str, new: &AreaSettings) -> Option<&str> {
        let mut areas = self.file.worlds.iter();
        let found = areas.find(|&other| overlap((name, new), other));
        found.map(|(name, _)| name)
    }

    /// Whether it is certain what the ground of an area looks like.
    pub fn is_ground_known(&self, name: &str) -> bool {
        let is_rule = |key: &str| RULES.iter().any(|rule| is_within(key, rule));
        let is_left_out = self
            .without_ground
            .iter()
            .any(|own| own.eq_ignore_ascii_case(name));
        !is_left_out && self.wrong_keys(name).iter().all(|key| is_rule(key))
    }

    /// The keys of an area with a wrong value, wherever it comes from; an empty one if it is the
    /// whole file.
    fn wrong_keys(&self, name: &str) -> Vec<&str> {
        let wrong = self.problems.iter().filter(|problem| !problem.is_notice());
        let own = wrong.filter_map(|problem| {
            let Some(rest) = problem.key.strip_prefix(AREAS) else {
                return problem.key.is_empty().then_some("");
            };
            let rest = rest.strip_prefix('.')?;
            let is_own = rest.get(..name.len())?.eq_ignore_ascii_case(name);
            let rest = rest.get(name.len()..).filter(|_| is_own)?;
            rest.strip_prefix('.').or(rest.is_empty().then_some(""))
        });
        let base = self.base_problems.iter().filter_map(|problem| {
            let key = problem.key.strip_prefix(BASE).unwrap_or_default();
            let key = key.trim_start_matches('.');
            let worlds = &self.file.worlds;
            let is_said = |key: &&str| worlds.says(name, key);
            let known = GROUND.iter().chain(&RULES);
            let is_own = if known.into_iter().any(|known| is_within(key, known)) {
                is_said(&setting(key))
            } else {
                // It may be a mistyped one.
                GROUND.iter().all(is_said)
            };
            (!is_own).then_some(key)
        });
        own.chain(base).collect()
    }

    /// The areas for the store, and what is wrong with their rules.
    pub fn plan(&self, common: Common, reading: &Reading<'_>) -> (Vec<Planned>, Vec<Problem>) {
        let mut problems: Vec<Problem> = Vec::new();
        let areas = self.file.worlds.iter().map(|(name, area)| {
            let rules = area.rules(common, reading).map_err(|wrong| {
                for (key, what) in wrong {
                    let problem = self.problem_with(name, &key, what);
                    if !problems.contains(&problem) {
                        problems.push(problem);
                    }
                }
            });
            let is_ground_known = self.is_ground_known(name);
            Planned {
                name: name.into(),
                world: area.world_of(name).into(),
                grid: area.grid().ok().filter(|_| is_ground_known),
                is_sound: rules.is_ok() && self.wrong_keys(name).is_empty(),
                rules: rules.unwrap_or_default().into(),
            }
        });
        (areas.collect(), problems)
    }

    /// The flags areas set that nobody has described, or to values that do not fit. They close no
    /// area: their plugin may come later.
    pub fn unknown_flags(&self, foreign: &ForeignFlags) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (name, area) in self.file.worlds.iter() {
            for (key, texts) in [("flags", &area.flags), ("road.flags", &area.road.flags)] {
                let unknown = texts.iter().filter(|(flag, _)| Flag::find(flag).is_none());
                for (flag, text) in unknown {
                    let what = match foreign.find(flag) {
                        None => Message::new("setup.no-flag"),
                        Some(known) if known.shown(text).is_none() => {
                            Message::new("setup.no-value").arg(flag.as_str())
                        }
                        Some(_) => continue,
                    };
                    let problem = self.problem_with(name, &format!("{key}.{flag}"), what);
                    if !problems.contains(&problem) {
                        problems.push(problem);
                    }
                }
            }
        }
        problems
    }

    /// Something about a key of an area, or of the defaults if it says nothing there itself.
    fn problem_with(&self, name: &str, key: &str, what: Message) -> Problem {
        if self.file.worlds.says(name, setting(key)) {
            config::mistake(FILE, &self.text, &path(name, Some(key)), what)
        } else {
            Problem {
                key: format!("{BASE}.{key}"),
                ..Problem::of(super::FILE, what)
            }
        }
    }

    /// Writes what shapes the ground of these areas into their sections, so that it stays when the
    /// defaults change. Answers what went wrong. Touches files.
    pub fn pin(&mut self, folder: &Path) -> Vec<Problem> {
        let names: Vec<_> = self.names().map(str::to_owned).collect();
        self.write(folder, |areas| {
            for name in names {
                if areas.is_ground_known(&name) {
                    areas.pin_ground(&name);
                }
            }
        })
    }

    /// Adds an area or changes one, and writes that into the file, together with everything that
    /// shapes its ground. Answers what went wrong. Touches files.
    pub fn set_up(
        &mut self,
        folder: &Path,
        name: &str,
        change: impl FnOnce(&mut AreaSettings),
    ) -> Vec<Problem> {
        if !self.is_whole {
            return vec![Problem::of(FILE, Message::new("setup.unreadable"))];
        }
        self.write(folder, |areas| {
            areas.file.worlds.change(name, change);
            areas.pin_ground(name);
        })
    }

    fn pin_ground(&mut self, name: &str) {
        let is = |what: fn(&AreaSettings) -> bool| self.get(name).is_some_and(what);
        let is_partial = is(|area| area.is_partial() && !area.is_single());
        let is_single = is(AreaSettings::is_single);
        let keys = GROUND.into_iter();
        let keys: Vec<_> = keys
            .filter(|key| is_partial || !LIMITS.contains(key))
            .filter(|key| is_single || *key != DEPTH)
            .collect();
        self.file.worlds.pin(name, &keys);
    }

    fn write(&mut self, folder: &Path, change: impl FnOnce(&mut Self)) -> Vec<Problem> {
        let before = self.file.clone();
        change(self);
        if before == self.file {
            return Vec::new();
        }
        let file = folder.join(FILE);
        let left = match config::change(&file, &before, &self.file) {
            Ok(left) => left,
            Err(error) => return vec![Problem::failed(FILE, &error)],
        };
        self.text = fs::read_to_string(file).unwrap_or_default();
        let no_place = |key| Problem {
            key,
            ..Problem::of(FILE, Message::new("common.config.no-place"))
        };
        left.into_iter().map(no_place).collect()
    }

    /// The areas after the file was read again while their worlds are loaded: rules count at once,
    /// ground and names only from the next start on. The second answer is what waits for it.
    #[must_use]
    pub fn renewed(&self, new: Self) -> (Self, Vec<Problem>) {
        let mut waiting = Vec::new();
        let mut wait = |name: &str, key| {
            let what = Message::new(key).tone(Tone::Quiet);
            waiting.push(config::mistake(FILE, &new.text, &path(name, None), what));
        };
        let mut worlds = Named::over(new.file.worlds.base().clone());
        for (name, area) in self.file.worlds.iter() {
            let Some(next) = new.file.worlds.get(name) else {
                wait(name, "setup.stays");
                worlds.change(name, |own| *own = area.clone());
                says(&mut worlds, name, self.own(name), |_| true);
                continue;
            };
            let kept = next.on_ground_of(area);
            if kept != *next || !self.is_ground_known(name) {
                wait(name, "setup.ground-later");
            }
            worlds.change(name, |own| *own = kept);
            says(&mut worlds, name, self.own(name), is_ground);
            says(&mut worlds, name, new.own(name), |key| !is_ground(key));
        }
        for name in new.names() {
            if self.file.worlds.get(name).is_none() {
                wait(name, "setup.area-later");
            }
        }
        let names = self.names().filter(|name| !self.is_ground_known(name));
        let without_ground = names.map(str::to_owned).collect();
        let renewed = Self {
            file: File { worlds },
            without_ground,
            ..new
        };
        (renewed, waiting)
    }

    /// Something wrong with an area, or with one of its values, that only the server tells.
    pub fn problem(name: &str, key: Option<&str>, what: Message) -> Problem {
        Problem {
            key: path(name, key),
            ..Problem::of(FILE, what)
        }
    }
}

/// Notes that an area says these settings itself, also those that are as they would be anyway.
fn says(
    worlds: &mut Named<AreaSettings>,
    name: &str,
    own: Option<Own>,
    is_meant: impl Fn(&str) -> bool,
) {
    let own = own.unwrap_or_default();
    let keys: Vec<_> = own.iter().map(|(key, _)| key).collect();
    let keys: Vec<_> = keys.into_iter().filter(|key| is_meant(key)).collect();
    worlds.pin(name, &keys);
}

/// Whether two areas have blocks in common.
pub(crate) fn overlap(one: (&str, &AreaSettings), two: (&str, &AreaSettings)) -> bool {
    let [world, other] = [one, two].map(|(name, area)| area.world_of(name));
    if !world.eq_ignore_ascii_case(other) {
        return false;
    }
    match (one.1.extent(), two.1.extent()) {
        (Some(one), Some(two)) => one.meets(&two),
        // One of them fills the world, or nobody knows where it is.
        _ => true,
    }
}

/// Whether a key is that of a setting or table, or below it.
fn is_within(key: &str, table: &str) -> bool {
    let rest = key.strip_prefix(table);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// The setting a key belongs to: all flags of an area are one.
fn setting(key: &str) -> &str {
    match key.find("flags.") {
        Some(at) => &key[..at + "flags".len()],
        None => key,
    }
}

/// An area or one of its settings, as the file has it.
fn path(name: &str, key: Option<&str>) -> String {
    match key {
        Some(key) => format!("{AREAS}.{name}.{key}"),
        None => format!("{AREAS}.{name}"),
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{check_settings, folder};

    use super::*;
    use crate::flag::{Foreign, Kind};

    fn parse(text: &str) -> Areas {
        Areas::parse(text.to_owned(), &AreaSettings::default(), &[])
    }

    fn plan(areas: &Areas) -> (Vec<Planned>, Vec<Problem>) {
        areas.plan(Common::default(), &Reading::default())
    }

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<AreaSettings>();
        let mut named = Named::over(AreaSettings::default());
        assert!(named.pin("a", &GROUND).is_empty() && named.pin("a", &RULES).is_empty());
        for part in AreaSettings::default().parts("") {
            for entry in &part.entries {
                let key = [part.path.as_str(), entry.name.as_str()].join(".");
                let key = key.trim_start_matches('.');
                assert!(named.says("a", key), "{key} is in none of the lists");
            }
        }
        let rules = AreaSettings::default().rules(Common::default(), &Reading::default());
        assert_eq!(
            format!("{:?}", rules.unwrap()),
            format!("{:?}", Rules::default())
        );
    }

    #[test]
    fn a_mistake_closes_an_area_and_one_of_the_ground_keeps_its_world_away() {
        let areas = parse(
            "[worlds.plain]\n[worlds.wide.road]\nwidth = 9\n[worlds.Bad.plot]\nsize = 0\n\
             [worlds.typo.rood]\nwidth = 9\n[worlds.rule]\nflags = { pvp = 7, nonsense = 1 }\n\
             [worlds.one]\n[worlds.One]\n[worlds.low.world]\nmax_height = -70\nmin_height = false",
        );
        let known = areas.names().filter(|name| areas.is_ground_known(name));
        assert_eq!(known.collect::<Vec<_>>(), ["low", "plain", "rule", "wide"]);
        assert_eq!(areas.get("PLAIN"), Some(&AreaSettings::default()));
        assert_eq!(areas.get("wide").map(|area| area.road.width), Some(9));
        assert!(!areas.is_ground_known("bad") && areas.is_ground_known("ba"));
        let (plan, problems) = plan(&areas);
        let sound = plan.iter().filter(|area| area.is_sound);
        let sound: Vec<_> = sound.map(|area| &*area.name).collect();
        assert_eq!(sound, ["plain", "wide"]);
        let places: Vec<_> = problems.iter().map(|p| (p.line, p.key.as_str())).collect();
        assert_eq!(
            places,
            [
                (Some(13), "worlds.low.world.max_height"),
                (Some(9), "worlds.rule.flags.pvp"),
            ]
        );
        // A flag nobody knows may be that of a plugin that comes later.
        let areas = parse("[worlds.a]\nflags = { tax = 7 }\n[worlds.b.road]\nflags = { tax = 5 }");
        let (plan, problems) = self::plan(&areas);
        assert!(problems.is_empty() && plan.iter().all(|area| area.is_sound));
        assert_eq!(&*plan[0].rules.flags.flags().unread()[0].text, "7");
        let mut foreign = ForeignFlags::default();
        let unknown = |foreign: &_| {
            let problems = areas.unknown_flags(foreign).into_iter();
            problems.map(|problem| problem.key).collect::<Vec<_>>()
        };
        let both = ["worlds.a.flags.tax", "worlds.b.road.flags.tax"];
        assert_eq!(unknown(&foreign), both);
        let tax = |kind| Foreign {
            name: "tax".into(),
            kind,
            default: None,
            help: "".into(),
            is_hidden: false,
        };
        foreign.add("shop", [tax(Kind::Whole)]);
        assert_eq!(unknown(&foreign), [""; 0]);
        foreign.add("shop", [tax(Kind::Switch)]);
        assert_eq!(unknown(&foreign), both);
        let broken = parse("[worlds.plain");
        assert!(!broken.is_whole() && !broken.is_ground_known("plain"));
    }

    #[test]
    fn areas_inside_a_world_have_ends_and_do_not_overlap() {
        let partial = |name: &str, min: &str, max: &str| {
            format!(
                "[worlds.\"{name}\".generator]\ntype = \"partial\"\nmin = \"{min}\"\nmax = \"{max}\"\n"
            )
        };
        let text = [
            partial("world:a", "0;0", "2;2"),
            partial("World:b", "2;2", "3;3"),
            partial("world:c", "3;0", "4;1"),
            partial("other:d", "0;0", "2;2"),
            partial("plain:e", "0;0", "2;2"),
            partial("world:f", "9;9", "8;10"),
            "[worlds.plain]\n[worlds.wild]\ngenerator.terrain = \"all\"\n".to_owned(),
            "[worlds.ores]\ngenerator.terrain = \"ore\"\n".to_owned(),
            "[worlds.hills]\ngenerator = { type = \"augmented\", terrain = \"road\" }\n".to_owned(),
        ]
        .concat();
        let areas = parse(&text);
        let known = areas.names().filter(|name| areas.is_ground_known(name));
        assert_eq!(known.collect::<Vec<_>>(), ["hills", "other:d", "plain"]);
        // `world:f` lies nowhere, so it may be where `world:c` is.
        assert!(!areas.is_ground_known("world:c"));
        let areas = parse(&text.replace("9;9", "8;8"));
        assert!(areas.is_ground_known("world:c"));
        let (plan, _) = plan(&areas);
        let found = plan.iter().find(|area| &*area.name == "world:c").unwrap();
        assert_eq!(&*found.world, "world");
        assert_eq!(found.grid.unwrap().limits().max, PlotId::new(4, 1));
        let new = areas.get("world:c").unwrap();
        assert_eq!(areas.overlapped("world:new", new), Some("world:c"));
        assert_eq!(areas.overlapped("WORLD:new", new), Some("world:c"));
        assert_eq!(areas.overlapped("moon:new", new), None);
        assert_eq!(areas.overlapped("plain:new", new), Some("plain"));
        assert_eq!(
            areas.overlapped("world", &AreaSettings::default()),
            Some("World:b")
        );
    }

    #[test]
    fn a_setting_is_typed_without_quotes() {
        let area = AreaSettings::default();
        let area = area.with("plot.size", "30").unwrap();
        let area = area.with("plot.floor", "stone:5,dirt").unwrap();
        let area = area.with("wall.place_top_block", "false").unwrap();
        let area = area.with("generator.max", "4;-4").unwrap();
        let area = area.with("generator.type", "Partial").unwrap();
        let shown = ["plot.size", "plot.floor", "wall.place_top_block"].map(|key| area.shown(key));
        assert_eq!(shown, ["30", "stone:5,dirt", "false"]);
        assert_eq!(area.generator.max, PlotId::new(4, -4));
        assert!(area.is_partial());
        for (key, typed) in [
            ("plot.size", "0"),
            ("plot.size", "5\nplot.height = 3"),
            ("plot.size", "big"),
            ("plot.bedrock", "7"),
            ("generator.terrain", "ores"),
            ("generator.type", "strange"),
        ] {
            assert!(area.with(key, typed).is_err(), "{key} = {typed}");
        }
        assert_eq!(AreaKind::NAMES.parse_numbered("2"), Ok(AreaKind::Partial));
        assert!(AreaKind::NAMES.parse("single").is_err());
        assert_eq!(TERRAIN.parse_numbered("3"), Ok(Terrain::All));
        assert_eq!(TERRAIN.parse_numbered("1"), Ok(Terrain::Ore));
        assert_eq!(AreaKind::NAMES.parse_numbered("1"), Ok(AreaKind::Augmented));
    }

    #[test]
    fn a_single_plot_has_two_sides_and_all_of_them_in_the_file() {
        let folder = folder("areas-single");
        let mut areas = Areas::load(&folder, &AreaSettings::default(), &[]);
        let problems = areas.set_up(&folder, "world:shop", |area| {
            area.generator.r#type = AreaKind::Single;
            (area.plot.size, area.plot.depth, area.plot.height) = (30, 12, 70);
            (area.road.offset.x, area.road.offset.z) = (-3, 100);
        });
        assert_eq!(problems, []);
        let areas = Areas::load(&folder, &AreaSettings::default(), &[]);
        assert!(areas.problems().is_empty(), "{:?}", areas.problems());
        let area = areas.get("world:shop").unwrap();
        // The width of roads is one of the defaults, but nothing is around it.
        assert!(area.is_single() && area.road.width > 0);
        let all = area.extent().unwrap();
        assert_eq!((all.min, all.max), ([-3, 100], [26, 111]));
        let written = fs::read_to_string(folder.join(FILE)).unwrap();
        assert!(written.contains("type = \"single\""), "{written}");
        assert!(written.contains("depth = 12"), "{written}");
        assert!(!written.contains("max = \"1;1\""), "{written}");
    }

    #[test]
    fn a_mistake_in_the_defaults_concerns_the_areas_that_use_them() {
        let wrong = |key: &str| Problem {
            key: key.to_owned(),
            ..Problem::of("config.toml", Message::text("wrong"))
        };
        let text = "[worlds.a]\n[worlds.b.plot]\nsize = 9";
        let known = |key| {
            let base = AreaSettings::default();
            let areas = Areas::parse(text.to_owned(), &base, &[wrong(key)]);
            ["a", "b"].map(|name| areas.is_ground_known(name))
        };
        assert_eq!(known("area-defaults.plot.size"), [false, true]);
        assert_eq!(known("area-defaults.plot.siez"), [false, false]);
        assert_eq!(known("area-defaults.flags.pvp"), [true, true]);
        assert_eq!(known("colors.text"), [true, true]);
        assert_eq!(known(""), [false, false]);
    }

    #[test]
    fn the_ground_is_written_into_the_file_and_everything_else_stays() {
        let folder = folder("areas-pin");
        let file = folder.join(FILE);
        let mut areas = Areas::load(&folder, &AreaSettings::default(), &[]);
        let empty = fs::read_to_string(&file).unwrap();
        assert!(empty.starts_with("# The areas of SoulPlots"), "{empty}");
        assert_eq!(areas.pin(&folder), []);
        assert_eq!(fs::read_to_string(&file).unwrap(), empty);
        let problems = areas.set_up(&folder, "new", |area| area.road.width = 3);
        assert_eq!(problems, []);

        let text = "# mine\n[worlds.old]\nplot.size = 9 # small\nflags = { pvp = true }\n";
        fs::write(&file, text).unwrap();
        let mut base = AreaSettings::default();
        base.road.width = 5;
        let mut areas = Areas::load(&folder, &base, &[]);
        assert_eq!(areas.pin(&folder), []);
        let written = fs::read_to_string(&file).unwrap();
        for line in ["# mine\n", "plot.size = 9 # small\n", "width = 5\n"] {
            assert!(written.contains(line), "{written}");
        }
        let areas = Areas::load(&folder, &AreaSettings::default(), &[]);
        assert_eq!(areas.get("old").map(|area| area.road.width), Some(5));
        assert!(areas.problems().is_empty(), "{:?}", areas.problems());
    }

    #[test]
    fn read_again_only_the_rules_change() {
        let old = parse("[worlds.a]\n[worlds.b]\n[worlds.c]\nplot.size = 0");
        let new = "[worlds.a]\nplot.size = 9\nflags = { pvp = true }\n[worlds.c]\n[worlds.d]";
        let (now, waiting) = old.renewed(parse(new));
        let waiting: Vec<_> = waiting
            .iter()
            .map(|one| (one.line, one.key.as_str(), one.is_notice()))
            .collect();
        assert_eq!(
            waiting,
            [
                (Some(2), "worlds.a", true),
                (None, "worlds.b", true),
                (Some(4), "worlds.c", true),
                (Some(5), "worlds.d", true),
            ]
        );
        assert_eq!(now.names().collect::<Vec<_>>(), ["a", "b", "c"]);
        let a = now.get("a").unwrap();
        assert_eq!((a.plot.size, a.flags.len()), (42, 1));
        assert!(now.is_ground_known("a") && !now.is_ground_known("c"));
        let (plan, _) = plan(&now);
        assert_eq!(
            plan.iter().map(|a| a.grid.is_some()).collect::<Vec<_>>(),
            [true, true, false]
        );
    }
}
