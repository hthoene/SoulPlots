//! Reads a database `PlotSquared` 7 has written, on a server where players used each feature.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::testing::folder;
use soulkit_protect::State;

use super::*;
use crate::backup::{Backups, Why};
use crate::blank;
use crate::flag::Reading;
use crate::grid::PlotId;
use crate::plot::{Plot, Role, Standing};
use crate::settings::{self, Areas, Presets, Settings};
use crate::store::{Closed, Plan as StorePlan, Store};
use crate::view::{Terrain, View};
use crate::work::shape_at;

const FILE: &[u8] = include_bytes!("tests/original.db");
const WORLDS: &str = "\
configuration_version: v5
worlds:
  p1: {plot: {size: 20}, road: {width: 1}}
  p2:
    plot: {size: 20, filling: 'STONE', auto_merge: true}
    road: {width: 2}
    flags: {pvp: true, explosion: maybe}
  p6: {plot: {size: 20, height: 62}, road: {width: 6}, economy: {use: true, prices: {claim: 30}}}
  pw: {plot: {size: 42}, road: {width: 7}}
  old: {generator: {type: AUGMENTED, terrain: ROAD}}
  odd: {generator: {type: AUGMENTED, terrain: LAVA}}
  world:
    generator: {plugin: PlotSquared, type: PARTIAL, terrain: NONE}
    plot: {size: 16, floor: andesite}
    road: {width: 5, offset: {x: 997, z: 997}}
    areas:
      yard-1;1-6;6: {road: {offset: {x: 997, z: 997}}, flags: {pvp: true}}
      wild--3;-3-0;0: {generator: {terrain: ALL}, plot: {size: 10}, road: {width: 0, offset: {x: 0, z: 0}}}
      ores-1;1-2;2: {generator: {terrain: ORE}, road: {offset: {x: 5000, z: 0}}}
      more-2;2-3;3: {}
      odd: {}
";
/// Whose plot world:yard;3;3 is.
const YARD: &str = "9d4bc358-e610-3d2f-8fb8-fa0add02c149";
const COMPONENTS: &str = "presets:\n- {component: floor, pattern: 'andesite', name: <red>Disco}\n";
const SETTINGS: &str = "\
auto-clear:
  task1: {threshold: 1, days: 7, confirmation: false, calibration: {air: 3}}
done: {restrict-building: true}
enabled-components: {plot-expiry: true}
limit: {max-plots: 5}
ratings: {categories: []}
nonsense: 1
";

/// The folder of the plugin, with the old one beside it.
fn plugins(name: &str) -> (PathBuf, PathBuf) {
    let all = folder(name);
    let (old, own) = (all.join("PlotSquared"), all.join("soulplots"));
    for folder in [old.join("config"), old.join("schematics/sub"), own.clone()] {
        fs::create_dir_all(folder).unwrap();
    }
    fs::write(old.join("storage.db"), FILE).unwrap();
    fs::write(old.join("config/worlds.yml"), WORLDS).unwrap();
    fs::write(old.join("config/settings.yml"), SETTINGS).unwrap();
    fs::write(old.join("config/components.yml"), COMPONENTS).unwrap();
    fs::write(old.join("schematics/sub/hut.schem"), b"hut").unwrap();
    let backups = old.join("backups/world;yard/3-3");
    // The second one is of somebody who had the plot before.
    let other = "00000000-0000-0000-0000-000000000001";
    for (owner, name) in [
        (YARD, "world;yard-3;3-1700000000000.schem"),
        (YARD, "notes.txt"),
        (other, "world;yard-3;3-1600000000000.schem"),
    ] {
        fs::create_dir_all(backups.join(owner)).unwrap();
        fs::write(backups.join(owner).join(name), b"kept").unwrap();
    }
    (old, own)
}

fn plan(old: &Path, own: &Path, view: &View) -> Plan {
    let settings = settings::load(own).0;
    let now = Now {
        settings: &settings,
        areas: &Areas::load(own, &settings.area_defaults, &[]),
        presets: &Presets::load(own).0,
        view,
        tables: &blank::tables(),
        now_ms: 0,
    };
    Plan::new(&Old::open(old).unwrap(), now).unwrap()
}

/// The plots of the plugin, with what waits, as its start has them.
fn started(own: &Path) -> (Store, Settings) {
    let staged = Staged::of(own);
    assert_eq!(staged.begin(), []);
    let settings = settings::load(own).0;
    let areas = Areas::load(own, &settings.area_defaults, &[]);
    assert_eq!(areas.problems(), []);
    let tables = blank::tables();
    let reading = Reading {
        states: Some(&tables.states),
        ..Reading::default()
    };
    let (planned, problems) = areas.plan(settings.common(), &reading);
    assert_eq!(problems, []);
    let store = Store::new(
        Arc::new(State::new(View::default())),
        own.to_owned(),
        |problem| panic!("{problem:?}"),
    );
    let all = StorePlan {
        areas: &planned,
        is_whole: true,
    };
    assert_eq!(store.load(&(), all, &reading), []);
    if staged.is_ready() {
        let new = staged.plots(&planned, &reading).unwrap();
        let put = store.change(&(), |view| Ok::<_, Closed>(merge(view, &new)));
        assert!(put.is_ok());
        store.finish(0).unwrap();
    }
    (store, settings)
}

fn plot<'a>(view: &'a View, area: &str, x: i32, z: i32) -> &'a Plot {
    let plots = &view.find(area).unwrap().1.plots;
    plots.get(plots.at(PlotId::new(x, z)).unwrap()).unwrap()
}

fn count(view: &View, area: &str) -> usize {
    view.find(area).unwrap().1.plots.len()
}

fn keys(problems: &[Problem]) -> Vec<&str> {
    problems.iter().map(|problem| &*problem.key).collect()
}

#[test]
fn everything_waits_for_the_next_start_and_is_there_then() {
    let (old, own) = plugins("import-whole");
    let new = plan(&old, &own, &View::default());
    assert_eq!(
        keys(&new.problems),
        [
            "nonsense",
            "auto-clear.task1",
            "worlds.p2.flags.explosion",
            "worlds.odd",
            "worlds.world.areas.odd",
            "worlds.world:more",
        ]
    );
    assert_eq!(new.settings["limit.max-plots"], "5");
    // Staff decide where a rule measures plots.
    let rule = |key: &str| {
        new.settings
            .get(&format!("auto-clear.task1.{key}"))
            .cloned()
    };
    let value = |text: &str| Some(text.to_owned());
    assert_eq!(rule("threshold"), value("1"));
    assert_eq!(rule("calibration.air"), value("3"));
    assert_ne!(rule("confirmation"), value("false"));
    assert_eq!(new.schematics.len(), 1);
    let all = ["p1", "p2", "p6", "pw", "world:yard"];
    assert_eq!(all.map(|name| count(&new.view, name)), [16, 14, 104, 1, 1]);
    assert!(!new.meets_plots() && !new.is_empty());
    assert_eq!(fs::read(old.join("storage.db")).unwrap(), FILE);

    let staged = Staged::of(&own);
    staged.write(&new, 0).unwrap();
    // Nothing counts before the start.
    assert_eq!(settings::load(&own).0, Settings::default());
    assert_eq!(staged.players().unwrap(), new.players);

    // A server that is killed right after its start makes up for it with the next one.
    for _ in 0..2 {
        let (store, settings) = started(&own);
        assert_eq!(settings.limit.max_plots, 5);
        let view = store.get();
        assert_eq!(all.map(|name| count(&view, name)), [16, 14, 104, 1, 1]);
        // The example has given way, and nothing is there twice.
        let presets = Presets::load(&own).0;
        assert_eq!(
            presets.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            ["disco"]
        );
        let joined = plot(&view, "p6", 8, 42);
        assert!(joined.is_merged());
        assert_eq!(joined, plot(&new.view, "p6", 8, 42));
        // Where the ground is the world's own there is nothing to compare.
        let unchecked = unchecked(&own);
        assert!(unchecked.contains("p6") && unchecked.contains("world:yard"));
        assert!(!unchecked.contains("world:wild"));
        let hut = own.join(&settings.paths.schematics).join("sub/hut.schem");
        assert_eq!(fs::read(hut).unwrap(), b"hut");
        let backups = Backups::new(own.join("backups"));
        let id = PlotId::new(3, 3);
        let list = backups.list("world:yard", id).unwrap();
        let [backup] = &list[..] else {
            panic!("{list:?}");
        };
        let (_, yard) = view.find("world:yard").unwrap();
        assert_eq!(backup.shape, shape_at(yard, id));
        assert_eq!(
            (backup.why, backup.made_ms),
            (Why::Imported, 1_700_000_000_000)
        );
        let file = backups.path("world:yard", id, &backup.file);
        assert_eq!(fs::read(file).unwrap(), b"kept");
    }
    staged.discard().unwrap();
    assert_eq!(count(&started(&own).0.get(), "p6"), 104);
}

#[test]
fn areas_inside_of_a_world_lie_where_they_were() {
    let (old, own) = plugins("import-partial");
    Staged::of(&own)
        .write(&plan(&old, &own, &View::default()), 0)
        .unwrap();
    let view = started(&own).0.get();
    let (_, yard) = view.find("world:yard").unwrap();
    assert_eq!(&*yard.world, "world");
    let grid = yard.plots.grid();
    assert_eq!(grid.plot(PlotId::new(1, 1)).min, [1000, 1000]);
    assert_eq!(grid.limits().max, PlotId::new(6, 6));
    assert!(yard.plots.at(PlotId::new(3, 3)).is_some());
    let areas = Areas::load(&own, &Settings::default().area_defaults, &[]);
    let [yard, wild] = ["world:yard", "world:wild"].map(|name| areas.get(name).unwrap());
    assert_eq!((yard.plot.size, &*yard.plot.floor), (16, "andesite"));
    assert_eq!(yard.flags["pvp"], "true");
    assert!(wild.is_wild() && wild.flags.is_empty());
    // Nobody has allowed that its ground is ever put back.
    assert!(!wild.generator.restore_terrain);
    let [ores, old] = ["world:ores", "old"].map(|name| areas.get(name).unwrap());
    assert_eq!(ores.generator.terrain, Terrain::Ore);
    assert!(old.is_augmented() && old.generator.terrain == Terrain::Road);
    assert_eq!(wild.generator.min, PlotId::new(-3, -3));

    // What is here already is not laid over.
    let text =
        "[worlds.\"world:town\".generator]\ntype = \"partial\"\nmin = \"15;15\"\nmax = \"25;25\"\n";
    let (old, own) = plugins("import-partial-taken");
    fs::write(own.join("worlds.toml"), text).unwrap();
    let new = plan(&old, &own, &View::default());
    assert!(keys(&new.problems).contains(&"worlds.world:yard"));
    assert!(new.view.find("world:yard").is_none() && new.view.find("world:wild").is_some());
}

#[test]
fn the_tables_with_swapped_names_are_read_the_right_way() {
    let (old, own) = plugins("import-members");
    let new = plan(&old, &own, &View::default());
    let joined = plot(&new.view, "p6", 8, 42);
    let everybody = joined.members.everybody();
    assert_eq!(everybody, Some(Role::Trusted));
    let owner = joined.lots()[0].owner();
    assert_eq!(joined.standing(owner), Standing::Owner);
}

#[test]
fn a_cluster_keeps_its_home_if_that_lies_in_it() {
    let (old, own) = plugins("import-cluster-home");
    // Its name and its home stand side by side in the file. It has 2 by 2 plots of 20 blocks.
    let at = FILE.windows(10).position(|part| part == b"CluDEFAULT");
    let at = at.unwrap() + 3;
    for (written, home) in [(b"9,63,45", Some([9.0, 63.0, 45.0])), (b"9,63,46", None)] {
        let mut file = FILE.to_vec();
        file[at..at + written.len()].copy_from_slice(written);
        fs::write(old.join("storage.db"), file).unwrap();
        let new = plan(&old, &own, &View::default());
        let (_, area) = new.view.find("p6").unwrap();
        let cluster = area.cluster("Clu").unwrap();
        assert_eq!(cluster.home.map(|home| home.at), home);
        let is_lost = new.lost.iter().any(|lost| {
            let text = format!("{:?}", lost.what);
            text.contains("import.cluster.home")
        });
        assert_eq!(is_lost, home.is_none());
    }
}

#[test]
fn what_is_here_stays() {
    let (old, own) = plugins("import-again");
    fs::write(own.join("config.toml"), "limit.max-plots = 9\n").unwrap();
    let first = plan(&old, &own, &View::default());
    assert!(keys(&first.problems).contains(&"limit.max-plots"));
    Staged::of(&own).write(&first, 0).unwrap();
    let (store, settings) = started(&own);
    assert_eq!(settings.limit.max_plots, 9);
    let given_up = store.change(&(), |view| {
        let (number, _) = view.find("pw").ok_or(Closed)?;
        let area = view.area_mut(number).ok_or(Closed)?;
        let plot = area.plots.iter().next().map(|(number, _)| number);
        area.plots
            .remove(plot.ok_or(Closed)?)
            .map(|_| ())
            .map_err(|_| Closed)
    });
    assert!(given_up.is_ok());

    let again = plan(&old, &own, &store.get());
    assert!(again.meets_plots());
    assert!(again.areas.iter().all(|area| area.settings.is_none()));
    assert_eq!(again.settings.len(), 0);
    assert_eq!(again.presets, Presets::default());
    let all = ["p1", "p2", "p6", "pw"];
    assert_eq!(all.map(|name| count(&again.view, name)), [0, 0, 0, 1]);

    // Its plots would lie in other places.
    let worlds = WORLDS.replace("size: 42", "size: 40");
    fs::write(old.join("config/worlds.yml"), worlds).unwrap();
    let other = plan(&old, &own, &store.get());
    assert!(keys(&other.problems).contains(&"worlds.pw"));
    assert!(other.view.find("pw").is_none());
}

#[test]
fn a_database_in_use_changes_nothing() {
    let (old, own) = plugins("import-journal");
    fs::write(old.join("storage.db-journal"), b"half").unwrap();
    let settings = Settings::default();
    let now = Now {
        settings: &settings,
        areas: &Areas::read(&own, &settings.area_defaults, &[]),
        presets: &Presets::default(),
        view: &View::default(),
        tables: &blank::tables(),
        now_ms: 0,
    };
    let problems = Plan::new(&Old::open(&old).unwrap(), now).unwrap_err();
    let what = Message::new("import.database.journal").arg("-journal");
    assert_eq!(problems[0].what, what);
}
