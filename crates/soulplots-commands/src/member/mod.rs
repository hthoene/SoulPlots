//! Who may build on a plot, and who has to stay outside.

pub mod listing;
pub mod out;

use crate::Command;

soulkit::area! { Command: trust, add, deny, remove, kick, leave }

#[cfg(test)]
mod tests {
    use soulplots_core::plot::Role;

    use crate::testing::{ANNA, BEN, CLEO, Town, lines, trips};

    fn town() -> Town {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        town.plot(2, 1, BEN);
        town
    }

    #[test]
    fn a_player_stands_in_one_list() {
        let town = town();
        let typed = |line: &str| lines(line, &town.ordinary(2));
        assert_eq!(
            typed("/plot trust Ben,Cleo"),
            ["Trusted: Ben, Cleo on plot 1;1"]
        );
        assert_eq!(town.list(1, 1, Role::Trusted), [BEN, CLEO]);
        assert_eq!(
            typed("/plot add Cleo,Anna"),
            ["Added: Cleo on plot 1;1", "Owns the plot: Anna"]
        );
        assert_eq!(town.list(1, 1, Role::Trusted), [BEN]);
        assert_eq!(typed("/plot add Cleo"), ["Already added: Cleo"]);
        assert_eq!(typed("/plot add Cleo,Dora")[0], "No player is called Dora.");
        assert_eq!(
            typed("/plot untrust Cleo,*"),
            ["Removed: Cleo from the lists of plot 1;1", "On no list: *"]
        );
        assert_eq!(town.list(1, 1, Role::Added), [0; 0]);
    }

    #[test]
    fn a_list_is_as_long_as_the_permission_says() {
        let town = town();
        assert_eq!(
            lines("/plot trust Ben", &town.ordinary(0)),
            [
                "You cannot put anybody on this list. You would need the permission \
              soulplots.trust.1."
            ]
        );
        assert_eq!(
            lines("/plot deny Ben,Cleo", &town.ordinary(1)),
            [
                "This list can have no more entries than 1. You would need the permission \
              soulplots.deny.2."
            ]
        );
        assert_eq!(town.list(1, 1, Role::Denied), [0; 0]);
        let anna = town.ordinary(1).without("soulplots.add.everyone");
        assert!(lines("/plot add *", &anna)[0].ends_with("soulplots.add.everyone."));
        assert_eq!(
            lines("/plot add *", &town.ordinary(1)),
            ["Added: * on plot 1;1"]
        );
    }

    #[test]
    fn only_owners_and_admins_change_the_lists() {
        let town = town();
        for name in ["trust", "add", "deny", "remove", "kick"] {
            let line = format!("/plot 2;1 {name} Cleo");
            let told = lines(&line, &town.ordinary(5));
            let needed = format!(
                "Plot 2;1 is not yours. You would need the permission \
                                  soulplots.admin.command.{name}."
            );
            assert_eq!(told, [needed]);
        }
        assert_eq!(
            lines("/plot 2;1 trust Cleo", &town.anna()),
            ["Trusted: Cleo on plot 2;1"]
        );
        assert_eq!(
            lines("/plot 3;1 trust Cleo", &town.anna()),
            ["Plot 3;1 has no owner."]
        );
        assert_eq!(
            lines("/plot 2;1 deny Cleo", &town.console()),
            ["Denied: Cleo on plot 2;1"]
        );
        // Whoever has lost the plot meanwhile changes nothing.
        let before = town.ordinary(5);
        town.change(1, 1, |plot| plot.set_owner(CLEO));
        assert!(lines("/plot trust Ben", &before)[0].starts_with("Plot 1;1 is not yours."));
        town.edit(|area| area.is_open = false);
        assert!(lines("/plot trust Ben", &town.anna())[0].starts_with("The plots here cannot"));
    }

    #[test]
    fn who_is_denied_has_to_go() {
        let town = town();
        assert_eq!(trips("/plot deny Ben", &town.anna()), []);
        town.stand(BEN, 1, 1);
        let gone = |line| {
            trips(line, &town.anna())
                .iter()
                .map(|trip| trip.player)
                .collect::<Vec<_>>()
        };
        assert_eq!(gone("/plot kick Ben"), [BEN]);
        assert_eq!(gone("/plot kick *"), [BEN]);
        assert_eq!(gone("/plot remove Ben"), [0; 0]);
        assert_eq!(gone("/plot deny *"), [BEN]);
        town.make_admin(BEN);
        assert_eq!(
            lines("/plot deny Ben", &town.anna()),
            [
                "Denied: Ben on plot 1;1",
                "Cannot be kept out because of a permission: Ben"
            ]
        );
        assert_eq!(
            lines("/plot kick Ben", &town.anna()),
            ["Cannot be brought out: Ben"]
        );
        assert_eq!(
            lines("/plot kick Cleo", &town.anna()),
            ["Nobody of them is on this plot."]
        );
    }

    #[test]
    fn one_can_leave_but_not_undo_a_denial() {
        let town = town();
        let leave = || lines("/plot 2;1 leave", &town.ordinary(0));
        assert_eq!(leave(), ["You are neither added nor trusted here."]);
        for (role, told) in [
            (Role::Added, "You do not belong to plot 2;1 any more."),
            (Role::Denied, "You are neither added nor trusted here."),
        ] {
            town.change(2, 1, |plot| {
                plot.members.put(ANNA, role).unwrap();
            });
            assert_eq!(leave(), [told]);
        }
        assert_eq!(town.list(2, 1, Role::Denied), [ANNA]);
        assert!(lines("/plot leave", &town.anna())[0].starts_with("This plot is yours."));
    }
}
