//! Which of the original's settings are ours. Most have the same name, so each finds its value by
//! itself, also one that comes with a later version; the tables here say the rest.

use soulkit::files::Problem;
use soulkit::foreign::{Entry, Foreign, Names, Value, values, with};
use soulkit::message::Message;

use crate::flag::{self, Flag, Reading};
use crate::grid::PlotId;
use crate::settings::{AreaKind, AreaSettings, FILE, Settings, TERRAIN};

/// Nothing to choose here.
const OURS: &str = "import.setting.always";
/// Of Paper, or for another plugin.
const PAPER: &str = "import.setting.paper";
/// Blocks are written in one way.
const BLOCKS: &str = "import.setting.blocks";
/// Files stay on the server.
const FILES: &str = "import.setting.files";
/// Somebody else is asked for names.
const PLAYERS: &str = "import.setting.players";
/// It may come.
const LATER: &str = "import.setting.later";

/// How `settings.yml` differs from `config.toml`. What stands in `others` and comes with a later
/// version is found there first.
const SETTINGS: Names = Names {
    renamed: &[("timeformat.date-format", "timeformat.time-format")],
    others: &[
        ("platform", "Bukkit", OURS),
        ("debug", "true", OURS),
        ("high-frequency-listener", "true", OURS),
        ("redstone.detect-invalid-edge-pistons", "false", OURS),
        ("uuid.offline", "false", PLAYERS),
        ("uuid.force-lowercase", "false", PLAYERS),
        ("uuid.uuid-cache-size", "100000", PLAYERS),
        ("uuid.background-limit", "200", PLAYERS),
        ("uuid.impromptu-service-mojang-api", "true", PLAYERS),
        ("uuid.impromptu-limit", "300", PLAYERS),
        ("uuid.non-blocking-timeout", "3000", PLAYERS),
        ("uuid.blocking-timeout", "10", PLAYERS),
        ("uuid.legacy-database-support", "true", PLAYERS),
        ("uuid.unknown-as-default", "true", PLAYERS),
        ("uuid.background-caching-enabled", "true", PLAYERS),
        ("uuid.service-paper", "true", PLAYERS),
        ("uuid.service-luckperms", "true", PLAYERS),
        ("uuid.service-bukkit", "true", PLAYERS),
        ("uuid.service-essentialsx", "true", PLAYERS),
        ("enabled-components.database", "true", OURS),
        ("enabled-components.events", "true", OURS),
        ("enabled-components.commands", "true", OURS),
        ("enabled-components.update-notifications", "false", OURS),
        ("enabled-components.persistent-meta", "true", OURS),
        ("enabled-components.rating-cache", "true", OURS),
        ("enabled-components.worldedit-restrictions", "true", LATER),
        ("enabled-components.external-placeholders", "true", OURS),
        ("enabled-components.persistent-road-regen", "true", OURS),
        ("enabled-components.component-presets", "true", LATER),
        ("enabled-components.default-locale", "en", OURS),
        ("enabled-components.per-user-locale", "false", OURS),
        (
            "enabled-components.extended-username-completion",
            "true",
            PLAYERS,
        ),
        ("enabled-components.use-mvdwapi", "true", PAPER),
        ("enabled-components.database-purger", "false", OURS),
        ("enabled-components.worlds", "false", OURS),
        // `aliases` looks at it.
        ("enabled-components.tab-completed-aliases", "[…]", OURS),
        ("paths.templates", "templates", LATER),
        (
            "web.url",
            "https://schem.intellectualsites.com/plots/",
            FILES,
        ),
        ("web.legacy-webinterface", "false", FILES),
        (
            "arkitektonika.backend-url",
            "https://api.schematic.cloud/",
            FILES,
        ),
        (
            "arkitektonika.download-url",
            "https://api.schematic.cloud/download/{key}",
            FILES,
        ),
        (
            "arkitektonika.delete-url",
            "https://api.schematic.cloud/delete/{key}",
            FILES,
        ),
        ("ratings.block-0", "brown_wool", LATER),
        ("ratings.block-1", "red_wool", LATER),
        ("ratings.block-2", "orange_wool", LATER),
        ("ratings.block-3", "yellow_wool", LATER),
        ("ratings.block-4", "lime_wool", LATER),
        ("ratings.block-5", "cyan_wool", LATER),
        ("ratings.block-6", "blue_wool", LATER),
        ("ratings.block-7", "purple_wool", LATER),
        ("ratings.block-8", "magenta_wool", LATER),
        ("teleport.sized-based", "true", OURS),
        ("tab-completions.cache-expiration", "15", OURS),
        ("queue.initial-batch-size", "5", BLOCKS),
        ("queue.lighting-mode", "1", BLOCKS),
        ("queue.update-edges", "true", BLOCKS),
        ("paper-components.paper-listeners", "true", PAPER),
        ("paper-components.cancel-chunk-spawn", "true", LATER),
        ("paper-components.player-projectile", "true", PAPER),
        ("paper-components.spawner-spawn", "true", LATER),
        ("paper-components.creature-spawn", "true", LATER),
        ("paper-components.tile-entity-check", "true", PAPER),
        ("paper-components.async-tab-completion", "false", PAPER),
        ("fawe-components.fawe-hook", "true", BLOCKS),
        ("fawe-components.cuboids", "true", BLOCKS),
        ("fawe-components.clear", "true", BLOCKS),
        ("fawe-components.copy-and-swap", "true", BLOCKS),
        ("fawe-components.set-biome", "true", BLOCKS),
        ("chat.click-event-actions-to-remove", "[…]", OURS),
        ("updatechecker.poll-rate", "360", OURS),
        ("updatechecker.notify-once", "true", OURS),
    ],
    defaults: &[
        // Ours is lower, and light.
        ("queue.max-iteration-time", "30"),
        ("timeformat.time-format", "yyyy-MM-dd HH:mm:ss z"),
    ],
    silent: &[],
    only_main: &[],
};

/// How an area of `worlds.yml` differs from one of `worlds.toml`.
const AREA: Names = Names {
    renamed: &[],
    others: &[
        ("world.component_below_bedrock", "false", LATER),
        ("generator.plugin", "PlotSquared", OURS),
    ],
    defaults: &[("schematic.file", "null")],
    silent: &[],
    only_main: &[],
};

/// A rule by which plots expire.
const EXPIRY: Names = Names {
    renamed: &[],
    others: &[],
    defaults: &[],
    silent: &[],
    only_main: &[],
};

/// The names of the first word the original has by itself.
const ALIASES: [&str; 11] = [
    "plot",
    "plots",
    "p",
    "plotsquared",
    "plot2",
    "p2",
    "ps",
    "2",
    "plotme",
    "plotz",
    "ap",
];
/// Checksums of the lists of blocks `/plot set` refuses, as versions of the original write them. Ours
/// means the same and also has the blocks that came later.
const LISTS: [u32; 1] = [0x086f_dbfc];

/// Our settings as the original's `settings.yml` has them, on top of those that are there. What
/// somebody has set here already stays, and is told.
pub(super) fn settings(old: &Foreign, now: &Settings, lost: &mut Vec<Problem>) -> Settings {
    let mut wanted = old
        .clone()
        .without(&["auto-clear"])
        .over(now, &SETTINGS, lost);
    if is_known_list(old) {
        wanted
            .general
            .invalid_blocks
            .clone_from(&now.general.invalid_blocks);
    }
    aliases(old, lost);
    expiry(old, &mut wanted, lost);
    keep_own(now, &wanted, lost)
}

/// The rules by which plots expire. What is measured of a plot is not quite the same here, so staff
/// decide where a rule asks for that.
fn expiry(old: &Foreign, wanted: &mut Settings, lost: &mut Vec<Problem>) {
    let tasks = old.part("auto-clear");
    for task in tasks.entries() {
        let part = tasks.part(&task.key);
        let mut rule = part.over(&wanted.auto_clear_defaults, &EXPIRY, lost);
        if rule.threshold >= 0 {
            rule.confirmation = true;
            let what = Message::new("import.setting.threshold");
            lost.push(tasks.problem(&task.key, task.line, what));
        }
        if rule != wanted.auto_clear_defaults {
            wanted.auto_clear.change(&task.key, |own| *own = rule);
        }
    }
}

/// The wanted settings, except where somebody has set something else than the default already.
fn keep_own(now: &Settings, wanted: &Settings, lost: &mut Vec<Problem>) -> Settings {
    let (own, usual) = (values(now), values(&Settings::default()));
    let mut kept = wanted.clone();
    for (key, value) in values(wanted) {
        let own = own.get(&key);
        let own = own.filter(|own| **own != value && Some(*own) != usual.get(&key));
        let Some(own) = own else { continue };
        // It was read from a file like this.
        kept = with(&kept, &key, own).unwrap_or(kept);
        lost.push(Problem {
            key,
            ..Problem::of(FILE, Message::new("import.setting.own").arg(value))
        });
    }
    kept
}

/// Whether the list of blocks is one nobody has changed.
fn is_known_list(old: &Foreign) -> bool {
    let Some(Value::List(list)) = old.get(&["general", "invalid-blocks"]) else {
        return false;
    };
    let names = list.iter().filter_map(Value::text);
    LISTS.contains(&crc32fast::hash(
        names.collect::<Vec<_>>().join("\n").as_bytes(),
    ))
}

/// Tells of names for `/plot` that somebody has added.
fn aliases(old: &Foreign, lost: &mut Vec<Problem>) {
    let key = "tab-completed-aliases";
    let part = old.part("enabled-components");
    let Some(Entry {
        line,
        value: Value::List(list),
        ..
    }) = part.entries().iter().find(|entry| entry.key == key)
    else {
        return;
    };
    let new = list.iter().filter_map(Value::text);
    let new: Vec<_> = new.filter(|name| !ALIASES.contains(name)).collect();
    if !new.is_empty() {
        let what = Message::new("import.setting.aliases").arg(new.join(", "));
        lost.push(part.problem(key, *line, what));
    }
}

/// An area of the original.
#[derive(Clone, Debug, PartialEq)]
pub struct OldArea {
    /// Its name here, `world` or `world:name`.
    pub name: String,
    /// Its settings.
    pub settings: AreaSettings,
}

/// The areas of a `worlds.yml`. `base` holds where one says nothing.
pub fn areas(
    old: &Foreign,
    base: &AreaSettings,
    reading: &Reading<'_>,
    lost: &mut Vec<Problem>,
) -> Vec<OldArea> {
    let mut areas = Vec::new();
    let worlds = old.part("worlds");
    for world in worlds.entries() {
        let part = worlds.part(&world.key);
        let kind = part.get(&["generator", "type"]).and_then(Value::text);
        let kind = kind.unwrap_or("NORMAL").to_ascii_uppercase();
        match &*kind {
            "NORMAL" => {
                let own = part.without(&["areas", "generator"]);
                areas.push(OldArea {
                    name: world.key.clone(),
                    settings: area(&own, base, reading, lost),
                });
            }
            "AUGMENTED" => {
                let own = part.without(&["areas"]);
                if let Some(terrain) = strange_terrain(&[&own]) {
                    let what = Message::new("import.area.terrain").arg(terrain);
                    lost.push(worlds.problem(&world.key, world.line, what));
                    continue;
                }
                let mut settings = area(&own, base, reading, lost);
                settings.generator.r#type = AreaKind::Augmented;
                areas.push(OldArea {
                    name: world.key.clone(),
                    settings,
                });
            }
            "PARTIAL" => areas.extend(partial(&world.key, &part, base, reading, lost)),
            _ => {
                let what = Message::new("import.area.kind").arg(kind);
                lost.push(worlds.problem(&world.key, world.line, what));
            }
        }
    }
    areas
}

/// The areas inside of a world. What stands at the world holds for all of them.
fn partial(
    world: &str,
    old: &Foreign,
    base: &AreaSettings,
    reading: &Reading<'_>,
    lost: &mut Vec<Problem>,
) -> Vec<OldArea> {
    let mut found = Vec::new();
    let areas = old.part("areas");
    if areas.is_empty() {
        lost.push(old.problem("areas", 0, Message::new("import.area.none")));
        return found;
    }
    let common = area(&old.clone().without(&["areas"]), base, reading, lost);
    for entry in areas.entries() {
        let own = areas.part(&entry.key);
        let mut leave_out = |what| lost.push(areas.problem(&entry.key, entry.line, what));
        let Some((name, min, max)) = limits(&entry.key) else {
            leave_out(Message::new("import.area.name"));
            continue;
        };
        if let Some(terrain) = strange_terrain(&[&own, old]) {
            leave_out(Message::new("import.area.terrain").arg(terrain));
            continue;
        }
        let mut settings = area(&own, &common, reading, lost);
        settings.generator.r#type = AreaKind::Partial;
        (settings.generator.min, settings.generator.max) = (min, max);
        found.push(OldArea {
            name: format!("{world}:{name}"),
            settings,
        });
    }
    found
}

/// What the first of these that says something has for its ground, if nobody knows that. It must not
/// become another ground.
fn strange_terrain(parts: &[&Foreign]) -> Option<String> {
    let terrain = parts.iter().find_map(|part| {
        let terrain = part.get(&["generator", "terrain"]).and_then(Value::text);
        terrain.map(str::to_owned)
    });
    terrain.filter(|terrain| TERRAIN.parse(terrain).is_err())
}

/// The name of an area inside of a world, with its lowest and its highest plot: `yard-1;1-6;6`. The
/// numbers can be below 0.
fn limits(key: &str) -> Option<(&str, PlotId, PlotId)> {
    // Everything before a `-`, and everything behind it.
    let split = |text| str::match_indices(text, '-').map(|(at, _)| (&text[..at], &text[at + 1..]));
    split(key).find_map(|(name, ids)| {
        let is_name = !name.is_empty() && !name.contains([':', ';']);
        let mut ends = split(ids).filter(|_| is_name);
        ends.find_map(|(min, max)| Some((name, PlotId::parse(min)?, PlotId::parse(max)?)))
    })
}

/// The settings of one area.
fn area(
    old: &Foreign,
    base: &AreaSettings,
    reading: &Reading<'_>,
    lost: &mut Vec<Problem>,
) -> AreaSettings {
    let mut area = old.over(base, &AREA, lost);
    // The original takes names of blocks in capitals as well.
    for blocks in [
        &mut area.plot.filling,
        &mut area.plot.floor,
        &mut area.plot.biome,
        &mut area.wall.filling,
        &mut area.wall.block,
        &mut area.wall.block_claimed,
        &mut area.road.block,
    ] {
        *blocks = blocks.to_lowercase();
    }
    let line = |key: &str| {
        let entry = old.entries().iter().find(|entry| entry.key == key);
        entry.map_or(0, |entry| entry.line)
    };
    // A wrong value would close the whole area. One nobody knows may be that of a plugin.
    for (key, line, flags) in [
        ("flags", line("flags"), &mut area.flags),
        ("road.flags", line("road"), &mut area.road.flags),
    ] {
        flags.retain(|name, text| {
            let flag = Flag::find(name);
            let is_right =
                flag.is_none_or(|flag| flag::Value::parse(flag.kind(), text, reading).is_ok());
            if !is_right || flag.is_none() {
                let what = match flag {
                    Some(_) => Message::new("import.area.flag").arg(text.as_str()),
                    None => Message::new("import.plot.flag").arg(name.as_str()),
                };
                lost.push(old.problem(&format!("{key}.{name}"), line, what));
            }
            is_right
        });
    }
    area
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_is_called_with_its_plots() {
        let id = PlotId::new;
        for (key, wanted) in [
            ("yard-1;1-6;6", Some(("yard", id(1, 1), id(6, 6)))),
            ("yard--3;-2--1;6", Some(("yard", id(-3, -2), id(-1, 6)))),
            ("my-yard-2-0;0-1;1", Some(("my-yard-2", id(0, 0), id(1, 1)))),
            ("yard", None),
            ("yard-1;1", None),
            ("-1;1-6;6", None),
            ("a;b-1;1-6;6", None),
        ] {
            assert_eq!(limits(key), wanted, "{key}");
        }
    }
}
