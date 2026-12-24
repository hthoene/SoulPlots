//! Joining plots and taking them apart again.

use soulkit::command::kind::Choice;

use crate::Command;

soulkit::area! { Command: merge, unlink }

pub use merge::{Way, beside, merge};
pub use unlink::unlink;

/// Whether the roads change as well.
const ROADS: Choice<bool> = Choice(&[(&["true"], true), (&["false"], false)]);

#[cfg(test)]
mod tests {
    use soulkit::testing::agree;
    use soulplots_core::work::Order;

    use crate::COMMANDS;
    use crate::testing::{ANNA, BEN, CLEO, Town, confirmed, english, lines};

    #[test]
    fn neighbours_of_the_same_owner_become_one_plot() {
        let town = Town::new();
        for (x, z, owner) in [
            (1, 1, ANNA),
            (2, 1, ANNA),
            (1, 2, ANNA),
            (2, 2, ANNA),
            (0, 1, BEN),
        ] {
            town.plot(x, z, owner);
        }
        let typed = |line: &str, most| lines(line, &town.ordinary(most));
        assert_eq!(
            typed("/plot merge e", 0),
            ["You cannot join plots. You would need the permission soulplots.merge.2."]
        );
        assert_eq!(
            typed("/plot merge e", 2),
            ["Plot 1;1 consists of 2 plots now."]
        );
        assert_eq!(town.show(2, 1).unwrap().lots().len(), 2);
        assert!(typed("/plot merge s", 9)[0].starts_with("Work is still running on plot 1;1: it"));
        assert_eq!(town.done(), [Order::Merge]);
        assert!(typed("/plot merge s", 3)[0].starts_with("Together these would be 4 plots"));
        assert_eq!(
            typed("/plot merge all", 4),
            ["Plot 1;1 consists of 4 plots now."]
        );
        // The crossing in the middle belongs to it, so all four sides are joined.
        let plot = town.show(1, 1).unwrap();
        let sides = plot.lots().iter().map(|lot| lot.joins().iter().count());
        assert_eq!(sides.sum::<usize>(), 8);
        town.done();
        assert_eq!(
            typed("/plot merge auto", 9),
            ["There is no plot beside it that can be joined."]
        );
    }

    #[test]
    fn an_other_owner_has_to_agree() {
        let town = Town::new();
        for (x, owner) in [(1, ANNA), (2, BEN), (0, CLEO)] {
            town.plot(x, 1, owner);
        }
        let anna = town.ordinary(9);
        let told = lines("/plot merge e false", &anna);
        assert!(told[0].starts_with("Ben has to agree"), "{told:?}");
        assert!(!town.show(1, 1).unwrap().is_merged());
        assert_eq!(
            agree(COMMANDS, &anna, &english()).lines,
            ["Plot 1;1 consists of 2 plots now."]
        );
        let plot = town.show(2, 1).unwrap();
        assert!(plot.is_owner(ANNA) && plot.is_owner(BEN));
        // The road stays, so only the signs change.
        assert_eq!(town.done(), [Order::Signs]);
        let told = lines("/plot merge w", &town.ordinary(9));
        assert!(
            told[0].starts_with("No owner of plot 0;1 is there"),
            "{told:?}"
        );
        assert_eq!(
            lines("/plot merge w", &town.anna()),
            ["Plot 1;1 consists of 3 plots now."]
        );
    }

    #[test]
    fn unlinking_says_what_is_lost() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        town.plot(2, 1, ANNA);
        let anna = town.ordinary(9);
        assert_eq!(
            lines("/plot unlink", &anna),
            ["Plot 1;1 is not joined with any other."]
        );
        lines("/plot merge e", &anna);
        town.done();
        let anna = town.ordinary(9);
        let told = confirmed("/plot unlink", &anna);
        assert_eq!(
            told[0],
            "Make single plots of plot 1;1 again? The roads come back, and 12 blocks built there \
             will be gone for good."
        );
        assert_eq!(told[2], "The parts of plot 1;1 are single plots again.");
        assert!(!town.show(2, 1).unwrap().is_merged());
        assert_eq!(town.done(), [Order::Unlink]);
    }
}
