//! What players say about each other's plots: ratings and comments.

mod inboxes;
mod rating;
pub mod score;
mod vote;

use crate::Command;

soulkit::area! { Command: rate, like, dislike, comment, inbox }

#[cfg(test)]
mod tests {
    use soulplots_core::flag::{self, Value};
    use soulplots_core::plot::Rating;

    use crate::testing::{ANNA, BEN, CLEO, Town, goes_to, lines};

    #[test]
    fn a_plot_is_rated_once_and_not_by_its_owner() {
        let town = Town::new();
        town.plot(1, 1, BEN);
        assert_eq!(
            lines("/plot rate 8", &town.anna()),
            ["You have rated plot 1;1: 8"]
        );
        assert_eq!(
            lines("/plot rate 9", &town.anna()),
            ["You have already rated plot 1;1."]
        );
        assert_eq!(
            lines("/plot rate 9", &town.ben()),
            ["You cannot rate your own plot."]
        );
        for wrong in ["0", "11", "5,5", "good"] {
            let said = lines(&format!("/plot rate {wrong}"), &town.anna());
            assert!(
                said[0].starts_with("Possible are numbers from 1 to 10"),
                "{said:?}"
            );
        }
        assert!(lines("/plot rate", &town.anna())[0].contains("already"));
        let info = lines("/plot info", &town.anna()).join("\n");
        assert!(info.contains('8'), "{info}");
        assert!(lines("/plot rate purge", &town.ordinary(1))[0].contains("permission"));
        assert_eq!(
            lines("/plot rate purge", &town.anna()),
            ["Plot 1;1 has no ratings any more."]
        );
        assert_eq!(lines("/plot rate", &town.anna()).len(), 1);
        assert!(lines("/plot rate", &town.anna())[0].contains("from 1 to 10"));
        assert!(lines("/plot like", &town.anna())[0].contains("/plot rate"));
    }

    #[test]
    fn a_menu_asks_for_each_category() {
        let town = Town::new();
        town.plot(1, 1, BEN);
        town.settings(|settings| {
            settings.ratings.categories = vec!["Idea".to_owned(), "Detail".to_owned()];
        });
        let menu = lines("/plot rate", &town.anna());
        assert_eq!(menu.len(), 10);
        assert_eq!(menu[0], "How good is it? Idea");
        assert_eq!(menu[1], "minecraft:brown_wool /plot 1;1 rate 0 0 of 8");
        let menu = lines("/plot 1;1 rate 3", &town.anna());
        assert_eq!(menu[0], "How good is it? Detail");
        assert_eq!(menu[9], "minecraft:magenta_wool /plot 1;1 rate 3,8 8 of 8");
        assert_eq!(
            lines("/plot 1;1 rate 3,8", &town.anna()),
            ["You have rated plot 1;1: 3, 8"]
        );
    }

    #[test]
    fn only_plots_that_are_done_are_rated_if_the_settings_say_so() {
        let town = Town::new();
        town.plot(1, 1, BEN);
        town.settings(|settings| settings.done.required_for_ratings = true);
        assert!(lines("/plot rate 5", &town.anna())[0].contains("not marked as done"));
        town.change(1, 1, |plot| {
            assert!(plot.flags.set(flag::DONE, Value::Moment(1)));
        });
        assert!(lines("/plot rate 5", &town.anna())[0].starts_with("You have rated"));
    }

    #[test]
    fn the_best_plots_come_first_and_each_only_until_it_is_rated() {
        let town = Town::new();
        town.settings(|settings| settings.ratings.use_likes = true);
        for x in 2..=4 {
            town.plot(x, 1, BEN);
        }
        for (x, points) in [(3, 10), (4, 1)] {
            town.change(x, 1, |plot| {
                plot.edit_more(|more| {
                    more.ratings.push(Rating {
                        player: CLEO,
                        points: [points].into(),
                    });
                });
            });
        }
        assert_eq!(
            goes_to(&town, "/plot like next", &town.anna()).unwrap(),
            "3;1"
        );
        assert_eq!(
            lines("/plot 3;1 like", &town.anna()),
            ["You like plot 3;1."]
        );
        assert_eq!(
            goes_to(&town, "/plot like next", &town.anna()).unwrap(),
            "2;1"
        );
        town.stand(ANNA, 2, 1);
        assert_eq!(
            goes_to(&town, "/plot dislike next", &town.anna()).unwrap(),
            "4;1"
        );
        assert_eq!(
            lines("/plot dislike", &town.anna()),
            ["You do not like plot 2;1."]
        );
        lines("/plot 4;1 dislike", &town.anna());
        assert_eq!(
            lines("/plot like next", &town.anna()),
            ["There is no other plot you could still rate."]
        );
        assert!(lines("/plot rate 5", &town.anna())[0].contains("/plot like"));
    }

    #[test]
    fn what_is_written_to_an_owner_only_they_read() {
        let town = Town::new();
        town.plot(1, 1, BEN);
        assert_eq!(
            lines("/plot comment owner Nice roof!", &town.ordinary(1)),
            ["Your comment on plot 1;1 was left."]
        );
        lines("/plot comment public Hello", &town.ordinary(1));
        assert!(lines("/plot inbox owner", &town.ordinary(1))[0].contains("permission"));
        assert!(lines("/plot inbox public clear", &town.ordinary(1))[0].contains("permission"));
        let public = lines("/plot inbox public", &town.ordinary(1));
        assert!(public[1].ends_with("Anna: Hello"), "{public:?}");

        let ben = town.ben();
        assert_eq!(lines("/plot inbox", &ben)[1], "owner: 1, new: 1");
        let owner = lines("/plot inbox owner", &ben);
        assert_eq!(owner[1], "#1 Anna: Nice roof!");
        assert_eq!(lines("/plot inbox", &town.ben())[1], "owner: 1");
        assert!(lines("/plot inbox owner delete", &ben)[0].contains("number"));
        assert_eq!(
            lines("/plot inbox owner delete 2", &ben),
            ["There is no comment with this number."]
        );
        assert_eq!(
            lines("/plot inbox owner delete 1", &ben),
            ["Deleted comments: 1"]
        );
        assert_eq!(
            lines("/plot inbox owner", &town.ben()),
            ["Nobody has written anything here."]
        );
        assert_eq!(town.show(1, 1).unwrap().more().unwrap().comments.len(), 1);
    }
}
