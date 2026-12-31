use soulplots_core::grid::PlotId;
use soulplots_core::view::Terrain;
use soulplots_core::work::Order;

use crate::arrive::Goal;
use crate::testing::{ANNA, BEN, Town, confirmed, lines, trips};

#[test]
fn a_world_comes_from_answers_and_defaults() {
    let town = Town::new();
    let typed = |line: &str| lines(line, &town.anna());
    let asked = typed("/plot setup");
    assert_eq!(asked[0], "Setting up an area · question 1 of 19");
    assert!(
        asked[2].ends_with("normal, augmented, partial"),
        "{asked:?}"
    );
    let asked = typed("/plot setup 0");
    assert!(asked[1].starts_with("How many blocks long"), "{asked:?}");
    assert_eq!(asked[2], "As it is now: 42");
    // Whoever types a wrong answer is asked the same again.
    typed("/plot setup huge");
    assert_eq!(
        typed("/plot setup 30")[0],
        "Setting up an area · question 3 of 19"
    );
    assert_eq!(typed("/plot setup back")[2], "As it is now: 30");
    let asked = typed("/plot setup defaults");
    assert_eq!(asked[0], "Setting up an area · question 19 of 19");
    assert!(typed("/plot setup world")[0].starts_with("There is a world world"));
    assert!(typed("/plot setup a:b")[0].starts_with("A name consists"));
    let trips = trips("/plot setup fields", &town.anna());
    let world = "fields".into();
    assert_eq!(trips[0].to, Goal::Spawn { world });
    let written = town.written();
    assert!(written.contains("[worlds.fields.plot]"), "{written}");
    assert!(written.contains("size = 30"), "{written}");
    assert!(!written.contains("min = "), "{written}");
    assert_eq!(town.done(), []);
    assert_eq!(typed("/plot setup cancel"), ["Nothing is being set up."]);
}

#[test]
fn a_height_that_does_not_fit_is_asked_again() {
    let town = Town::new();
    let typed = |line: &str| lines(line, &town.anna());
    typed("/plot setup normal");
    typed("/plot setup 30");
    // It would fit if the last question had another answer.
    typed("/plot setup 400");
    assert!(typed("/plot setup stome")[0].starts_with("Cannot be read as blocks"));
    typed("/plot setup defaults");
    let told = typed("/plot setup fields");
    assert_eq!(
        told[0],
        "plot.height: Must be a whole number from -63 to 319."
    );
    assert_eq!(told[1], "Setting up an area · question 3 of 19");
    assert_eq!(town.written(), "");
}

#[test]
fn an_area_inside_a_world_is_asked_for_its_place_and_confirmed() {
    let town = Town::new();
    town.clear_world();
    let typed = |line: &str| lines(line, &town.anna());
    typed("/plot setup partial");
    assert!(typed("/plot setup defaults")[0].starts_with("Nobody has said yet"));
    for answer in ["town", "-1;0", "2;1"] {
        typed(&format!("/plot setup {answer}"));
    }
    assert!(typed("/plot setup ores")[0].contains("road"));
    typed("/plot setup none");
    typed("/plot setup defaults");
    assert_eq!(typed("/plot setup moon"), ["No world moon is loaded."]);
    let asked = typed("/plot setup world");
    assert!(
        asked[0].starts_with(
            "Lay the area world:town with 8 plots, from -1;0 to 2;1, into the world? \
             Everything from -98, -49 to 97, 48,"
        ),
        "{asked:?}"
    );
    assert_eq!(town.written(), "");
    let done = "The area world:town is there. Its ground is being made.";
    let told = confirmed("/plot setup world", &town.anna());
    assert_eq!(told.last().unwrap(), done);
    let view = town.view();
    let (_, area) = view.find("world:town").unwrap();
    assert_eq!(&*area.world, "world");
    assert_eq!(area.plots.grid().limits().min, PlotId::new(-1, 0));
    assert!(area.locks.by(PlotId::new(0, 0)).is_some());
    assert!(town.written().contains("[worlds.\"world:town\".generator]"));
    assert_eq!(town.done(), [Order::Ground]);
}

#[test]
fn one_line_and_two_corners_make_an_area() {
    let town = Town::new();
    town.clear_world();
    let typed = |line: &str| lines(line, &town.anna());
    assert!(typed("/plot area create pos1")[0].starts_with("No area has been named yet."));
    assert!(typed("/plot area create world:a colour=red")[0].starts_with("There is no colour"));
    assert_eq!(
        typed("/plot world create world:a size=0"),
        ["size: Must be a whole number from 1 to 1000000."]
    );
    let told = typed("/plot world create world:a size=10 gap=0 terrain=3 height=70 restore=false");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(typed("/plot area create pos2")[0].starts_with("The first corner is missing"));
    town.put(ANNA, 25, 9);
    assert!(typed("/plot area create pos1")[0].starts_with("The first corner is at 25, 9."));
    town.put(ANNA, -1, 10);
    let asked = confirmed("/plot area create pos2", &town.anna());
    assert!(
        asked[0].ends_with("over the ground from -1, 9 to 28, 18? The ground stays as it is."),
        "{asked:?}"
    );
    assert_eq!(asked.last().unwrap(), "The area world:a is there.");
    assert_eq!(town.done(), []);
    let view = town.view();
    let (number, area) = view.find("world:a").unwrap();
    assert_eq!(area.rules.terrain, Terrain::All);
    // There is room beside it, but not in it.
    town.select("cuboid minecraft:overworld 0,0,0 5,5,5");
    typed("/plot area create world:b size=10 gap=0");
    assert_eq!(
        typed("/plot area create selection"),
        ["There are plots of the area world:a in this place already."]
    );
    town.select("cuboid minecraft:overworld 29,0,0 41,5,5");
    let asked = typed("/plot area create selection");
    assert!(
        asked[0].contains("with 2 plots, from 1;1 to 2;1"),
        "{asked:?}"
    );

    // Nothing brings back ground nobody knows.
    town.put(ANNA, 5, 12);
    town.change_in(number, |area| {
        let plot = soulplots_core::plot::Plot::new(PlotId::new(1, 1), ANNA, 0);
        area.plots.insert(plot).unwrap();
    });
    assert!(typed("/plot clear")[0].starts_with("The ground of this area is not put back"));
    assert!(typed("/plot area regen")[0].starts_with("The ground of this area"));
    assert_eq!(
        typed("/plot delete"),
        ["Plot world:a;1;1 is given up. What is built on it stays."]
    );
}

#[test]
fn only_roads_are_laid_into_a_landscape() {
    let town = Town::new();
    town.clear_world();
    town.select("cuboid minecraft:overworld 0,0,0 27,5,13");
    let typed = |line: &str| lines(line, &town.anna());
    typed("/plot area create world:a size=10 gap=4 terrain=road");
    let told = confirmed("/plot area create selection", &town.anna());
    assert!(told[0].contains("The plots stay as they are."), "{told:?}");
    assert_eq!(
        told.last().unwrap(),
        "The area world:a is there. Its roads are being laid."
    );
    assert_eq!(
        town.view().find("world:a").unwrap().1.rules.terrain,
        Terrain::Road
    );
    let done = town.done();
    let is_road = |order: &Order| matches!(order, Order::Roads { .. });
    assert!(
        done.iter().any(is_road) && done.iter().all(is_road),
        "{done:?}"
    );
}

#[test]
fn a_landscape_comes_back_unless_the_area_was_made_without() {
    let town = Town::new();
    town.clear_world();
    town.select("cuboid minecraft:overworld 0,0,0 19,5,9");
    let typed = |line: &str| lines(line, &town.anna());
    typed("/plot area create world:a size=10 gap=0 terrain=all");
    let told = confirmed("/plot area create selection", &town.anna());
    assert!(
        told[0].contains("the landscape of the world comes back"),
        "{told:?}"
    );
    assert!(
        town.written().contains("restore_terrain = true"),
        "{}",
        town.written()
    );
    assert_eq!(town.done(), []);
    let (number, _) = town.view().find("world:a").unwrap();
    town.put(ANNA, 5, 5);
    town.change_in(number, |area| {
        let plot = soulplots_core::plot::Plot::new(PlotId::new(1, 1), ANNA, 0);
        area.plots.insert(plot).unwrap();
    });
    assert!(
        typed("/plot area info")[3..]
            .contains(&"Clearing a plot brings back the landscape.".to_owned())
    );
    confirmed("/plot clear", &town.anna());
    assert_eq!(town.done(), [Order::Clear]);
}

#[test]
fn a_whole_world_can_have_a_landscape() {
    let town = Town::new();
    town.clear_world();
    let typed = |line: &str| lines(line, &town.anna());
    let told = typed("/plot area create fields type=augmented terrain=road size=9");
    assert_eq!(told, ["The area fields is there."]);
    let (_, area) = town
        .view()
        .find("fields")
        .map(|(n, a)| (n, a.rules.clone()))
        .unwrap();
    assert!(area.is_augmented && area.terrain == Terrain::Road);
    town.edit(|area| area.name = "other".into());
    // One that is loaded already changes with its next start.
    let told = typed("/plot area create world type=augmented terrain=ore");
    assert!(
        told[0].starts_with("The area world is there. New chunks"),
        "{told:?}"
    );
    // It is asked for its ground, but for no place in the world.
    let asked = typed("/plot setup augmented");
    assert!(
        asked[1].starts_with("What ground does it have?"),
        "{asked:?}"
    );
}

#[test]
fn a_new_world_needs_a_free_name_and_a_landscape_the_native_build() {
    let town = Town::new();
    let typed = |line: &str| lines(line, &town.console());
    assert_eq!(
        typed("/plot area create fields terrain=ore"),
        [
            "Only an area of the kind \"augmented\" or \"partial\" can have something of a landscape."
        ]
    );
    assert!(typed("/plot area create world:a")[0].contains("player"));
    assert_eq!(
        typed("/plot area create fields size=9"),
        ["The area fields is there."]
    );
    assert_eq!(
        typed("/plot area create Fields"),
        ["There is an area Fields already."]
    );
    town.without_chunks();
    let native = ["Roads and plots in a landscape need the native package of SoulPlots."];
    assert_eq!(typed("/plot area create other type=augmented"), native);
    assert_eq!(lines("/plot setup augmented", &town.anna()), native);
    assert_eq!(
        typed("/plot area create other"),
        ["The area other is there."]
    );
}

#[test]
fn areas_are_listed_and_described() {
    let town = Town::new();
    town.clear_world();
    town.put(ANNA, 500, 0);
    let typed = |line: &str| lines(line, &town.anna());
    typed("/plot area create world:a size=10 gap=4");
    typed("/plot area create pos1");
    town.put(ANNA, 540, 0);
    confirmed("/plot area create pos2", &town.anna());
    assert_eq!(
        typed("/plot area regen"),
        ["Work is still running in this area. Wait until it is done."]
    );
    town.done();
    let (number, _) = town.view().find("world:a").unwrap();
    town.change_in(number, |area| {
        let plot = soulplots_core::plot::Plot::new(PlotId::new(2, 1), BEN, 0);
        area.plots.insert(plot).unwrap();
    });
    assert_eq!(
        typed("/plot area list"),
        [
            "Areas: 2",
            "world · plots with an owner: 0",
            "world:a · plots with an owner: 1"
        ]
    );
    assert_eq!(
        typed("/plot area info"),
        [
            "Area world:a",
            "Kind: partial, ground: none",
            "It has 4 plots, from 1;1 to 4;1.",
            "Claimed: 1, that is 25%",
            "Size of a plot: 10, width of the road: 4, height of the floor: 62",
            "Floor: minecraft:grass_block, below it: minecraft:stone, biome: minecraft:forest",
            "Wall: minecraft:stone, on top of it: minecraft:stone_slab, of claimed plots: \
             minecraft:sandstone_slab, road: minecraft:quartz_block",
        ]
    );
    assert_eq!(
        typed("/plot area info world")[3],
        "Claimed: 0. There is no end to its plots."
    );
    let asked = confirmed("/plot area regen", &town.anna());
    assert!(
        asked[0].contains("also on the 1 plots with an owner"),
        "{asked:?}"
    );
    assert_eq!(town.done(), [Order::Ground]);
    let to = |line: &str| trips(line, &town.anna()).remove(0).to;
    assert!(matches!(to("/plot area tp world"), Goal::Spawn { .. }));
    let Goal::Column { at, .. } = to("/plot area tp world:a") else {
        panic!("no column");
    };
    // On the road at plot 2;1, which begins at 514.
    assert!((514.0..524.0).contains(&at[0]) && at[1] < 0.0, "{at:?}");
}

#[test]
fn a_selection_becomes_a_plot_with_the_ground_that_is_there() {
    let town = Town::new();
    town.clear_world();
    let typed = |line: &str| lines(line, &town.anna());
    assert!(typed("/plot area single shop")[0].starts_with("Nothing is selected."));
    town.select("other sphere");
    assert!(typed("/plot area single shop")[0].starts_with("Only a box can become a plot"));
    town.select("cuboid minecraft:overworld 0,64,0 1000,64,0");
    assert_eq!(
        typed("/plot area single shop"),
        ["You have selected 1001 x 1 blocks. A single plot has at most 1000 along each side."]
    );
    town.select("cuboid minecraft:overworld 9,90,-3 -10,70,8");
    assert!(typed("/plot area single a:b")[0].starts_with("A name consists"));
    let told = typed("/plot area single shop");
    assert!(
        told[0].starts_with("The plot world:shop is there."),
        "{told:?}"
    );
    assert_eq!(town.done(), [Order::Note]);
    let written = town.written();
    for line in [
        "type = \"single\"",
        "size = 20",
        "depth = 12",
        "height = 70",
    ] {
        assert!(written.contains(line), "{written}");
    }
    assert_eq!(
        typed("/plot area single shop"),
        ["There is an area world:shop already."]
    );
    assert_eq!(
        typed("/plot area single other"),
        ["There are plots of the area world:shop in this place already."]
    );

    let view = town.view();
    let (number, area) = view.find("world:shop").unwrap();
    let all = area.plots.grid().extent().unwrap();
    assert_eq!((all.min, all.max), ([-10, -3], [9, 8]));
    town.put(ANNA, -10, 8);
    assert!(typed("/plot auto")[0].starts_with("There is only a single plot here."));
    typed("/plot claim");
    town.done();
    let unnoted = "The ground this plot had before is not written down yet";
    for line in ["/plot clear", "/plot delete", "/plot area regen"] {
        let told = typed(line);
        assert!(told[0].starts_with(unnoted), "{line}: {told:?}");
    }
    assert_eq!(
        typed("/plot area info")[1],
        "Kind: single. The ground it had before is not written down yet."
    );
    // An admin takes the ground as it is now.
    assert!(typed("/plot import agree world:shop")[0].contains("is being written down"));
    assert_eq!(town.done(), [Order::Note]);

    town.change_in(number, |area| area.is_unsure = false);
    assert_eq!(
        typed("/plot area info"),
        [
            "Area world:shop",
            "Kind: single. The ground it had before is kept.",
            "Claimed: 1",
            "Size: 20 x 12, height of the floor: 70",
        ]
    );
    let to = trips("/plot area tp world:shop", &town.anna()).remove(0).to;
    assert!(
        matches!(to, Goal::Column { at: [x, z], height: Some(y), .. }
            if (x, y, z) == (0.5, 71.0, 2.5)),
        "{to:?}"
    );
    for (line, answer) in [
        ("/plot merge all", "This is a single plot."),
        ("/plot set wall stone", "The plots here have no wall"),
        ("/plot crs", "This area has no roads."),
        ("/plot debugroadregen plot", "This area has no roads."),
        ("/plot regenallroads world:shop", "This area has no roads."),
    ] {
        let told = typed(line);
        assert!(told[0].starts_with(answer), "{line}: {told:?}");
    }
    assert_eq!(town.done(), []);
    let told = confirmed("/plot area regen", &town.anna());
    assert!(
        told[0].contains("as it was before it became one"),
        "{told:?}"
    );
    assert_eq!(town.done(), [Order::Ground]);
    confirmed("/plot clear", &town.anna());
    assert_eq!(town.done(), [Order::Clear]);
    confirmed("/plot delete", &town.anna());
    assert_eq!(town.done(), [Order::Delete]);
}

#[test]
fn an_area_becomes_a_template_and_another_area() {
    let town = Town::new();
    let typed = |line: &str| lines(line, &town.console());
    let told = typed("/plot template export moon");
    assert!(told[0].contains("moon"), "{told:?}");
    let told = typed("/plot template import fields nothing");
    assert!(
        told[0].starts_with("There is no template nothing."),
        "{told:?}"
    );
    assert!(typed("/plot template import fields ../x")[0].starts_with("This cannot be"));

    assert_eq!(
        typed("/plot area create fields size=20 gap=6"),
        ["The area fields is there."]
    );
    assert_eq!(
        typed("/plot template export fields"),
        ["Area fields is the template fields now. Copy its folder to other servers."]
    );
    assert!(typed("/plot template import world:a fields")[0].contains("whose name has no colon"));
    typed("/plot template import meadows fields");
    let written = town.written();
    let (_, new) = written.split_once("[worlds.meadows.plot]").unwrap();
    assert!(new.contains("size = 20"), "{written}");
}

#[test]
fn the_first_area_waits_for_the_blocks() {
    let first = |lines_of: &[&str]| {
        let town = Town::new();
        town.clear_world();
        town.forget_blocks();
        for line in lines_of {
            let told = lines(line, &town.anna());
            assert!(!told[0].contains("cannot be read"), "{line}: {told:?}");
        }
        town.written()
    };
    let written = first(&["/plot area create fields main=dirt"]);
    assert!(written.contains("[worlds.fields"), "{written}");
    first(&["/plot area create world:a", "/plot area create pos1"]);
    first(&["/plot setup", "/plot setup 0"]);
}
