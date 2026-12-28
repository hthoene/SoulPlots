//! Permissions that bring many others, as the original has them. Sections 2.6 and 25 of the
//! specification.
//!
//! The plugin grants what stands in [`ALL`]. Values of flags and the number behind
//! `soulplots.merge` are asked for here instead: they have no end, and what an operator denies or
//! limits has to count more.

use soulkit::command::Sender;
use soulplots_core::flag::Value;

use crate::{Asker, access};

/// What a player needs to have plots.
pub const BASIC: &str = "soulplots.permpack.basic";
/// Flags that harm nobody.
pub const FLAGS: &str = "soulplots.permpack.basicflags";
/// Comments.
pub const INBOX: &str = "soulplots.permpack.basicinbox";

/// Each with the permissions it brings, in alphabetical order.
pub const ALL: [(&str, &[&str]); 3] = [(BASIC, BASICS), (FLAGS, HARMLESS), (INBOX, COMMENTS)];

/// Permissions of the plugin, named by what stands behind its name.
macro_rules! nodes {
    ($($node:literal,)*) => {
        &[$(concat!("soulplots", $node)),*]
    };
}

const BASICS: &[&str] = nodes![
    ".add",
    ".alias.remove",
    ".alias.set",
    ".auto",
    ".buy",
    ".claim",
    ".clear",
    ".confirm",
    ".continue",
    ".delete",
    ".deny",
    ".done",
    ".download",
    ".flag",
    ".flag.add",
    ".flag.info",
    ".flag.list",
    ".flag.remove",
    ".home",
    ".info",
    ".kick",
    ".list",
    ".list.all",
    ".list.forsale",
    ".list.mine",
    ".list.shared",
    ".list.unowned",
    ".list.world",
    ".merge",
    ".merge.other",
    ".middle",
    ".music",
    ".remove",
    ".set",
    ".set.biome",
    ".set.desc",
    ".set.flag",
    ".set.home",
    ".toggle",
    ".toggle.chat",
    ".toggle.time",
    ".toggle.titles",
    ".trust",
    ".unlink",
    ".use",
    ".visit",
    ".visit.owned",
    ".visit.shared",
];

const HARMLESS: &[&str] = nodes![
    ".flag",
    ".flag.add",
    ".flag.info",
    ".flag.list",
    ".flag.remove",
    ".set.flag",
    ".set.flag.animal-attack",
    ".set.flag.animal-interact",
    ".set.flag.break",
    ".set.flag.description",
    ".set.flag.disable-physics",
    ".set.flag.explosion",
    ".set.flag.farewell",
    ".set.flag.feed",
    ".set.flag.fly",
    ".set.flag.forcefield",
    ".set.flag.gamemode",
    ".set.flag.greeting",
    ".set.flag.hanging-break",
    ".set.flag.hanging-place",
    ".set.flag.heal",
    ".set.flag.hostile-attack",
    ".set.flag.hostile-interact",
    ".set.flag.instabreak",
    ".set.flag.invincible",
    ".set.flag.misc-interact",
    ".set.flag.music",
    ".set.flag.no-worldedit",
    ".set.flag.notify-enter",
    ".set.flag.notify-leave",
    ".set.flag.place",
    ".set.flag.player-interact",
    ".set.flag.price",
    ".set.flag.pve",
    ".set.flag.pvp",
    ".set.flag.tamed-attack",
    ".set.flag.tamed-interact",
    ".set.flag.time",
    ".set.flag.titles",
    ".set.flag.use",
    ".set.flag.vehicle-break",
    ".set.flag.vehicle-place",
    ".set.flag.vehicle-use",
    ".set.flag.weather",
];

const COMMENTS: &[&str] = nodes![
    ".comment",
    ".inbox",
    ".inbox.modify.owner",
    ".inbox.modify.public",
    ".inbox.read.owner",
    ".inbox.read.public",
    ".inbox.read.report",
    ".inbox.write.owner",
    ".inbox.write.public",
    ".inbox.write.report",
];

/// How many plots a merged one can have with [`BASIC`], if no number says otherwise.
const MERGED: u32 = 4;

/// The game mode [`FLAGS`] does not bring.
const SPECTATOR: &str = ".gamemode.spectator";

/// The number behind a permission that a pack brings to whoever has no other.
pub fn number(caller: Asker<'_>, node: &str) -> Option<u32> {
    let is_brought = node == "soulplots.merge"
        && access::may(caller, BASIC)
        && !is_denied(caller, &format!("{node}.{MERGED}"));
    is_brought.then_some(MERGED)
}

/// Whether a pack lets the sender give a flag this value. `node` is the permission of the flag.
pub fn has_value(caller: Asker<'_>, node: &str, value: &Value) -> bool {
    if HARMLESS.binary_search(&node).is_err() || !access::may(caller, FLAGS) {
        return false;
    }
    let values = match value {
        Value::Blocks(_) | Value::Words(_) => {
            value.entries().into_iter().map(str::to_owned).collect()
        }
        Value::Switch(_) | Value::Choice(_) => vec![value.to_string()],
        Value::Whole(number) | Value::Interval { amount: number, .. } => vec![number.to_string()],
        _ => Vec::new(),
    };
    let is_number = matches!(
        value,
        Value::Whole(_) | Value::Interval { .. } | Value::Decimal(_)
    );
    let is_out = |value: &str| {
        let node = format!("{node}.{value}");
        node.ends_with(SPECTATOR) || is_denied(caller, &node)
    };
    // An operator who gives a number has set a limit with it.
    let is_limited = || {
        let most = caller.own().settings.limit.max_plots;
        (1..=most).any(|number| access::may(caller, &format!("{node}.{number}")))
    };
    if is_out("*") || values.iter().any(|value| is_out(value)) {
        return false;
    }
    !is_number || !is_limited()
}

/// Whether somebody has denied the sender a permission on purpose.
fn is_denied(caller: Asker<'_>, node: &str) -> bool {
    match caller.sender() {
        Sender::Player(player) => caller.own().server.is_denied(player, node),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::COMMANDS;
    use crate::SoulPlots;
    use crate::testing::{ANNA, Town, lines};
    use soulkit::command::spec::all;
    use soulkit::testing::Somebody;
    use soulplots_core::flag::Flag;

    #[test]
    fn packs_are_in_order_and_name_only_what_there_is() {
        for (pack, nodes) in ALL {
            assert!(nodes.is_sorted(), "{pack}");
            for node in nodes {
                let is_command = all(COMMANDS).any(|command| command.permission == *node);
                let flag = node.strip_prefix("soulplots.set.flag.");
                let is_flag = flag.is_some_and(|name| Flag::all().any(|flag| flag.name() == name));
                let below = ["list.", "visit.", "inbox.", "toggle.", "merge.", "alias."];
                let is_below = below
                    .iter()
                    .any(|area| node.starts_with(&format!("soulplots.{area}")));
                assert!(is_command || is_flag || is_below, "{node}");
            }
        }
    }

    /// Anna with these packs and so many plots.
    fn having(town: &Town, number: usize, packs: &[&str]) -> Somebody<SoulPlots> {
        let mut anna = town.ordinary(number);
        for pack in packs {
            anna.denied.remove(*pack);
        }
        anna
    }

    #[test]
    fn a_denial_and_a_number_count_more_than_the_pack() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let node = |rest: &str| format!("soulplots.set.flag.{rest}");
        // Anew for each command, as it sees the plots of that moment.
        let anna = || {
            let mut anna = having(&town, 0, &[BASIC, FLAGS]);
            for flag in ["use", "feed", "pvp", "greeting", "gamemode", "keep"] {
                anna = anna.without(&node(&format!("{flag}.*")));
            }
            for value in [
                "use.stone",
                "use.dirt",
                "pvp.true",
                "gamemode.creative",
                "gamemode.spectator",
            ] {
                anna = anna.without(&node(value));
            }
            for number in 1..=127 {
                anna = anna.without(&node(&format!("feed.{number}")));
            }
            anna
        };
        let try_all = |tries: &[(&str, bool)]| {
            for (value, works) in tries {
                let told = lines(&format!("/plot flag set {value}"), &anna()).remove(0);
                assert_eq!(told.ends_with("on plot 1;1 now."), *works, "{told}");
            }
        };
        try_all(&[
            ("use stone,dirt", true),
            ("pvp true", true),
            ("greeting Hi", true),
            ("gamemode creative", true),
            ("gamemode spectator", false),
            ("feed 10 5", true),
            ("keep true", false),
        ]);
        assert_eq!(access::limit(&anna(), "soulplots.merge"), Some(4));
        assert_eq!(access::limit(&anna(), "soulplots.trust"), Some(0));

        let denied = ["use.dirt", "pvp.true", "greeting.*"].map(node);
        let [dirt, pvp, greeting] = denied.each_ref().map(String::as_str);
        town.deny(ANNA, &[dirt, pvp, greeting, "soulplots.merge.4"]);
        try_all(&[
            ("use stone", true),
            ("use stone,dirt", false),
            ("pvp true", false),
            ("greeting Ho", false),
        ]);
        assert_eq!(access::limit(&anna(), "soulplots.merge"), Some(0));

        town.deny(ANNA, &[]);
        assert_eq!(
            access::limit(&having(&town, 2, &[BASIC]), "soulplots.merge"),
            Some(2)
        );
        let mut anna = having(&town, 0, &[FLAGS]).without(&node("feed.*"));
        for number in 4..=127 {
            anna = anna.without(&node(&format!("feed.{number}")));
        }
        let told = |line: &str| lines(line, &anna).remove(0);
        assert!(told("/plot flag set feed 10 5").ends_with("feed.5."));
        assert!(told("/plot flag set feed 10 3").ends_with("on plot 1;1 now."));
    }
}
