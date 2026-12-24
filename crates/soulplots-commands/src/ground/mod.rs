//! What happens to the ground of a plot, and the answer to all questions.
//!
//! `relocate` is `/plot move`; a module cannot have that name.

use crate::Command;

soulkit::area! {
    Command: clear, set, setbiome, copy, relocate, swap, components, confirm
}

pub use clear::clear;
pub use copy::copy;
pub use relocate::relocate;
pub use set::set;
pub use setbiome::set_biome;
pub use swap::swap;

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
        town.settings(|settings| {
            settings.general.invalid_blocks.clear();
            settings.enabled_components.chunk_processor = true;
        });
        assert!(typed("/plot set wall stone,oak_sign")[0].contains("from here on: oak_sign."));
        assert_eq!(town.done(), []);
        lines("/plot set wall oak_sign", &town.anna());
        assert_eq!(town.done().len(), 1);
        let anna = town.anna().without("soulplots.set.air");
        assert!(lines("/plot set air stone", &anna)[0].ends_with("soulplots.set.air."));
    }

    #[test]
    fn a_preset_needs_no_permission_for_its_component() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        town.offer(
            "[presets.dirt]\ncomponent = \"floor\"\npattern = \"dirt\"\ncost = 20\n\
             name = \"&6Soil\"\ndescription = [\"Brown.\"]\n\
             [presets.vip]\npermission = \"soulplots.confirm.bypass\"\n\
             [presets.broken]\npattern = \"stome\"",
        );
        let anna = || town.ordinary(1).without("soulplots.set.floor");
        let typed = |line: &str| lines(line, &anna());
        assert_eq!(
            typed("/plot components"),
            [
                "Blocks for plot 1;1",
                "minecraft:stone_slab /plot 1;1 components broken broken",
                "minecraft:stone_slab /plot 1;1 components dirt &6Soil | Brown.",
            ]
        );
        assert_eq!(
            typed("/plot components vip"),
            ["There is no vip to choose."]
        );
        assert!(typed("/plot components broken")[0].starts_with("The blocks of broken"));
        assert_eq!(
            typed("/plot components dirt"),
            ["New blocks for floor of plot 1;1 are on the way."]
        );
        assert_eq!(town.done().len(), 1);
        town.pays(30.0);
        assert!(typed("/plot components")[2].ends_with("| Costs $20"));
        assert_eq!(typed("/plot components dirt").len(), 2);
        assert_eq!(town.done().len(), 1);
        assert!(typed("/plot components dirt")[0].contains("$20"));
        assert_eq!(town.payments(), [("components".to_owned(), 20.0)]);
        town.stand(ANNA, 2, 1);
        town.plot(2, 1, BEN);
        assert!(typed("/plot components dirt")[0].ends_with("soulplots.admin.components.other."));
        town.settings(|settings| settings.enabled_components.component_presets = false);
        assert_eq!(
            typed("/plot components"),
            ["There is no choice of blocks here."]
        );
    }

    #[test]
    fn a_biome_is_one_of_the_server() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        assert_eq!(
            lines("/plot biome", &town.anna()),
            ["Biomes: desert, forest, plains"]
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

    #[test]
    fn plots_are_copied_moved_and_swapped() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        town.plot(2, 2, BEN);
        let typed = |line: &str, number| lines(line, &town.ordinary(number));
        assert_eq!(
            typed("/plot copy 3;3", 1),
            ["You have 1 of 1 possible plots. You would need the permission soulplots.plot.2."]
        );
        assert_eq!(
            typed("/plot copy 3;3", 2),
            ["Plot 1;1 is being copied to 3;3."]
        );
        assert!(town.show(3, 3).unwrap().is_owner(ANNA));
        // Both are locked until it is done.
        let busy = "it is being copied";
        assert!(typed("/plot clear", 9)[0].contains(busy));
        assert!(typed("/plot 3;3 clear", 9)[0].contains(busy));
        assert!(matches!(town.done()[..], [Order::Copy { .. }]));
        assert_eq!(
            typed("/plot move 2;2", 9),
            ["Plot 2;2 already has an owner."]
        );
        assert!(typed("/plot swap 2;2", 9)[0].starts_with("Plot 2;2 is not yours."));
        assert_eq!(typed("/plot swap 1;1", 9), ["These are the same plot."]);
        assert_eq!(
            typed("/plot 1;1 move 4;4", 9),
            ["Plot 1;1 is being moved to 4;4."]
        );
        assert!(town.show(1, 1).is_none());
        assert!(typed("/plot 1;1 claim", 9)[0].contains("it is being moved"));
        assert!(matches!(town.done()[..], [Order::Move { .. }]));
        assert_eq!(
            lines("/plot 4;4 swap 2;2", &town.anna()),
            ["Plots 4;4 and 2;2 are being swapped."]
        );
        assert!(town.show(2, 2).unwrap().is_owner(ANNA));
        assert!(town.show(4, 4).unwrap().is_owner(BEN));
        assert!(matches!(town.done()[..], [Order::Swap { .. }]));
    }

    #[test]
    fn merged_plots_are_only_copied() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        town.plot(2, 1, ANNA);
        lines("/plot merge east", &town.anna());
        town.done();
        assert_eq!(
            lines("/plot move 5;5", &town.anna()),
            ["Joined plots can only be copied. Take them apart before with /plot unlink."]
        );
        assert!(
            lines("/plot copy 5;5", &town.ordinary(3))[0].ends_with("soulplots.plot.4."),
            "each part counts"
        );
        lines("/plot copy 5;5", &town.ordinary(4));
        assert!(town.show(6, 5).unwrap().is_merged());
        assert_eq!(town.done().len(), 1);
        // The second part of the goal is taken.
        assert_eq!(
            lines("/plot copy 0;1", &town.anna()),
            ["Plot 1;1 already has an owner."]
        );
    }
}
