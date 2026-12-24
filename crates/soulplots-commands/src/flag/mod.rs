//! What holds on a plot: showing and changing its flags.

mod about;
mod kind;
mod right;

use soulkit::command::run::Answer;
use soulkit::message::Message;
use soulplots_core::flag::{Flag, Kind, MAX_ENTRIES, Reading, Value, Wrong};

use crate::access::{self, Spot};
use crate::{Asker, Command, SoulPlots, ask, look};

soulkit::area! { Command: overview, set, add, remove, list, info, music }

/// For the plots of others.
const OTHER: &str = "soulplots.set.flag.other";

/// Reads a value as a player types it.
pub fn read(caller: Asker<'_>, flag: Flag, text: &str) -> Result<Value, Message> {
    let server = &caller.own().server;
    let states = server.states();
    let reading = Reading {
        states: states.as_deref(),
        now_ms: server.now_ms(),
    };
    let kind = flag.kind();
    if kind == Kind::Blocks && states.is_none() {
        return Err(Message::new("flag.no-blocks"));
    }
    let value = Value::parse(kind, text, &reading).map_err(|why| wrong(&why, flag, text))?;
    match &value {
        Value::Text(name) if kind == Kind::Item && !server.has_item(name) => {
            Err(Message::new("flag.unknown-item").arg(look::value(&**name)))
        }
        _ => Ok(value),
    }
}

fn wrong(why: &Wrong, flag: Flag, text: &str) -> Message {
    let name = || look::value(flag.name());
    match why {
        Wrong::Form => Message::new("flag.wrong")
            .arg(look::value(text))
            .arg(name())
            .arg(kind::explain(flag.kind())),
        Wrong::TooMany => Message::new("flag.too-many").arg(look::value(MAX_ENTRIES)),
        Wrong::UnknownBlock(block) => Message::new("flag.unknown-block").arg(look::value(&**block)),
        Wrong::UnknownTag(tag) => Message::new("flag.unknown-tag").arg(look::value(&**tag)),
        Wrong::Everything => Message::new("flag.everything").arg(name()),
    }
}

/// Asks other plugins about a new value; `None` if the flag is taken away.
pub fn tell(
    caller: Asker<'_>,
    spot: Spot,
    flag: Flag,
    value: Option<&Value>,
) -> Result<(), Message> {
    let mut more = vec![("flag", flag.name().to_owned())];
    more.extend(value.map(|value| ("value", value.to_string())));
    ask::others(caller, "flag", spot, &more)
}

/// Changes one flag of a plot unless another plugin refuses it. `edit` gets what holds there now, the
/// area's value included, and answers with the new value, `None` taking it away.
fn change(
    caller: Asker<'_>,
    spot: Spot,
    flag: Flag,
    edit: impl FnOnce(Option<&Value>) -> Result<Option<Value>, Message>,
) -> Answer<SoulPlots> {
    change_as(caller, spot, OTHER, flag, edit)
}

/// The same with another permission for the plots of others.
fn change_as(
    caller: Asker<'_>,
    spot: Spot,
    other: &'static str,
    flag: Flag,
    edit: impl FnOnce(Option<&Value>) -> Result<Option<Value>, Message>,
) -> Answer<SoulPlots> {
    let right = access::manage(caller, spot, other)?;
    let seen = caller.own();
    let area = access::area(&seen.view, spot)?;
    let (_, plot) = access::owned(area, spot.id)?;
    let own = plot.flags.get(flag);
    let old = own.as_ref();
    let value = edit(old.or_else(|| area.rules.flags.value(&plot.flags, flag)))?;
    tell(caller, spot, flag, value.as_ref())?;
    seen.change_plot(spot, right, |plot| {
        // Somebody else may have changed it since.
        if plot.flags.get(flag) != own {
            return Err(Message::new("access.changed"));
        }
        match value.clone() {
            Some(value) => {
                if !plot.flags.set(flag, value) {
                    return Err(Message::new("access.changed"));
                }
            }
            None => plot.flags.remove(flag),
        }
        Ok(())
    })?;
    let name = look::value(flag.name());
    let id = look::value(look::typed(&seen.view, spot));
    let line = match value {
        Some(value) => Message::new("flag.done")
            .arg(name)
            .arg(look::value(value.to_string()))
            .arg(id),
        None => Message::new("flag.gone").arg(name).arg(id),
    };
    Ok(look::done(line).into())
}

#[cfg(test)]
mod tests {
    use soulkit::testing::complete_line;
    use soulplots_core::flag::{self, Defaults, Flags};

    use crate::COMMANDS;
    use crate::testing::{ANNA, BEN, Town, lines};

    fn town() -> Town {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        town.plot(2, 1, BEN);
        town
    }

    #[test]
    fn a_flag_is_set_added_to_and_taken_away() {
        let town = town();
        let typed = |line: &str| lines(line, &town.anna());
        for (line, told) in [
            (
                "/plot flag set pvp true",
                "Flag pvp is true on plot 1;1 now.",
            ),
            (
                "/plot f set use stone",
                "Flag use is stone on plot 1;1 now.",
            ),
            (
                "/plot flag add use #signs,dirt",
                "Flag use is stone,#signs,dirt on plot 1;1 now.",
            ),
            (
                "/plot flag remove use stone,dirt",
                "Flag use is #signs on plot 1;1 now.",
            ),
            (
                "/plot flag remove use stone",
                "stone is not in the flag use on this plot.",
            ),
            (
                "/plot flag remove use #signs",
                "Flag use does not say anything on plot 1;1 any more.",
            ),
            (
                "/plot flag remove use",
                "The flag use is not set on this plot.",
            ),
            (
                "/plot flag set greeting Hello  -f you",
                "Flag greeting is Hello  -f you on plot 1;1 now.",
            ),
            ("/plot flag set music cat", "There is no item cat."),
            ("/plot flag set use stome", "There is no block stome."),
        ] {
            assert_eq!(typed(line), [told], "{line}");
        }
        assert_eq!(
            typed("/plot flag set pvp maybe")[0],
            "maybe does not fit the flag pvp. Possible is: true or false"
        );
        assert_eq!(
            typed("/plot flag set pvv true")[0],
            "There is no flag pvv. Did you mean pve, pvp?"
        );
        assert!(typed("/plot flag set done 5")[0].starts_with("There is no flag done."));
    }

    #[test]
    fn music_is_chosen_from_a_menu() {
        let town = town();
        // Each line sees the plots as they are then.
        let typed = |line: &str| lines(line, &town.ordinary(1).without("soulplots.set.flag"));
        assert_eq!(
            typed("/plot music"),
            [
                "Music for plot 1;1",
                "minecraft:music_disc_cat /plot 1;1 music cat cat",
                "minecraft:barrier /plot 1;1 music none No music",
            ]
        );
        assert_eq!(
            typed("/plot music cat"),
            ["Flag music is music_disc_cat on plot 1;1 now."]
        );
        assert_eq!(typed("/plot music dog")[0], "There is no music disc dog.");
        assert_eq!(
            typed("/plot music none"),
            ["Flag music does not say anything on plot 1;1 any more."]
        );
        assert!(typed("/plot 2;1 music cat")[0].ends_with("soulplots.admin.music.other."));
    }

    #[test]
    fn adding_keeps_what_the_area_says() {
        let town = town();
        town.rules(|rules| {
            let mut flags = Flags::default();
            let words = flag::Value::parse(flag::Kind::Words, "home", &flag::Reading::default());
            assert!(flags.set(flag::BLOCKED_CMDS, words.unwrap()));
            rules.flags = Defaults::new(flags);
        });
        assert_eq!(
            lines("/plot flag add blocked-cmds spawn", &town.anna()),
            ["Flag blocked-cmds is home,spawn on plot 1;1 now."]
        );
        assert_eq!(
            lines("/plot 2;1 flag info blocked-cmds", &town.anna())[4],
            "On this plot: home, set for the whole area"
        );
    }

    #[test]
    fn each_value_needs_its_permission() {
        let town = town();
        let node = |rest: &str| format!("soulplots.set.flag.{rest}");
        let mut anna = town.ordinary(1);
        for flag in ["use", "mob-cap", "pvp", "greeting"] {
            anna = anna.without(&node(&format!("{flag}.*")));
        }
        anna = anna.without(&node("use.dirt")).without(&node("pvp.true"));
        for number in 21..=127 {
            anna = anna.without(&node(&format!("mob-cap.{number}")));
        }
        for (line, needed) in [
            ("/plot flag set use stone", None),
            ("/plot flag set use stone,dirt", Some("use.dirt")),
            ("/plot flag set pvp false", None),
            ("/plot flag set pvp true", Some("pvp.true")),
            ("/plot flag set mob-cap 20", None),
            ("/plot flag set mob-cap 21", Some("mob-cap.21")),
            ("/plot flag set greeting Hi", Some("greeting.*")),
            ("/plot 2;1 flag set pvp false", Some("other")),
        ] {
            let told = lines(line, &anna).remove(0);
            match needed {
                Some(needed) => assert!(told.ends_with(&format!("{}.", node(needed))), "{told}"),
                None => assert!(told.ends_with("on plot 1;1 now."), "{told}"),
            }
        }
    }

    #[test]
    fn values_are_suggested_by_flag() {
        let town = town();
        let offered = |line: &str| complete_line(COMMANDS, line, &town.anna());
        assert_eq!(offered("/plot flag set pvp t"), ["/plot flag set pvp true"]);
        assert_eq!(
            offered("/plot flag set use stone,#"),
            ["/plot flag set use stone,#signs"]
        );
        lines("/plot flag set use stone,dirt", &town.anna());
        assert_eq!(
            offered("/plot flag remove use d"),
            ["/plot flag remove use dirt"]
        );
    }
}
