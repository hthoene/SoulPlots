//! `docs/reference.md`: written from the descriptions of everything, and compared with them.

use soulkit::testing::Reference;
use soulplots_core::decide::Pass;
use soulplots_core::flag::{Concerns, Flag, Kind};
use soulplots_core::outside;
use soulplots_core::settings::{AreaSettings, Preset, Settings};

use crate::testing::english;
use crate::{
    COMMANDS, Command, admin, backup, claim, cluster, file, find, flag, ground, member, merge,
    packs, road, setting, setup, social,
};

/// The areas of [`COMMANDS`] in the order of the page.
const AREAS: [(&str, &str, &[&Command]); 14] = [
    (
        "Getting and giving up plots",
        "How many plots a player can have, a permission such as `soulplots.plot.5` says.",
        claim::COMMANDS,
    ),
    (
        "The ground of a plot",
        "Commands that destroy something ask first.",
        ground::COMMANDS,
    ),
    (
        "Schematics and downloads",
        "The files lie in the folder of the plugin, the settings below `paths` say where.",
        file::COMMANDS,
    ),
    (
        "Backups",
        "They have blocks with contents, biomes and beings. How many are kept and how long, the settings \
         below `backup` say.",
        backup::COMMANDS,
    ),
    (
        "Merging",
        "How many plots a merged one can have, a permission such as `soulplots.merge.4` says.",
        merge::COMMANDS,
    ),
    (
        "Members",
        "How long each list can be, a permission such as `soulplots.trust.5` says.",
        member::COMMANDS,
    ),
    ("Finding and visiting", "", find::COMMANDS),
    (
        "Flags of a plot",
        "What flags there are, is [below](#flags).",
        flag::COMMANDS,
    ),
    ("Settings of a plot and of a player", "", setting::COMMANDS),
    (
        "Ratings and comments",
        "Whether plots are rated with points or with likes, the section `ratings` of the settings says.",
        social::COMMANDS,
    ),
    (
        "Roads from schematics",
        "Saved roads are in new chunks at once. Old ones are made anew only by these commands.",
        road::COMMANDS,
    ),
    (
        "Setting up areas",
        "A world of plots, or some plots inside of another world.",
        setup::COMMANDS,
    ),
    (
        "Clusters",
        "Rectangles of plots in which only their owner, helpers and invited players claim. How many a \
         player can have, a permission such as `soulplots.cluster.2` says.",
        cluster::COMMANDS,
    ),
    ("Administration", "", admin::COMMANDS),
];

const ABOUT: &str = "\
Every command, permission, flag, placeholder and setting of SoulPlots. How they work together is in
the [specification](specification.md).

`<name>` has to be typed, `[name]` can be left out, `[name=2]` counts as 2 then, and of `[name…]`
there can be several.";

const PERMISSIONS: &str = "\
As shipped nobody has any of them by themselves. \"operators\" holds only with
`op-permissions = true`.";

/// Permissions besides those of the commands themselves: what they ask for while they run, and what
/// gets past a refusal.
const EXTRA: &[(&str, &str)] = &[
    (
        packs::BASIC,
        "Most of what players need, [listed below](#permission-packs)",
    ),
    (
        packs::FLAGS,
        "Setting the harmless flags, [listed below](#permission-packs)",
    ),
    (packs::INBOX, "Comments, [listed below](#permission-packs)"),
    (
        "soulplots.admin",
        "All permissions that begin with soulplots.admin",
    ),
    (
        "soulplots.plot",
        "Nothing by itself: with a number behind it, how many plots one can have",
    ),
    (
        "soulplots.plot.<number>",
        "How many plots one can have, each part of a merged one counted; `*` for no limit",
    ),
    (
        "soulplots.auto.mega",
        "Claiming several plots at once by `auto 2,2`, as many as `soulplots.merge.<number>` allows",
    ),
    (
        "soulplots.claim.<schematic>",
        "Choosing this schematic for a new plot, if the area offers it",
    ),
    (
        "soulplots.grant.check",
        "Seeing how many plots beyond the limit somebody has left",
    ),
    (
        "soulplots.grant.add",
        "Letting somebody have one plot beyond the limit",
    ),
    (
        "soulplots.admin.economy.bypass",
        "Paying nothing for claiming and joining plots",
    ),
    (
        "soulplots.admin.components.other",
        "Using `/plot components` on other people's plots",
    ),
    (
        "soulplots.admin.music.other",
        "Choosing the music of other people's plots",
    ),
    (
        "soulplots.merge.<number>",
        "How many plots a merged one can have; `*` for no limit",
    ),
    (
        "soulplots.merge.all",
        "Joining a plot with all neighbours at once by `all`",
    ),
    (
        "soulplots.merge.keeproad",
        "Joining plots without removing the road",
    ),
    (
        "soulplots.merge.other",
        "Joining with other people's plots, if they agree",
    ),
    (
        "soulplots.confirm.bypass",
        "Never being asked before something is destroyed",
    ),
    (
        "soulplots.set.<component>",
        "Changing this part of a plot, such as `soulplots.set.floor`",
    ),
    (
        "soulplots.trust.<number>",
        "How many players one can trust on a plot; `*` for no limit",
    ),
    (
        "soulplots.add.<number>",
        "How many players one can add to a plot; `*` for no limit",
    ),
    (
        "soulplots.deny.<number>",
        "How many players one can deny on a plot; `*` for no limit",
    ),
    (
        "soulplots.trust.everyone",
        "Trusting `*`, which is everybody",
    ),
    ("soulplots.add.everyone", "Adding `*`, which is everybody"),
    ("soulplots.deny.everyone", "Denying `*`, which is everybody"),
    ("soulplots.visit.owned", "Going to one's own plots"),
    (
        "soulplots.visit.shared",
        "Going to plots one is added to or trusted on",
    ),
    ("soulplots.visit.other", "Going to other people's plots"),
    ("soulplots.visit.unowned", "Going to plots without an owner"),
    (
        "soulplots.list.<filter>",
        "Each list by its own name, such as `soulplots.list.mine`",
    ),
    ("soulplots.list.player", "The plots of a player by name"),
    (
        "soulplots.list.world.<world>",
        "The plots of a world by name",
    ),
    ("soulplots.set.flag.<flag>", "Changing this flag"),
    (
        "soulplots.set.flag.<flag>.<value>",
        "Giving it this value, a number up to this one, or this entry of a list; `*` for every value",
    ),
    (
        "soulplots.set.flag.other",
        "Changing flags on other people's plots",
    ),
    ("soulplots.alias.remove", "Taking the name of a plot away"),
    ("soulplots.admin.alias.set", "Naming other people's plots"),
    (
        "soulplots.admin.alias.remove",
        "Taking the name of other people's plots away",
    ),
    (
        "soulplots.admin.command.sethome",
        "Saying where one arrives at other people's plots",
    ),
    (
        "soulplots.admin.command.done",
        "Marking other people's plots as done",
    ),
    (
        "soulplots.admin.command.continue",
        "Taking back that other people's plots are done",
    ),
    (
        "soulplots.toggle.chat",
        "Turning the chat of plots on and off",
    ),
    (
        "soulplots.toggle.time",
        "Turning the time and weather of plots on and off",
    ),
    (
        "soulplots.toggle.titles",
        "Turning the titles of plots on and off",
    ),
    (
        "soulplots.worldedit.bypass",
        "Turning the limits for SoulEdit on and off",
    ),
    (
        "soulplots.admin.command.chat",
        "Reading what is written in the chat of plots",
    ),
    (
        "soulplots.admin.command.autoclear",
        "Turning off being asked before something is destroyed",
    ),
    (
        "soulplots.admin.command.rate",
        "Deleting the ratings of a plot by `purge`",
    ),
    (
        "soulplots.inbox.read.<box>",
        "Reading this box: `owner` of one's own plots, `public`, `report`",
    ),
    ("soulplots.inbox.write.<box>", "Writing into this box"),
    (
        "soulplots.inbox.modify.<box>",
        "Deleting from this box, `owner` and `public` on one's own plots",
    ),
    (
        "soulplots.admin.inbox.other",
        "Reading and tidying up the boxes of other people's plots",
    ),
    (
        "soulplots.admin.caps.other",
        "Seeing the limits for beings on other people's plots",
    ),
    (
        "soulplots.teleport.delay.bypass",
        "Not having to stand still before going to a plot",
    ),
    (
        "soulplots.admin.command.trust",
        "Trusting players on other people's plots",
    ),
    (
        "soulplots.admin.command.add",
        "Adding players to other people's plots",
    ),
    (
        "soulplots.admin.command.deny",
        "Denying players on other people's plots",
    ),
    (
        "soulplots.admin.command.remove",
        "Taking players off the lists of other people's plots",
    ),
    (
        "soulplots.admin.command.kick",
        "Bringing players off other people's plots",
    ),
    (
        "soulplots.admin.command.clear",
        "Clearing other people's plots",
    ),
    (
        "soulplots.admin.command.delete",
        "Giving up other people's plots",
    ),
    (
        "soulplots.admin.command.set",
        "Changing the blocks of other people's plots",
    ),
    (
        "soulplots.admin.command.setbiome",
        "Changing the biome of other people's plots",
    ),
    (
        "soulplots.admin.command.copy",
        "Copying other people's plots",
    ),
    (
        "soulplots.admin.command.move",
        "Moving other people's plots",
    ),
    (
        "soulplots.admin.command.swap",
        "Swapping other people's plots",
    ),
    (
        "soulplots.admin.command.schematic",
        "Choosing any schematic the area offers for a new plot",
    ),
    (
        "soulplots.admin.command.schematic.save",
        "Saving other people's plots as schematics",
    ),
    (
        "soulplots.admin.command.schematic.paste",
        "Putting schematics on other people's plots",
    ),
    (
        "soulplots.download.world",
        "Downloading a plot as a small world, which is not possible yet",
    ),
    (
        "soulplots.admin.command.download",
        "Downloading other people's plots, and those that are not done",
    ),
    (
        "soulplots.admin.backup.other",
        "Backups of other people's plots, and of plots that were given up",
    ),
    (
        "soulplots.admin.command.merge",
        "Joining other people's plots",
    ),
    (
        "soulplots.admin.command.merge.other.offline",
        "Joining with other people's plots while they are not there",
    ),
    (
        "soulplots.admin.command.unlink",
        "Unlinking other people's plots",
    ),
    (
        "soulplots.admin.unsafe",
        "Using the blocks of `general.invalid-blocks`",
    ),
    (
        "soulplots.admin.entry.denied",
        "Entering plots although denied there, and not being brought out",
    ),
    (
        "soulplots.admin.exit.denied",
        "Leaving plots with the flag `deny-exit`",
    ),
    (
        "soulplots.admin.border.bypass",
        "Going beyond the border of an area (`world.border`)",
    ),
    (
        "soulplots.admin.entry.forcefield",
        "Not being pushed away by the flag `forcefield`",
    ),
    (
        "soulplots.admin.flight",
        "Flying on plots with `fly disabled`, as far as the game mode lets one",
    ),
    (
        "soulplots.gamemode.bypass",
        "Keeping the own game mode on plots and in areas that set one",
    ),
    (
        "soulplots.admin.interact.blockedcommands",
        "Using commands that the flag `blocked-cmds` blocks",
    ),
    (
        "soulplots.admin.chat.bypass",
        "Talking to everybody where `chat.forced` allows only plot chat",
    ),
    (
        "soulplots.flag.notify-enter.bypass",
        "Entering plots without their owners being told",
    ),
    (
        "soulplots.flag.notify-leave.bypass",
        "Leaving plots without their owners being told",
    ),
    (
        "soulplots.comments.notifications.enabled",
        "Hearing on the own plot how many comments are new (`comment-notifier`)",
    ),
    (
        "soulplots.admin.info.force",
        "Reading with -f what an owner hides",
    ),
    (
        "soulplots.admin.visit.untrusted",
        "Visiting plots that take no strangers",
    ),
    (
        "soulplots.cluster.<number>",
        "How many clusters one can have; `*` for no limit",
    ),
    (
        "soulplots.cluster.create.other",
        "Making clusters around other people's plots",
    ),
    (
        "soulplots.cluster.delete.other",
        "Giving up other people's clusters",
    ),
    (
        "soulplots.cluster.resize.expand",
        "Taking more plots into a cluster",
    ),
    (
        "soulplots.cluster.resize.shrink",
        "Leaving plots out of a cluster",
    ),
    (
        "soulplots.cluster.resize.other",
        "Changing the ends of other people's clusters, and taking in plots of others",
    ),
    (
        "soulplots.cluster.invite.other",
        "Inviting players into other people's clusters",
    ),
    (
        "soulplots.cluster.kick.other",
        "Taking players off the lists of other people's clusters",
    ),
    (
        "soulplots.cluster.helpers.other",
        "Naming helpers of other people's clusters",
    ),
    (
        "soulplots.cluster.tp.other",
        "Going to clusters one does not belong to",
    ),
    (
        "soulplots.cluster.sethome.other",
        "Saying where one arrives at other people's clusters",
    ),
    ("soulplots.admin.build.road", "Building on roads"),
    (
        "soulplots.admin.build.unowned",
        "Building on plots without an owner",
    ),
    (
        "soulplots.admin.build.other",
        "Building on other people's plots",
    ),
    ("soulplots.admin.destroy.road", "Breaking on roads"),
    (
        "soulplots.admin.destroy.unowned",
        "Breaking on plots without an owner",
    ),
    (
        "soulplots.admin.destroy.other",
        "Breaking on other people's plots",
    ),
    (
        "soulplots.admin.interact.road",
        "Using blocks, beings and things on roads",
    ),
    (
        "soulplots.admin.interact.unowned",
        "Using blocks, beings and things on plots without an owner",
    ),
    (
        "soulplots.admin.interact.other",
        "Using blocks, beings and things on other people's plots",
    ),
    (
        "soulplots.admin.projectile.road",
        "Shooting, throwing and fishing on roads",
    ),
    (
        "soulplots.admin.projectile.unowned",
        "Shooting, throwing and fishing on plots without an owner",
    ),
    (
        "soulplots.admin.projectile.other",
        "Shooting, throwing and fishing on other people's plots",
    ),
    (
        "soulplots.projectile.unowned",
        "Shooting and throwing on plots without an owner",
    ),
    (
        "soulplots.projectile.other",
        "Shooting and throwing on other people's plots",
    ),
    ("soulplots.admin.pve.road", "Hurting beings on roads"),
    (
        "soulplots.admin.pve.unowned",
        "Hurting beings on plots without an owner",
    ),
    (
        "soulplots.admin.pve.other",
        "Hurting beings on other people's plots",
    ),
    (
        "soulplots.admin.vehicle.break.road",
        "Breaking boats and minecarts on roads",
    ),
    (
        "soulplots.admin.vehicle.break.unowned",
        "Breaking boats and minecarts on plots without an owner",
    ),
    (
        "soulplots.admin.vehicle.break.other",
        "Breaking boats and minecarts on other people's plots",
    ),
    (
        "soulplots.admin.build.heightlimit",
        "Building above and below the heights of the area",
    ),
    (
        "soulplots.admin.destroy.groundlevel",
        "Breaking the lowest layer",
    ),
    ("soulplots.admin.pvp", "Hurting players where it is off"),
];

const PACKS: &str = "\
One permission that brings many others. One that is denied to a player stays denied, and a number that
somebody has set stays the limit. With `soulplots.permpack.basic` a merged plot can have 4 plots if no
`soulplots.merge.<number>` says otherwise. With `soulplots.permpack.basicflags` the flags can have
every value but `gamemode spectator`.";

const FLAGS: &str = "\
What holds on a plot besides who belongs to it. `true` or `false` is what holds where neither the
plot nor its area says anything.";

#[test]
fn whatever_gets_past_a_refusal_is_listed() {
    for pass in Pass::all() {
        assert!(
            EXTRA.iter().any(|(node, _)| *node == pass.node()),
            "{pass:?}"
        );
    }
}

const PLACEHOLDERS: &str = "\
What other plugins can write into their texts, such as those for chat, tab list or scoreboard. Each
is there as `%plotsquared_…%` too, so that texts made for the original stay as they are.
[For developers](for-developers.md) says more about them.";

const SETTINGS: &str = "They are in `plugins/soulplots/config.toml`.";

const AREAS_OF_WORLDS: &str = "\
They are in `plugins/soulplots/worlds.toml`, below the name of the world: `[worlds.plotworld]`, then
`plot.size = 42`, or `[worlds.plotworld.plot]`, then `size = 42`. A world with a mistake in its
settings is not loaded.";

const PRESETS: &str = "\
They are in `plugins/soulplots/components.toml`, below a name of your own for each entry:
`[presets.oak]`. A new file has one as an example. `/plot reload` reads it again.";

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
    page.permissions(COMMANDS, EXTRA, "soulplots", format!("{root}/crates"));

    page.section("Permission packs", PACKS);
    for (pack, nodes) in packs::ALL {
        let nodes: Vec<_> = nodes.iter().map(|node| format!("`{node}`")).collect();
        page.text(&format!("\n**`{pack}`:** {}", nodes.join(", ")));
    }

    page.section("Flags", FLAGS);
    let rows = Flag::all().filter(|flag| !flag.is_internal()).map(|flag| {
        let default = match flag.kind() {
            Kind::Switch => flag.is_on_by_default().to_string(),
            _ => "none".to_owned(),
        };
        let concerns = match flag.concerns() {
            Concerns::Guests => "strangers",
            Concerns::All => "everybody",
        };
        [
            format!("`{}`", flag.name()),
            values(flag.kind()),
            default,
            concerns.to_owned(),
            flag.help().to_owned(),
        ]
    });
    page.table(["Flag", "Values", "Default", "Concerns", "Effect"], rows);

    page.section("Placeholders", PLACEHOLDERS);
    let rows = outside::about().into_iter().map(|(name, about)| {
        let name = name.replace('|', "\\|");
        [format!("`%soulplots_{name}%`"), about.to_owned()]
    });
    page.table(["Placeholder", "Value"], rows);

    page.section("Settings", SETTINGS);
    page.settings::<Settings>();
    page.section("Settings of plot worlds", AREAS_OF_WORLDS);
    page.settings::<AreaSettings>();
    page.section("The menu of `/plot components`", PRESETS);
    page.settings::<Preset>();
    page.check(format!("{root}/docs/reference.md"));
}

fn values(kind: Kind) -> String {
    let text = match kind {
        Kind::Switch => "`true`, `false`",
        Kind::Whole => "a whole number",
        Kind::Decimal => "a number",
        Kind::Choice(choices) => {
            let names = choices.iter().map(|names| format!("`{}`", names[0]));
            return names.collect::<Vec<_>>().join(", ");
        }
        Kind::Text => "a text",
        Kind::TwoTexts => "two texts in quotes",
        Kind::Item => "an item",
        Kind::Blocks => "blocks and tags, such as `stone,#signs`",
        Kind::Words => "words with a comma in between",
        Kind::Interval => "seconds and an amount, such as `10 1`",
        Kind::Until => "`true`, or a time such as `5w3h`",
        Kind::Moment => "a time",
    };
    text.to_owned()
}
