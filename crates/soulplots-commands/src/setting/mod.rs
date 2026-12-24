//! What owners say about their plot, and what players switch for themselves.

use soulkit::command::run::Answer;
use soulkit::message::Message;
use soulplots_core::plot::Plot;

use crate::access::{self, Spot};
use crate::{Asker, Command, SoulPlots, begin, look};

soulkit::area! {
    Command: alias, desc, sethome, done, resume, toggle, chat, wea
}

pub use alias::{check as check_name, name_plot};
pub use sethome::NONE as NO_HOME;

/// Changes a plot if the sender owns it or has the permission for those of others.
fn change(
    caller: Asker<'_>,
    spot: Spot,
    admin: &'static str,
    done: &'static str,
    edit: impl FnOnce(&mut Plot) -> Result<(), Message>,
) -> Answer<SoulPlots> {
    let right = access::manage(caller, spot, admin)?;
    caller.own().change_plot(spot, right, edit)?;
    let id = begin::name(caller, spot);
    Ok(look::done(Message::new(done).arg(id)).into())
}

#[cfg(test)]
mod tests {
    use soulplots_core::flag;

    use crate::arrive::Goal;
    use crate::testing::{ANNA, BEN, Town, goes_to, lines, trips};

    #[test]
    fn a_name_is_set_with_and_without_the_word_and_removed() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        assert_eq!(
            lines("/plot alias set castle", &town.anna()),
            ["Plot 1;1 is called castle now."]
        );
        let shown = town.show(1, 1).unwrap();
        assert_eq!(shown.alias(), Some("castle"));
        assert_eq!(
            lines("/plot 1;1 setalias Tower", &town.anna()),
            ["Plot 1;1 is called Tower now."]
        );
        assert_eq!(
            goes_to(&town, "/plot visit tower", &town.anna()).unwrap(),
            "1;1"
        );
        assert_eq!(
            lines("/plot alias remove", &town.anna()),
            ["Plot 1;1 has no name any more."]
        );
        assert_eq!(
            lines("/plot alias remove", &town.anna()),
            ["The plot has no name."]
        );
    }

    #[test]
    fn a_name_that_means_something_else_is_refused() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let refused = [
            ("/plot alias", "Please type the name, too"),
            ("/plot alias ben", "ben is the name of a player"),
            ("/plot alias cleo", "cleo is the name of a player"),
            ("/plot alias 17", "A plot cannot be called 17"),
        ];
        for (line, why) in refused {
            let said = lines(line, &town.anna());
            assert!(said[0].starts_with(why), "{line}: {said:?}");
        }
        let long = format!("/plot alias {}", "a".repeat(50));
        assert_eq!(
            lines(&long, &town.anna()),
            ["A name has 1 to 49 characters."]
        );
        assert!(town.show(1, 1).unwrap().alias().is_none());
    }

    #[test]
    fn other_peoples_plots_need_the_permission_of_an_admin() {
        let town = Town::new();
        town.plot(1, 1, BEN);
        town.change(1, 1, |plot| plot.set_alias(Some("castle")).unwrap());
        for line in [
            "alias tower",
            "alias remove",
            "desc Nice",
            "desc",
            "sethome",
            "sethome none",
            "done",
            "continue",
        ] {
            let said = lines(&format!("/plot {line}"), &town.ordinary(1));
            assert!(
                said[0].starts_with("Plot 1;1 is not yours."),
                "{line}: {said:?}"
            );
        }
        assert_eq!(town.show(1, 1).unwrap().alias(), Some("castle"));
        assert_eq!(
            lines("/plot desc Nice", &town.anna()),
            ["Plot 1;1 has a new description."]
        );
    }

    #[test]
    fn a_description_is_shown_and_goes_without_a_text() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        lines("/plot desc A house by the sea", &town.anna());
        let info = lines("/plot info", &town.anna()).join("\n");
        assert!(info.contains("A house by the sea"), "{info}");
        assert_eq!(
            lines("/plot set desc", &town.anna()),
            ["Plot 1;1 has no description any more."]
        );
        let info = lines("/plot info", &town.anna()).join("\n");
        assert!(!info.contains("A house by the sea"), "{info}");
    }

    #[test]
    fn everybody_arrives_where_the_owner_stood() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        assert_eq!(
            lines("/plot sethome", &town.anna()),
            ["One arrives at plot 1;1 where you stand now."]
        );
        let home = town.show(1, 1).unwrap().more().unwrap().home.unwrap();
        assert_eq!((home.yaw, home.at[1]), (90.0, 64.0));
        let [trip] = &*trips("/plot home", &town.anna()) else {
            panic!("nobody goes anywhere");
        };
        let place = town.at(ANNA);
        let Goal::Column { at, height, .. } = &trip.to else {
            panic!("{:?}", trip.to);
        };
        let [x, z] = [place.x, place.z].map(f64::from);
        assert_eq!((*at, *height), ([x + 0.25, z + 0.5], Some(64.0)));
        assert!(lines("/plot sethome reset", &town.anna())[0].contains("the area says"));
        let more = town.show(1, 1).unwrap();
        assert!(more.more().is_none_or(|more| more.home.is_none()));

        town.plot(2, 2, ANNA);
        assert!(
            lines("/plot 2;2 sethome", &town.anna())[0].starts_with("Please stand on the plot")
        );
    }

    #[test]
    fn a_plot_is_done_once_and_goes_on() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        assert!(lines("/plot continue", &town.anna())[0].contains("not marked"));
        assert!(lines("/plot done", &town.anna())[0].starts_with("Plot 1;1 is marked as done."));
        assert!(lines("/plot submit", &town.anna())[0].contains("already"));
        // Done ones do not count here, so there is room for one more, but not for both.
        town.settings(|settings| settings.done.counts_towards_limit = false);
        assert_eq!(
            lines("/plot 5;5 claim", &town.ordinary(1)),
            ["Plot 5;5 is yours now."]
        );
        assert!(lines("/plot continue", &town.ordinary(1))[0].starts_with("You have 1 of 1"));
        assert!(lines("/plot continue", &town.ordinary(2))[0].contains("not marked as done any"));
        assert!(!town.show(1, 1).unwrap().flags.has(flag::DONE));
    }

    #[test]
    fn switches_turn_over_and_only_ones_own_are_shown() {
        let town = Town::new();
        assert_eq!(
            lines("/plot toggle", &town.ordinary(1)),
            ["Your switches", "chat: off", "time: on", "titles: on"]
        );
        assert_eq!(
            lines("/plot toggle titles", &town.ordinary(1)),
            ["titles is off for you now."]
        );
        assert_eq!(
            lines("/plot chat", &town.ordinary(1)),
            ["chat is on for you now."]
        );
        assert_eq!(
            lines("/plot wea", &town.anna()),
            ["worldedit is on for you now."]
        );
        assert!(lines("/plot toggle chatspy", &town.ordinary(1))[0].contains("permission"));
        let shown = lines("/plot toggle", &town.anna());
        assert_eq!(shown.len(), 7);
        assert_eq!(shown[1], "chat: on");
    }
}
