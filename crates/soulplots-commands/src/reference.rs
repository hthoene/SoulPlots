//! `docs/reference.md`: written from the descriptions of everything, and compared with them.

use soulkit::testing::Reference;
use soulplots_core::settings::Settings;

use crate::tests::english;
use crate::{COMMANDS, Command, find};

/// The areas of [`COMMANDS`] in the order of the page.
const AREAS: [(&str, &str, &[&Command]); 1] = [("Finding and visiting", "", find::COMMANDS)];

const ABOUT: &str = "\
Every command, permission and setting of SoulPlots. How they work together is in the
[specification](specification.md).

`<name>` has to be typed, `[name]` can be left out, `[name=2]` counts as 2 then, and of `[name…]`
there can be several.";

const PERMISSIONS: &str = "\
As shipped nobody has any of them by themselves. \"operators\" holds only with
`op-permissions = true`.";

const SETTINGS: &str = "They are in `plugins/soulplots/config.toml`.";

#[test]
fn the_reference_is_up_to_date() {
    let listed: usize = AREAS.iter().map(|(_, _, commands)| commands.len()).sum();
    assert_eq!(listed, COMMANDS.concat().len(), "an area is missing");

    let english = english();
    let mut page = Reference::new("Reference", ABOUT, &english);
    for (title, about, commands) in AREAS {
        page.section(title, about);
        page.commands(commands.iter().copied());
    }

    page.section("Permissions", PERMISSIONS);
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    page.permissions(COMMANDS, &[], "soulplots", format!("{root}/crates"));

    page.section("Settings", SETTINGS);
    page.settings::<Settings>();
    page.check(format!("{root}/docs/reference.md"));
}
