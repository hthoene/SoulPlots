//! Schematics of roads and plots, and those that are put on plots.

use souledit_core::clipboard::{Clipboard, Filter, HeldClipboard};
use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::world::OldWorld as _;
use soulkit::pos::BlockIndex;

use super::*;
use crate::blank::{Base, Designs, clip};
use crate::grid::Plan;

/// The ids of beings and where they stand.
fn beings(ground: &mut Ground) -> Vec<(u128, [i64; 3])> {
    let mut all: Vec<_> = ground
        .world
        .all_entities()
        .iter()
        .map(|being| {
            #[allow(
                clippy::cast_possible_truncation,
                reason = "near the middle of the world"
            )]
            let pos = being.pos.map(|at| (at * 100.0).round() as i64);
            (being.uuid, pos)
        })
        .collect();
    all.sort_unstable();
    all
}

/// Everything that is looked at.
fn all(grid: &Grid) -> Plan {
    let [low, high] = edges(grid);
    Plan {
        min: [low; 2],
        max: [high; 2],
    }
}

/// A ground with schematics, and with a being at each side of the plots.
fn designed(size: u32, road: u32, random: &mut Rng) -> Ground {
    let mut ground = Ground::new(size, road);
    let [plot, wide] = [size, road].map(u32::cast_signed);
    let designs = Designs {
        sideroad: Some(clip([wide, 3, plot], random, Some([0.5, 1.0, 1.5]))),
        intersection: Some(clip([wide, 2, wide], random, None)),
        plot: Some(clip([plot, 4, plot], random, Some([1.5, 1.0, 1.5]))),
        ..Designs::default()
    };
    let mut settings = AreaSettings::default();
    settings.plot.size = size;
    settings.road.width = road;
    settings.plot.height = FLOOR;
    settings.wall.height = FLOOR;
    settings.road.height = FLOOR;
    settings.world.min_gen_height = 0;
    settings.world.max_gen_height = 20;
    let blank = Blank::new("a", &settings, &ground.tables).unwrap();
    let blank = blank.with_designs("a", &designs, &ground.tables).unwrap();
    ground.blank = Arc::new(blank);
    let part = all(ground.blank.grid());
    for chunk in part.between(0, 0).chunks() {
        let mut new: Vec<_> = SECTIONS.map(SectionContent::keep).collect();
        for section in &mut new {
            let at = chunk.section(section.y);
            ground.blank.fill(at, &BlockSet::FULL, section);
        }
        ground.world.write(chunk, &new).unwrap();
    }
    for being in ground.blank.beings(&part, |_| true) {
        ground.world.add_entity(&being).unwrap();
    }
    ground
}

fn done(ground: &mut Ground, work: WorkNo, random: &mut Rng) {
    // Once cut off, then from its start.
    ground.go(work, 1, random);
    assert!(ground.go(work, usize::MAX, random));
    ground.view.end_work(work).unwrap();
}

fn roads(ground: &mut Ground) -> WorkNo {
    let part = all(ground.blank.grid());
    let made = ground.view.make_roads(ground.area, &[part], 20, None);
    assert_eq!(made, Ok(1));
    // Not a second time while it waits.
    assert_eq!(
        ground.view.make_roads(ground.area, &[part], 20, None),
        Ok(0)
    );
    ground.view.works().iter().last().unwrap().0
}

#[test]
fn roads_made_anew_are_as_the_plots_ask_for() {
    let grounds = [(4, 1), (4, 3), (11, 6), (11, 7)];
    side_by_side((1250..).zip(grounds), |(seed, (size, road))| {
        let mut random = Rng::new(seed);
        let mut ground = Ground::new(size, road);
        for _ in 0..8 {
            step(&mut ground, &mut random);
        }
        let mut road = Vec::new();
        ground.each(|at| {
            let is_plot = match ground.plots().find(at.x, at.z) {
                Some((_, crate::set::Place::Plot(_))) => true,
                _ => {
                    ground.blank.grid().is_wall(at.x, at.z) || {
                        let part = ground.blank.grid().find(at.x, at.z);
                        matches!(part, Some((_, crate::grid::Part::Plot)))
                    }
                }
            };
            if !is_plot {
                road.push(at);
            }
        });
        for at in road {
            if random.below(3) == 0 {
                let state = ground.state(["air", "andesite"][random.below(2) as usize]);
                ground.world.set_state(at, state);
            }
        }
        let work = roads(&mut ground);
        ground.finish(work, &mut random);
    });
}

#[test]
fn ground_with_schematics_is_as_before_when_all_plots_are_gone() {
    let mut random = Rng::new(1251);
    for (size, road) in [(4, 3), (11, 6)] {
        let mut ground = designed(size, road, &mut random);
        let area = ground.area;
        let before = (ground.content(), beings(&mut ground));
        assert!(before.1.len() > 9);
        for _ in 0..25 {
            let [x, z] = [0; 2].map(|_: i32| random.below(IDS.cast_unsigned()).cast_signed());
            let id = id(x, z);
            let Some(plot) = ground.plots().at(id) else {
                let plots = &mut ground.view.area_mut(area).unwrap().plots;
                plots.insert(Plot::new(id, 7, 0)).unwrap();
                let work = ground.view.frame(area, &[id], None).unwrap();
                done(&mut ground, work, &mut random);
                continue;
            };
            let side = Side::ALL[random.below(4) as usize];
            let mut view = ground.view.clone();
            let work = match random.below(5) {
                0..=2 => view.merge(area, &[(id, side)], true, None),
                3 => view.clear(area, plot, None),
                _ => view.unlink(area, plot, true, None),
            };
            let Ok(work) = work else { continue };
            ground.view = view;
            done(&mut ground, work, &mut random);
            let now = beings(&mut ground);
            let work = roads(&mut ground);
            done(&mut ground, work, &mut random);
            assert_eq!(beings(&mut ground), now);
        }
        while !ground.plots().is_empty() {
            let (plot, _) = ground.plots().iter().next().unwrap();
            let work = ground.view.delete(area, plot, None).unwrap();
            done(&mut ground, work, &mut random);
        }
        assert_eq!(ground.content(), before.0);
        assert_eq!(beings(&mut ground), before.1);
    }
}

#[test]
fn a_schematic_is_cut_off_at_the_edges_of_its_plot() {
    let mut random = Rng::new(1252);
    for size in [[6, 3, 14], [30, 21, 9]] {
        let mut ground = Ground::new(11, 7);
        let area = ground.area;
        let plots = &mut ground.view.area_mut(area).unwrap().plots;
        for id in [id(0, 0), id(1, 0)] {
            plots.insert(Plot::new(id, 7, 0)).unwrap();
        }
        plots.join(id(0, 0), Side::East).unwrap();
        let plot = plots.at(id(0, 0)).unwrap();
        let schematic = clip(size, &mut random, Some([1.5, 1.0, 1.5]));
        ground.schematic = Some((Arc::clone(&schematic), Base::Floor));
        let before = ground.content();
        let asked = Asked {
            by: None,
            now_ms: 1,
        };
        let work = ground.view.paste(area, plot, "a.schem", asked).unwrap();
        done(&mut ground, work, &mut random);
        assert_eq!(ground.world.all_entities().len(), 1);
        // As tall as the area, it begins at the bottom.
        let low = if size[1] == 21 { 0 } else { FLOOR };
        let corner = ground.blank.grid().plot(id(0, 0)).min;
        let tile = tile(&schematic, &ground.tables);
        for (at, state, ..) in before {
            let place = [at.x - corner[0], at.y - low, at.z - corner[1]];
            let is_on_plot = matches!(
                ground.plots().find(at.x, at.z),
                Some((_, crate::set::Place::Plot(_)))
            );
            let is_in = is_on_plot && (0..3).all(|axis| (0..size[axis]).contains(&place[axis]));
            let expected = if is_in { tile(place) } else { state };
            assert_eq!(ground.world.state(at), Some(expected), "{at:?}");
        }
    }
}

/// The blocks of a clipboard by their place in it.
fn tile(clip: &Arc<Clipboard>, tables: &Tables) -> impl Fn([i32; 3]) -> StateId {
    let held = HeldClipboard::new(Arc::clone(clip));
    let tile = held.tile(&tables.states, Filter::default());
    move |at| {
        let block = BlockIndex::at(0, 0, 0);
        let mut new = SectionContent::keep(0);
        let set = [block].into_iter().collect();
        tile.fill(&at.map(|at| [at; 16]), &set, &mut new).unwrap();
        new.blocks.get(block)
    }
}
