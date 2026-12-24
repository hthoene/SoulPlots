//! A plot as a small world of its own, for the game at home: everything else in it is void.
//!
//! Written from the public description of the format in the Minecraft Wiki, as Minecraft 26.4 has it. Blocks keep their
//! coordinates, so that command blocks and what knows its place go on working.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;

use flate2::Compression;
use flate2::write::GzEncoder;
use souledit_core::clipboard::{Clipboard, HeldClipboard, Missing, PastedEntities};
use souledit_core::common::nbt::{Compound, Limits, Tag, write_named};
use souledit_core::common::section::{Section, SectionContent};
use souledit_core::common::state::StateId;
use souledit_core::common::tables::Tables;
use souledit_core::format::FormatError;
use souledit_core::op::EntityOperation as _;
use souledit_core::world::Entity;
use soulkit::files::NewFile;
use soulkit::pos::{BlockPos, ChunkPos, SECTION_BLOCKS, SectionPos};

use super::cut::Tiles;
use super::pack::{Archive, Region};

/// The layers of the game's own overworld.
const HEIGHTS: [i32; 2] = [-64, 319];
/// The folder of the overworld.
const OVERWORLD: &str = "dimensions/minecraft/overworld";
/// The version of the format of `level.dat`, the same for years.
const LEVEL: i32 = 19133;
/// Where nothing is.
const VOID: &str = "minecraft:the_void";
const AIR: &str = "minecraft:air";
/// The data of one being or block may take so much memory.
const DATA: Limits = Limits::of_bytes(16 << 20);

/// What the game shows of a world.
#[derive(Clone, Copy, Debug)]
pub struct Title<'a> {
    /// Its name.
    pub name: &'a str,
    /// The version of the game, such as `26.4.1`.
    pub game: &'a str,
}

/// Writes a copied plot as a world in an archive. An older file with this name stays until the new
/// one is complete.
pub fn save_world(
    path: &Path,
    clip: &Arc<Clipboard>,
    tables: &Tables,
    title: Title<'_>,
    now_ms: i64,
) -> Result<(), FormatError> {
    let bounds = clip.bounds();
    let tiles = Tiles::new(clip, tables);
    let version = tables.states.data_version().0;
    let seconds = u32::try_from(now_ms / 1000).unwrap_or(0);
    let mut regions: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for chunk in bounds.chunks() {
        let region = [chunk.x >> 5, chunk.z >> 5];
        regions.entry(region).or_default().push(chunk);
    }
    let mut beings = beings(clip)?;
    let mut spawn = Spawn::new(bounds.min(), bounds.max());
    // A name of a folder on every system.
    let folder = super::Name::of(title.name);
    let folder = folder.text().replace('/', "_");
    let mut archive = Archive::new(NewFile::beside(path)?);
    let mut new = SectionContent::keep(0);
    for ([x, z], chunks) in regions {
        let mut files = [
            ("region", Region::new(seconds)),
            ("entities", Region::new(seconds)),
        ];
        for chunk in chunks {
            let mut sections = Vec::new();
            let mut block_entities = Vec::new();
            for y in bounds.section_heights() {
                let at = chunk.section(y);
                tiles
                    .read(at, &bounds, &mut new)
                    .map_err(FormatError::NoContent)?;
                spawn.look(at, &new.blocks, tables);
                let Some(section) = section(&mut new, y, tables) else {
                    continue;
                };
                let [low, high] = HEIGHTS.map(|y| y >> 4);
                if !(low..=high).contains(&y) {
                    return Err(FormatError::NoRoom);
                }
                sections.push(section);
                for entity in new.block_entities.drain(..) {
                    let BlockPos { x, y, z } = at.block(entity.block);
                    let mut data = entity.data.decode(DATA)?;
                    for (name, place) in [("x", x), ("y", y), ("z", z)] {
                        data.insert(name, Tag::Int(place));
                    }
                    block_entities.push(Tag::Compound(data));
                }
            }
            let beings = beings.remove(&[chunk.x, chunk.z]).unwrap_or_default();
            let contents = [
                (!sections.is_empty()).then(|| ground(chunk, version, sections, block_entities)),
                (!beings.is_empty()).then(|| {
                    let place = Tag::IntArray(vec![chunk.x, chunk.z]);
                    compound([
                        ("DataVersion", Tag::Int(version)),
                        ("Position", place),
                        ("Entities", Tag::List(beings)),
                    ])
                }),
            ];
            for ((kind, region), content) in files.iter_mut().zip(contents) {
                let Some(content) = content else { continue };
                let mut bytes = Vec::new();
                write_named("", &content, &mut bytes)?;
                if let Some(alone) = region.add([chunk.x, chunk.z], &bytes)? {
                    let name = format!("{folder}/{OVERWORLD}/{kind}/c.{}.{}.mcc", chunk.x, chunk.z);
                    archive.add(&name, &alone)?;
                }
            }
        }
        for (kind, region) in files {
            if !region.is_empty() {
                let name = format!("{folder}/{OVERWORLD}/{kind}/r.{x}.{z}.mca");
                archive.add(&name, &region.into_bytes())?;
            }
        }
    }
    let settings = [
        ("level.dat", level(title, version, spawn.place(), now_ms)),
        ("data/minecraft/world_gen_settings.dat", generation(version)),
    ];
    for (name, content) in settings {
        let mut bytes = Vec::new();
        write_named("", &content, &mut bytes)?;
        let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
        packed.write_all(&bytes)?;
        archive.add(&format!("{folder}/{name}"), &packed.finish()?)?;
    }
    archive.finish()?.finish()?.put(path)?;
    Ok(())
}

fn compound<const N: usize>(entries: [(&str, Tag); N]) -> Compound {
    entries
        .into_iter()
        .map(|(name, tag)| (name.into(), tag))
        .collect()
}

fn text(text: &str) -> Tag {
    Tag::String(text.to_owned())
}

/// The beings by their chunks, as files have them.
fn beings(clip: &Arc<Clipboard>) -> Result<BTreeMap<[i32; 2], Vec<Tag>>, FormatError> {
    let mut all = PastedEntities {
        at: clip.origin(),
        held: HeldClipboard::new(Arc::clone(clip)),
        bounds: clip.bounds(),
        most: u64::MAX,
        seed: 0,
    };
    let all = all
        .added()
        .map_err(|_| FormatError::NoContent(Missing::Disk(std::io::ErrorKind::InvalidData)))?;
    let mut by_chunk: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for being in all {
        let ChunkPos { x, z } = being.chunk();
        let Entity { uuid, pos, data } = being;
        let mut data = data.decode(DATA)?;
        data.insert("Pos", Tag::List(pos.map(Tag::Double).to_vec()));
        let parts = [96, 64, 32, 0].map(|shift| {
            #[allow(
                clippy::cast_possible_truncation,
                reason = "the id goes into four numbers"
            )]
            let part = (uuid >> shift) as u32;
            part.cast_signed()
        });
        data.insert("UUID", Tag::IntArray(parts.to_vec()));
        by_chunk
            .entry([x, z])
            .or_default()
            .push(Tag::Compound(data));
    }
    Ok(by_chunk)
}

/// A chunk that is complete. The game makes light and maps of heights itself.
fn ground(at: ChunkPos, version: i32, sections: Vec<Tag>, block_entities: Vec<Tag>) -> Compound {
    compound([
        ("DataVersion", Tag::Int(version)),
        ("status", text("minecraft:full")),
        ("xPos", Tag::Int(at.x)),
        ("yPos", Tag::Int(HEIGHTS[0] >> 4)),
        ("zPos", Tag::Int(at.z)),
        ("LastUpdate", Tag::Long(0)),
        ("InhabitedTime", Tag::Long(0)),
        ("sections", Tag::List(sections)),
        ("block_entities", Tag::List(block_entities)),
    ])
}

/// Sixteen layers of a chunk; `None` if there is nothing in them.
fn section(new: &mut SectionContent, y: i32, tables: &Tables) -> Option<Tag> {
    new.blocks.compact();
    let blocks = Numbers::of(new.blocks.palette(), new.blocks.indices(), |state| {
        block(state, tables)
    });
    let biomes = new.biomes.as_mut().map(|biomes| {
        biomes.compact();
        Numbers::of(biomes.palette(), biomes.indices(), |biome| {
            text(tables.biomes.name(biome).unwrap_or(VOID))
        })
    });
    let air = compound([("id", text(AIR))]);
    if biomes.is_none() && blocks.names == [Tag::Compound(air)] {
        return None;
    }
    let mut section = compound([
        // Its caller has compared it with the heights of a world.
        ("Y", Tag::Byte(i8::try_from(y).unwrap_or(i8::MAX))),
        ("block_states", blocks.packed(4)),
    ]);
    if let Some(biomes) = biomes {
        section.insert("biomes", biomes.packed(1));
    }
    Some(Tag::Compound(section))
}

/// A block with its properties. Where the plot is not, there is air.
fn block(state: StateId, tables: &Tables) -> Tag {
    let Some(block) = tables.states.block_of(state) else {
        return Tag::Compound(compound([("id", text(AIR))]));
    };
    let mut named = compound([("id", text(block.name()))]);
    let properties: Compound = block
        .properties()
        .iter()
        .filter_map(|property| {
            let value = block.value(state, property)?;
            Some((property.name().into(), text(value)))
        })
        .collect();
    if !properties.is_empty() {
        named.insert("properties", Tag::Compound(properties));
    }
    Tag::Compound(named)
}

/// Names and, for each place, the number of one.
#[derive(Debug, Default)]
struct Numbers {
    names: Vec<Tag>,
    /// Empty or as many as there are places; empty stands for the first name everywhere.
    places: Vec<u16>,
}

impl Numbers {
    fn of<T: Copy>(
        values: &[T],
        places: Option<&[u16; SECTION_BLOCKS]>,
        name: impl Fn(T) -> Tag,
    ) -> Self {
        let mut numbers = Self::default();
        let new: Vec<u16> = values
            .iter()
            .map(|value| numbers.of_name(name(*value)))
            .collect();
        numbers.places = places
            .into_iter()
            .flatten()
            .map(|place| new[usize::from(*place)])
            .collect();
        numbers
    }

    fn of_name(&mut self, name: Tag) -> u16 {
        let known = self.names.iter().position(|known| *known == name);
        let number = known.unwrap_or_else(|| {
            self.names.push(name);
            self.names.len() - 1
        });
        // There are at most as many as blocks in a section.
        u16::try_from(number).unwrap_or(0)
    }

    /// Numbers of equal length, at least so many bits, and none lies in two words.
    fn packed(self, least_bits: u32) -> Tag {
        let Self { names, places } = self;
        let mut packed = Compound::new();
        if names.len() > 1 {
            let bits = (names.len() - 1).bit_width().max(least_bits);
            let in_one = usize::try_from(u64::BITS / bits).unwrap_or(1);
            let words = places.chunks(in_one).map(|places| {
                let add = |word: u64, place: &u16| word << bits | u64::from(*place);
                places.iter().rev().fold(0, add).cast_signed()
            });
            packed.insert("data", Tag::LongArray(words.collect()));
        }
        packed.insert("palette", Tag::List(names));
        Tag::Compound(packed)
    }
}

/// Where players arrive: on the highest block in the middle, or on any if there is none.
#[derive(Debug)]
struct Spawn {
    middle: BlockPos,
    found: Option<BlockPos>,
    elsewhere: Option<BlockPos>,
}

impl Spawn {
    fn new(min: BlockPos, max: BlockPos) -> Self {
        let middle = |min: i32, max: i32| min.midpoint(max);
        Self {
            middle: BlockPos::new(middle(min.x, max.x), max.y, middle(min.z, max.z)),
            found: None,
            elsewhere: None,
        }
    }

    /// Looks at a section; those of a chunk come from the lowest to the highest.
    fn look(&mut self, at: SectionPos, blocks: &Section<StateId>, tables: &Tables) {
        use souledit_core::common::state::Fact;

        let is_middle = at.chunk() == self.middle.section().chunk();
        if !is_middle && self.elsewhere.is_some() {
            return;
        }
        let airs = tables.states.with_fact(Fact::Air);
        let set = blocks.blocks_where(|state| state != StateId::KEEP && !airs.contains(state));
        let mut last = None;
        for block in set.iter() {
            let at = at.block(block);
            if [at.x, at.z] == [self.middle.x, self.middle.z] {
                self.found = Some(at);
            }
            last = Some(at);
        }
        self.elsewhere = self.elsewhere.or(last);
    }

    fn place(&self) -> BlockPos {
        let on = self.found.or(self.elsewhere);
        on.map_or(self.middle, |on| BlockPos::new(on.x, on.y + 1, on.z))
    }
}

/// `level.dat`: creative, commands allowed.
fn level(title: Title<'_>, version: i32, spawn: BlockPos, now_ms: i64) -> Compound {
    let game = compound([
        ("Id", Tag::Int(version)),
        ("Name", text(title.game)),
        ("Series", text("main")),
        ("Snapshot", Tag::Byte(0)),
    ]);
    let packs = compound([
        ("Enabled", Tag::List(vec![text("vanilla")])),
        ("Disabled", Tag::List(Vec::new())),
    ]);
    let difficulty = compound([
        ("difficulty", text("easy")),
        ("hardcore", Tag::Byte(0)),
        ("locked", Tag::Byte(0)),
    ]);
    let spawn = compound([
        ("dimension", text("minecraft:overworld")),
        ("pos", Tag::IntArray(vec![spawn.x, spawn.y, spawn.z])),
        ("yaw", Tag::Float(0.0)),
        ("pitch", Tag::Float(0.0)),
    ]);
    let data = compound([
        ("version", Tag::Int(LEVEL)),
        ("DataVersion", Tag::Int(version)),
        ("Version", Tag::Compound(game)),
        ("LevelName", text(title.name)),
        ("GameType", Tag::Int(1)),
        ("allowCommands", Tag::Byte(1)),
        ("initialized", Tag::Byte(1)),
        ("LastPlayed", Tag::Long(now_ms)),
        ("Time", Tag::Long(0)),
        ("DataPacks", Tag::Compound(packs)),
        ("difficulty_settings", Tag::Compound(difficulty)),
        ("spawn", Tag::Compound(spawn)),
    ]);
    compound([("Data", Tag::Compound(data))])
}

/// How the rest of the world is made: not at all.
fn generation(version: i32) -> Compound {
    let layer = compound([("block", text(AIR)), ("height", Tag::Int(1))]);
    let settings = compound([
        ("biome", text(VOID)),
        ("features", Tag::Byte(0)),
        ("lakes", Tag::Byte(0)),
        ("layers", Tag::List(vec![Tag::Compound(layer)])),
        ("structure_overrides", Tag::List(Vec::new())),
    ]);
    let generator = compound([
        ("type", text("minecraft:flat")),
        ("settings", Tag::Compound(settings)),
    ]);
    let overworld = compound([
        ("type", text("minecraft:overworld")),
        ("generator", Tag::Compound(generator)),
    ]);
    let dimensions = compound([("minecraft:overworld", Tag::Compound(overworld))]);
    let data = compound([
        ("seed", Tag::Long(0)),
        ("generate_structures", Tag::Byte(0)),
        ("bonus_chest", Tag::Byte(0)),
        ("dimensions", Tag::Compound(dimensions)),
    ]);
    compound([
        ("DataVersion", Tag::Int(version)),
        ("data", Tag::Compound(data)),
    ])
}

#[cfg(test)]
mod tests {
    use souledit_core::common::nbt::read_named;
    use soulkit::pos::BlockIndex;

    use super::*;
    use crate::blank::{clip, tables};

    #[test]
    fn numbers_are_packed_from_the_lowest_bits_on() {
        let names = |count: usize| (0..count).map(|at| text(&at.to_string())).collect();
        let words = |numbers: Numbers, bits| {
            let Tag::Compound(mut packed) = numbers.packed(bits) else {
                panic!()
            };
            packed.remove("data")
        };
        let places = (0..64).map(|at| at % 3).collect();
        // Two bits for each of three names: 0, 1, 2, 0, 1, 2 …
        let numbers = Numbers {
            names: names(3),
            places,
        };
        let expected = [0x4924_9249_2492_4924_u64, 0x2492_4924_9249_2492];
        assert_eq!(
            words(numbers, 1),
            Some(Tag::LongArray(expected.map(u64::cast_signed).to_vec()))
        );
        // Five bits, twelve numbers in a word, four bits stay empty.
        let numbers = Numbers {
            names: names(17),
            places: vec![16; 13],
        };
        let expected = [0x0842_1084_2108_4210_u64, 16];
        assert_eq!(
            words(numbers, 4),
            Some(Tag::LongArray(expected.map(u64::cast_signed).to_vec()))
        );
        let one = Numbers {
            names: names(1),
            places: Vec::new(),
        };
        assert_eq!(words(one, 4), None);
    }

    /// The files of an archive by their names. They are not packed.
    fn files(archive: &[u8]) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut rest = archive;
        while let Some(head) = rest.strip_prefix(b"PK\x03\x04") {
            let length = u32::from_le_bytes(head[14..18].try_into().unwrap()) as usize;
            let name = usize::from(head[22]);
            let content = &head[26 + name..];
            let name = String::from_utf8(head[26..26 + name].to_vec()).unwrap();
            files.insert(name, content[..length].to_vec());
            rest = &content[length..];
        }
        files
    }

    /// The first chunk of a region file.
    fn first_chunk(region: &[u8]) -> Compound {
        let place = region[..1 << 12]
            .chunks(4)
            .find(|place| place[3] > 0)
            .unwrap();
        let at = u32::from_be_bytes([0, place[0], place[1], place[2]]) as usize * 4096;
        let packed = flate2::read::ZlibDecoder::new(&region[at + 5..]);
        read_named(packed, DATA).unwrap().1
    }

    #[test]
    fn a_plot_becomes_a_world() {
        let tables = tables();
        let folder = soulkit::testing::folder("world");
        let mut random = soulkit::testing::Rng::new(134);
        let clip = clip([5, 3, 9], &mut random, Some([1.5, 1.0, 1.5]));
        let path = folder.join("a.zip");
        let title = Title {
            name: "plot/world 1_2",
            game: "26.4.1",
        };
        save_world(&path, &clip, &tables, title, 5000).unwrap();
        let files = files(&std::fs::read(&path).unwrap());
        let names: Vec<_> = files.keys().map(|name| &**name).collect();
        let min = clip.bounds().min();
        let place = format!("r.{}.{}.mca", min.x >> 9, min.z >> 9);
        let at = |kind| format!("plot_world 1_2/{OVERWORLD}/{kind}/{place}");
        assert!(names.contains(&"plot_world 1_2/level.dat"), "{names:?}");
        assert!(names.contains(&"plot_world 1_2/data/minecraft/world_gen_settings.dat"));

        let chunk = first_chunk(&files[&at("region")]);
        assert_eq!(chunk.get("status"), Some(&text("minecraft:full")));
        let Some(Tag::List(sections)) = chunk.get("sections") else {
            panic!()
        };
        let Tag::Compound(section) = &sections[0] else {
            panic!()
        };
        let y = i8::try_from(min.y >> 4).unwrap();
        assert_eq!(section.get("Y"), Some(&Tag::Byte(y)));
        // Its lowest corner is the block of the clipboard, by its number in the section.
        let Some(Tag::Compound(blocks)) = section.get("block_states") else {
            panic!()
        };
        let (Some(Tag::List(palette)), Some(Tag::LongArray(words))) =
            (blocks.get("palette"), blocks.get("data"))
        else {
            panic!()
        };
        let mut content = SectionContent::keep(0);
        Tiles::new(&clip, &tables)
            .read(min.section(), &clip.bounds(), &mut content)
            .unwrap();
        for index in BlockIndex::all() {
            let at = index.get();
            let number = words[at / 16].cast_unsigned() >> (at % 16 * 4) & 15;
            let expected = block(content.blocks.get(index), &tables);
            assert_eq!(palette[usize::try_from(number).unwrap()], expected);
        }

        let being = first_chunk(&files[&at("entities")]);
        let Some(Tag::List(beings)) = being.get("Entities") else {
            panic!()
        };
        assert_eq!(beings.len(), 1);
    }
}
