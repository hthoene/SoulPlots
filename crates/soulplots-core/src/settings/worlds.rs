//! The areas of `worlds.toml`: so far what shapes their ground.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use soulkit::config::{Named, Reader, Section as _, Switch, Text, Whole};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::settings;

use crate::grid::MAX_SIZE;

/// The name of the file.
const FILE: &str = "worlds.toml";
/// The table that holds a section for each area.
const AREAS: &str = "worlds";

/// Where the game can have blocks at all.
const HEIGHT: Whole<i32> = Whole(-2032, 2031);

settings! {
    /// What the ground of an area looks like. It cannot change any more once the world exists: new
    /// chunks would not fit the old ones.
    pub struct GroundSettings {
        plot: PlotGround,
        wall: WallGround,
        road: RoadGround,
        world: WorldGround,
    }
}

settings! {
    /// Blocks are given as one, as several in equal parts ("stone,andesite"), or by weight
    /// ("stone:50,andesite:30"). Which one comes where depends only on the place. Chests, signs and
    /// other blocks with data stay without it in new chunks, so that a chest cannot be opened.
    pub struct PlotGround {
        /// Blocks along each side of a plot.
        size: u32 = 42 => Whole(1, MAX_SIZE),
        /// The height of the floor.
        height: i32 = 62 => HEIGHT,
        /// The blocks below the floor.
        filling: String = "minecraft:stone".to_owned() => Text,
        /// The blocks of the floor.
        floor: String = "minecraft:grass_block".to_owned() => Text,
        /// Whether the lowest layer of the whole area is bedrock.
        bedrock: bool = true => Switch,
        /// The biome of the whole area.
        biome: String = "minecraft:forest".to_owned() => Text,
    }
}

settings! {
    /// The outermost line of the road around each plot.
    pub struct WallGround {
        /// The blocks from the bottom up to the height.
        filling: String = "minecraft:stone".to_owned() => Text,
        /// Up to where the wall is filled.
        height: i32 = 62 => HEIGHT,
        /// The blocks on top of it while nobody owns the plot.
        block: String = "minecraft:stone_slab".to_owned() => Text,
        /// Whether there is anything on top of it.
        place_top_block: bool = true => Switch,
    }
}

settings! {
    pub struct RoadGround {
        /// The blocks from the bottom up to the height.
        block: String = "minecraft:quartz_block".to_owned() => Text,
        /// The height of its surface.
        height: i32 = 62 => HEIGHT,
        /// Blocks from one plot to the next, walls included. 0: no roads and no walls.
        width: u32 = 7 => Whole(0, MAX_SIZE),
    }
}

settings! {
    pub struct WorldGround {
        /// The lowest layer that is generated.
        min_gen_height: i32 = -64 => HEIGHT,
        /// The highest layer that may be generated.
        max_gen_height: i32 = 319 => HEIGHT,
    }
}

/// The areas of the file. One with a mistake is there but cannot be used: its ground would be
/// generated wrongly, and for good.
#[derive(Debug)]
pub struct Areas {
    areas: Named<GroundSettings>,
    problems: Vec<Problem>,
}

impl Areas {
    /// Reads the file in the plugin's folder; without it there are no areas. Touches files.
    pub fn load(folder: &Path) -> Self {
        match fs::read_to_string(folder.join(FILE)) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == ErrorKind::NotFound => Self::parse(""),
            Err(error) => Self {
                areas: Named::default(),
                problems: vec![Problem::failed(FILE, &error)],
            },
        }
    }

    fn parse(text: &str) -> Self {
        let mut reader = Reader::new(FILE, text);
        let mut areas = Named::default();
        areas.read(&mut reader, AREAS);
        let problems = reader.finish();
        Self { areas, problems }
    }

    /// What is wrong in the file.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// The names of all areas, also of those that cannot be used.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.areas.iter().map(|(name, _)| name)
    }

    /// The ground of an area; upper and lower case do not matter. `None` if the file does not name
    /// it.
    pub fn get(&self, name: &str) -> Option<&GroundSettings> {
        let mut areas = self.areas.iter();
        let found = areas.find(|(own, _)| own.eq_ignore_ascii_case(name));
        found.map(|(_, ground)| ground)
    }

    /// Whether nothing is wrong with an area, or with the file as a whole.
    pub fn is_usable(&self, name: &str) -> bool {
        !self.problems.iter().any(|problem| {
            let path = problem.key.strip_prefix(AREAS);
            let Some(path) = path.and_then(|path| path.strip_prefix('.')) else {
                return problem.key.is_empty();
            };
            let own = path.get(..name.len());
            own.is_some_and(|own| own.eq_ignore_ascii_case(name))
                && path[name.len()..].starts_with('.')
        })
    }

    /// Something wrong with an area, or with one of its values, that only the server tells.
    pub fn problem(name: &str, key: Option<&str>, what: Message) -> Problem {
        let mut path = format!("{AREAS}.{name}");
        if let Some(key) = key {
            path.push('.');
            path.push_str(key);
        }
        Problem {
            key: path,
            ..Problem::of(FILE, what)
        }
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::check_settings;

    use super::*;

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<GroundSettings>();
    }

    #[test]
    fn an_area_with_a_mistake_cannot_be_used() {
        let areas = Areas::parse(
            "[worlds.plain]\n[worlds.wide.road]\nwidth = 9\n[worlds.Bad.plot]\nsize = 0\n\
             [worlds.typo.rood]\nwidth = 9",
        );
        let usable = areas.names().filter(|name| areas.is_usable(name));
        assert_eq!(usable.collect::<Vec<_>>(), ["plain", "wide"]);
        assert_eq!(areas.get("PLAIN"), Some(&GroundSettings::default()));
        assert_eq!(areas.get("wide").map(|ground| ground.road.width), Some(9));
        assert!(!areas.is_usable("bad") && areas.is_usable("ba") && areas.is_usable("other"));
        assert_eq!(areas.problems().len(), 2);
        assert!(!Areas::parse("[worlds.plain").is_usable("plain"));
    }
}
