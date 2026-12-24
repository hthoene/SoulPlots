//! What happens to the ground of a plot, and the answer to all questions.

use crate::Command;

soulkit::area! { Command: clear, set, setbiome, confirm }

#[cfg(test)]
mod tests {
    use soulplots_core::work::{Component, Order};

    use crate::testing::{ANNA, BEN, Town, confirmed, lines, trips};

    #[test]
    fn clearing_asks_and_locks_the_plot() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let told = confirmed("/plot clear", &town.ordinary(1));
        assert!(told[0].starts_with("Clear plot 1;1? "), "{told:?}");
        assert_eq!(told[2], "Plot 1;1 is being cleared.");
        assert!(town.show(1, 1).unwrap().is_owner(ANNA));
        assert_eq!(
            lines("/plot clear", &town.anna()),
            [
                "Work is still running on plot 1;1: its ground is being put back. Please wait \
                 until it is done."
            ]
        );
        assert_eq!(town.done(), [Order::Clear]);
        // Whoever is never asked begins at once.
        assert_eq!(
            lines("/plot clear", &town.anna()),
            ["Plot 1;1 is being cleared."]
        );
    }

    #[test]
    fn an_answer_counts_only_for_the_same_plot() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let anna = town.ordinary(1);
        lines("/plot clear", &anna);
        town.change(1, 1, |plot| plot.set_owner(BEN));
        let answer = lines("/plot confirm", &anna);
        // It is checked again in the state of that moment.
        assert!(
            answer[0].starts_with("Plot 1;1 is not yours."),
            "{answer:?}"
        );
        assert_eq!(town.done(), []);
        assert_eq!(
            lines("/plot confirm", &town.anna()),
            ["There is nothing to confirm."]
        );
    }

    #[test]
    fn players_leave_if_the_settings_say_so() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        town.stand(BEN, 1, 1);
        assert_eq!(trips("/plot clear", &town.anna()), []);
        town.done();
        town.settings(|settings| settings.teleport.on_clear = true);
        let gone = trips("/plot clear", &town.anna());
        let mut gone: Vec<_> = gone.iter().map(|trip| trip.player).collect();
        gone.sort_unstable();
        assert_eq!(gone, [ANNA, BEN]);
    }

    #[test]
    fn components_get_blocks_that_are_allowed() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let typed = |line: &str| lines(line, &town.ordinary(1));
        assert_eq!(
            typed("/plot set floor stone:50,dirt"),
            ["New blocks for floor of plot 1;1 are on the way."]
        );
        let [
            Order::Set {
                component, blocks, ..
            },
        ] = &town.done()[..]
        else {
            panic!("no work");
        };
        assert_eq!((*component, &**blocks), (Component::Floor, "stone:50,dirt"));
        assert!(typed("/plot set floor stone,ston")[0].starts_with("These are no blocks"));
        town.settings(|settings| {
            settings.general.invalid_blocks = vec!["#signs".into(), "from_later".into()];
        });
        assert_eq!(
            typed("/plot set wall stone,oak_sign"),
            [
                "One of these blocks cannot be used on plots, from here on: oak_sign. You would \
                 need the permission soulplots.admin.unsafe."
            ]
        );
        assert_eq!(town.done(), []);
        lines("/plot set wall oak_sign", &town.anna());
        assert_eq!(town.done().len(), 1);
        let anna = town.anna().without("soulplots.set.air");
        assert!(lines("/plot set air stone", &anna)[0].ends_with("soulplots.set.air."));
    }

    #[test]
    fn a_biome_is_one_of_the_server() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        assert_eq!(
            lines("/plot biome", &town.anna()),
            ["Biomes: desert, plains"]
        );
        assert_eq!(
            lines("/plot set biome desert", &town.anna()),
            ["Plot 1;1 is getting the biome desert."]
        );
        assert_eq!(town.done(), [Order::Biome("desert".into())]);
        assert_eq!(
            lines("/plot setbiome sea", &town.anna())[0],
            "There is no biome sea."
        );
    }
}
