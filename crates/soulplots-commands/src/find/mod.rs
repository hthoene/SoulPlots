//! Finding and visiting plots, and finding one's way in the plugin.

pub mod own;

use crate::Command;

soulkit::area! { Command: info, list, visit, home, middle, near, target, caps, help, plugin }

#[cfg(test)]
mod tests {
    use soulkit::testing::type_line;
    use soulplots_core::flag::{self, Flag, Value};
    use soulplots_core::grid::{Grid, PlotId, Side};
    use soulplots_core::plot::Role;

    use crate::testing::{ANNA, BEN, CLEO, Town, english, goes_to, lines, trips};
    use crate::{COMMANDS, Effect};

    /// Anna's are 1;1, the older one, and 4;4 with the name Castle, Ben's is 2;1, and Cleo's 3;3.
    fn town() -> Town {
        let town = Town::new();
        for (x, z, owner) in [(1, 1, ANNA), (4, 4, ANNA), (2, 1, BEN), (3, 3, CLEO)] {
            town.plot(x, z, owner);
        }
        town.change(4, 4, |plot| plot.set_alias(Some("Castle")).unwrap());
        town
    }

    fn set(town: &Town, x: i32, z: i32, flag: Flag, is_on: bool) {
        town.change(x, z, |plot| {
            assert!(plot.flags.set(flag, Value::Switch(is_on)));
        });
    }

    #[test]
    fn a_plot_is_found_by_id_name_and_owner() {
        let town = town();
        for (line, goal) in [
            ("/plot home", "1;1"),
            ("/plot h last", "4;4"),
            ("/plot home -1", "4;4"),
            ("/plot home 2", "4;4"),
            ("/plot home world 2", "4;4"),
            ("/plot home castle", "4;4"),
            ("/plot home 4;4", "4;4"),
            ("/plot visit castle", "4;4"),
            ("/plot tp 3;3", "3;3"),
            ("/plot v world;3;3", "3;3"),
            ("/plot visit 7;7", "7;7"),
            ("/plot visit Ben", "2;1"),
            ("/plot visit cleo world", "3;3"),
            ("/plot visit Anna 2", "4;4"),
            ("/plot visit Anna world n", "4;4"),
        ] {
            let found = goes_to(&town, line, &town.anna());
            assert_eq!(found.as_deref(), Some(goal), "{line}");
        }
        for (line, told) in [
            ("/plot home 3", "The number is too high, the last one is 2."),
            ("/plot home 3;3", "None of your plots is 3;3."),
            ("/plot home tower", "None of your plots is tower."),
            (
                "/plot visit Dora",
                "There is neither a plot nor a player called Dora.",
            ),
        ] {
            assert_eq!(lines(line, &town.anna()), [told], "{line}");
        }
    }

    #[test]
    fn a_merged_plot_counts_once() {
        let town = town();
        town.plot(1, 2, CLEO);
        town.edit(|area| {
            area.plots.join(PlotId::new(1, 1), Side::South).unwrap();
        });
        assert_eq!(
            goes_to(&town, "/plot visit Cleo last", &town.anna()).unwrap(),
            "3;3"
        );
        assert_eq!(
            goes_to(&town, "/plot visit Cleo 1", &town.anna()).unwrap(),
            "1;1"
        );
        town.settings(|settings| settings.teleport.visit_merged_owners = false);
        assert_eq!(
            goes_to(&town, "/plot visit Cleo 1", &town.anna()).unwrap(),
            "3;3"
        );
    }

    #[test]
    fn who_may_not_visit_reads_why() {
        let town = town();
        let typed = |line: &str| lines(line, &town.ordinary(1));
        town.change(2, 1, |plot| {
            plot.members.put(ANNA, Role::Denied).unwrap();
        });
        set(&town, 3, 3, flag::UNTRUSTED_VISIT, false);
        assert_eq!(typed("/plot visit Ben"), ["You are denied on plot 2;1."]);
        assert_eq!(typed("/plot 2;1 middle"), ["You are denied on plot 2;1."]);
        assert_eq!(
            typed("/plot visit 3;3"),
            ["Strangers cannot visit plot 3;3."]
        );
        assert_eq!(
            goes_to(&town, "/plot visit 3;3", &town.anna()).unwrap(),
            "3;3"
        );
        let anna = town.ordinary(1).without("soulplots.visit.unowned");
        assert_eq!(
            lines("/plot visit 8;8", &anna),
            ["You may not do that. You would need the permission soulplots.visit.unowned."]
        );
        town.edit(|area| area.is_open = false);
        assert!(typed("/plot visit 3;3")[0].starts_with("The plots here cannot be read"));
        assert!(typed("/plot home")[0].starts_with("You have no plot yet"));
    }

    #[test]
    fn who_has_to_wait_is_told() {
        let town = town();
        town.settings(|settings| settings.teleport.delay = 5);
        let anna = town.anna().without("soulplots.teleport.delay.bypass");
        assert_eq!(lines("/plot middle", &anna), ["Stand still for 5 seconds."]);
        assert_eq!(trips("/plot middle", &anna)[0].delay, 5);
        assert_eq!(trips("/plot middle", &town.anna())[0].delay, 0);
    }

    #[test]
    fn info_shows_everything_or_one_part() {
        let town = town();
        town.change(1, 1, |plot| {
            plot.members.put(CLEO, Role::Trusted).unwrap();
            plot.members.set_everybody(Some(Role::Denied));
        });
        set(&town, 1, 1, flag::PVP, true);
        assert_eq!(
            lines("/plot info", &town.anna()),
            [
                "Plot 1;1",
                "Plot: 1;1",
                "Name: none",
                "Owner: Anna",
                "Biome: minecraft:plains",
                "Size: 10 x 10 blocks",
                "You may build: yes",
                "Owner last seen: now",
                "Flags: pvp=true",
                "Trusted: Cleo",
                "Added: none",
                "Denied: everybody",
                "Rating: none",
                "Description: none",
                "Claimed: 01/01/1970 00:00",
            ]
        );
        assert_eq!(
            lines("/plot info alias 4;4", &town.anna()),
            ["Name: Castle"]
        );
        assert_eq!(
            lines("/plot 3;3 i seen", &town.anna()),
            ["Owner last seen: 01/02/1970 00:00"]
        );
        assert_eq!(
            lines("/plot i 7;7", &town.console()),
            ["Plot 7;7 has no owner."]
        );
        set(&town, 3, 3, flag::HIDE_INFO, true);
        let hidden = "The owner of this plot does not want to show anything about it.";
        assert_eq!(lines("/plot info owner 3;3", &town.anna()), [hidden]);
        assert_eq!(
            lines("/plot info owner 3;3 -f", &town.anna()),
            ["Owner: Cleo"]
        );
    }

    #[test]
    fn lists_have_what_was_asked_for() {
        let town = town();
        town.change(2, 1, |plot| {
            plot.members.put(ANNA, Role::Added).unwrap();
        });
        town.plot(5, 5, 99);
        let typed = |line: &str| lines(line, &town.anna()).split_off(1);
        let castle = "4;4 · Castle · owner: Anna";
        for (line, found) in [
            ("/plot list mine", vec!["1;1 · owner: Anna", castle]),
            ("/plot l shared", vec!["2;1 · owner: Ben"]),
            ("/plot find cleo", vec!["3;3 · owner: Cleo"]),
            ("/plot list fuzzy cAs", vec![castle]),
            ("/plot list fuzzy 2;", vec!["2;1 · owner: Ben"]),
            ("/plot list unknown", vec!["5;5 · owner: unknown, 00000000"]),
        ] {
            assert_eq!(typed(line), found, "{line}");
        }
        assert_eq!(typed("/plot list world").len(), 5);
        assert_eq!(typed("/plot list unowned 2")[0], "1;2 · no owner");
        assert_eq!(
            lines("/plot list forsale", &town.anna()),
            ["There are no such plots."]
        );
        assert_eq!(
            lines("/plot list mine castle", &town.anna()),
            ["castle is too much here."]
        );
        let anna = town.anna().without("soulplots.list.player");
        assert!(lines("/plot list Ben", &anna)[0].ends_with("soulplots.list.player."));
        assert!(!lines("/plot list", &town.console())[0].contains("mine"));
    }

    #[test]
    fn expired_plots_are_listed_until_somebody_keeps_them() {
        let town = town();
        let line = "/plot list expired";
        assert_eq!(
            lines(line, &town.anna()),
            ["Plots do not expire on this server."]
        );
        town.finds(&[(3, 3), (2, 1), (8, 8)]);
        assert_eq!(
            lines(line, &town.anna())[1..],
            ["2;1 · owner: Ben", "3;3 · owner: Cleo"]
        );
        town.change(2, 1, |plot| {
            assert!(plot.flags.set(flag::KEEP, Value::Forever));
        });
        assert_eq!(lines(line, &town.anna())[1..], ["3;3 · owner: Cleo"]);
        let anna = town.anna().without("soulplots.list.expired");
        assert!(lines(line, &anna)[0].ends_with("soulplots.list.expired."));
    }

    #[test]
    fn near_names_who_else_is_on_the_plot() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        assert_eq!(
            lines("/plot near", &town.anna()),
            ["Nobody else is on this plot."]
        );
        town.stand(BEN, 1, 1);
        let near = lines("/plot near", &town.anna());
        assert!(near[0].ends_with("Ben"), "{near:?}");
        town.hide(BEN);
        assert_eq!(
            lines("/plot near", &town.anna()),
            ["Nobody else is on this plot."]
        );
    }

    #[test]
    fn a_compass_points_to_a_plot_of_this_world() {
        let town = town();
        let points = |line: &str| match type_line(COMMANDS, line, &town.anna(), &english()).effect {
            Some(Effect::Point { who: ANNA, at, .. }) => at,
            _ => panic!("{line}: {:?}", lines(line, &town.anna())),
        };
        let grid = Grid::new(10, 4, None).unwrap();
        let middle = |x, z| grid.middle(PlotId::new(x, z)).map(|n| f64::from(n) + 0.5);
        assert_eq!(points("/plot target 7;-7"), middle(7, -7));
        // Not the one she stands on, and nobody owns 1;2.
        assert_eq!(points("/plot target Nearest"), middle(2, 1));
        town.stand(ANNA, 4, 3);
        assert_eq!(points("/plot target nearest"), middle(3, 3));
        assert_eq!(
            lines("/plot target 3;3", &town.anna()),
            ["Your compass points to plot 3;3 now."]
        );
        town.clear_world();
        assert_eq!(
            lines("/plot target world;3;3", &town.anna()),
            [
                "Plot 3;3 is in another world, and compasses point only to places in the world you are in."
            ]
        );
    }

    #[test]
    fn caps_show_what_there_is_and_what_may_be() {
        let town = Town::new();
        town.plot(1, 1, BEN);
        assert!(lines("/plot caps", &town.ordinary(1))[0].contains("permission"));
        town.change(1, 1, |plot| {
            assert!(plot.flags.set(flag::MOB_CAP, Value::Whole(20)));
        });
        let caps = lines("/plot caps", &town.anna());
        assert_eq!(caps.len(), 7);
        assert!(caps[2].contains("mob-cap") && caps[2].contains('4') && caps[2].contains("20"));
    }
}
