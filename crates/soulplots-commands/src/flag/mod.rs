//! What holds on a plot: showing and changing its flags.

mod about;
mod kind;
mod right;

use std::sync::Arc;

use soulkit::command::run::Answer;
use soulkit::message::Message;
use soulplots_core::flag::{Kind, MAX_BYTES, MAX_ENTRIES, Reading, StateTable, Value, Wrong};
use soulplots_core::plot::{AnyFlag, NotSet, Plot};
use soulplots_core::view::View;

use crate::access::{self, Spot};
use crate::{Asker, Command, SoulPlots, ask, look};

soulkit::area! { Command: overview, set, add, remove, list, info, music }

/// For the plots of others.
const OTHER: &str = "soulplots.set.flag.other";

/// All flags players can set, each with what it does and which values it takes.
pub fn described(view: &View) -> impl Iterator<Item = (AnyFlag, Message, Message)> {
    kind::settable(view).map(|flag| {
        let texts = (about::text(&flag), kind::explain(flag.kind()));
        (flag, texts.0, texts.1)
    })
}

/// What reading values needs of the server.
pub struct Values {
    states: Option<Arc<StateTable>>,
    now_ms: i64,
}

impl Values {
    pub fn of(caller: Asker<'_>) -> Self {
        let server = &caller.own().server;
        Self {
            states: server.states(),
            now_ms: server.now_ms(),
        }
    }

    pub fn reading(&self) -> Reading<'_> {
        Reading {
            states: self.states.as_deref(),
            now_ms: self.now_ms,
            keeps_tags: false,
        }
    }
}

/// Reads a value as a player types it.
pub fn read(caller: Asker<'_>, flag: &AnyFlag, text: &str) -> Result<Value, Message> {
    read_as(caller, flag, text, false)
}

/// The same for entries of a value that is there: with `keeps_tags` also with tags no data pack
/// has any more.
fn read_as(
    caller: Asker<'_>,
    flag: &AnyFlag,
    text: &str,
    keeps_tags: bool,
) -> Result<Value, Message> {
    let server = &caller.own().server;
    let values = Values::of(caller);
    let reading = Reading {
        keeps_tags,
        ..values.reading()
    };
    let kind = flag.kind();
    if kind == Kind::Blocks && reading.states.is_none() {
        return Err(Message::new("flag.no-blocks"));
    }
    let value = Value::parse(kind, text, &reading).map_err(|why| wrong(&why, flag, text))?;
    match &value {
        Value::Text(name) if kind == Kind::Item && !server.has_item(name) => {
            Err(Message::new("flag.unknown-item").arg(&**name))
        }
        _ => Ok(value),
    }
}

fn wrong(why: &Wrong, flag: &AnyFlag, text: &str) -> Message {
    let name = || Message::from(flag.name());
    match why {
        Wrong::Form => Message::new("flag.wrong")
            .arg(text)
            .arg(name())
            .arg(kind::explain(flag.kind())),
        Wrong::TooMany => Message::new("flag.too-many").arg(MAX_ENTRIES),
        Wrong::UnknownBlock(block) => Message::new("flag.unknown-block").arg(&**block),
        Wrong::UnknownTag(tag) => Message::new("flag.unknown-tag").arg(&**tag),
        Wrong::Everything => Message::new("flag.everything").arg(name()),
    }
}

/// Asks other plugins about a new value; `None` if the flag is taken away.
pub fn tell(
    caller: Asker<'_>,
    spot: Spot,
    flag: &AnyFlag,
    value: Option<&Value>,
) -> Result<(), Message> {
    let mut more = vec![("flag", flag.name().to_owned())];
    more.extend(value.map(|value| ("value", value.to_string())));
    ask::others(caller, "flag", spot, &more)
}

/// Gives a flag of a plot a value, or takes that away.
pub fn put(plot: &mut Plot, flag: &AnyFlag, value: Option<Value>) -> Result<(), Message> {
    flag.put(plot, value).map_err(|why| match why {
        NotSet::Kind => Message::new("access.changed"),
        NotSet::TooLarge => Message::new("flag.too-large")
            .arg(flag.name())
            .arg(MAX_BYTES / 1024),
    })
}

/// Changes one flag of a plot unless another plugin refuses it. `edit` gets what holds there now, the
/// area's value included, and answers with the new value, `None` taking it away.
fn change(
    caller: Asker<'_>,
    spot: Spot,
    flag: &AnyFlag,
    edit: impl FnOnce(Option<&Value>) -> Result<Option<Value>, Message>,
) -> Answer<SoulPlots> {
    change_as(caller, spot, OTHER, flag, edit)
}

/// The same with another permission for the plots of others.
fn change_as(
    caller: Asker<'_>,
    spot: Spot,
    other: &'static str,
    flag: &AnyFlag,
    edit: impl FnOnce(Option<&Value>) -> Result<Option<Value>, Message>,
) -> Answer<SoulPlots> {
    let right = access::manage(caller, spot, other)?;
    let seen = caller.own();
    let area = access::area(&seen.view, spot)?;
    let (_, plot) = access::owned(area, spot.id)?;
    let values = Values::of(caller);
    let reading = values.reading();
    let own = flag.of_plot(plot, &reading);
    let old = own
        .clone()
        .or_else(|| flag.of_area(&area.rules.flags, &reading))
        .or_else(|| flag.by_default(&reading));
    let value = edit(old.as_ref())?;
    tell(caller, spot, flag, value.as_ref())?;
    seen.change_plot(spot, right, |plot| {
        // Somebody else may have changed it since.
        if flag.of_plot(plot, &reading) != own {
            return Err(Message::new("access.changed"));
        }
        put(plot, flag, value.clone())
    })?;
    let name = Message::from(flag.name());
    let id = Message::from(look::typed(&seen.view, spot));
    let line = match value {
        Some(value) => Message::new("flag.done")
            .arg(name)
            .arg(value.to_string())
            .arg(id),
        None => Message::new("flag.gone").arg(name).arg(id),
    };
    Ok(line.into())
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
    fn flags_of_other_plugins_are_flags_like_ours() {
        let town = town();
        let flag = |name: &str, kind, default: Option<&str>, is_hidden| flag::Foreign {
            name: name.into(),
            kind,
            default: default.map(Into::into),
            help: "What the shop sells.".into(),
            is_hidden,
        };
        town.describe([
            flag("goods", flag::Kind::Words, Some("axe"), false),
            flag("floor", flag::Kind::Blocks, None, false),
            flag("goods-data", flag::Kind::Text, None, true),
        ]);
        let typed = |line: &str| lines(line, &town.anna());
        for (line, told) in [
            ("add goods bow", "Flag goods is axe,bow on plot 1;1 now."),
            ("remove goods axe", "Flag goods is bow on plot 1;1 now."),
            ("set floor #signs", "Flag floor is #signs on plot 1;1 now."),
            ("set floor stome", "There is no block stome."),
            (
                "remove floor",
                "Flag floor does not say anything on plot 1;1 any more.",
            ),
            ("set good x", "There is no flag good. Did you mean goods?"),
            ("set goods-data x", "There is no flag goods-data."),
        ] {
            assert_eq!(typed(&format!("/plot flag {line}"))[0], told, "{line}");
        }
        assert_eq!(
            typed("/plot flag info goods")[1..4],
            [
                "What the shop sells.",
                "Values: words with commas in between",
                "On this plot: bow, set on the plot"
            ]
        );
        assert!(typed("/plot info").contains(&"Flags: goods=bow".to_owned()));
        let list = typed("/plot flag list").concat();
        assert!(list.contains("goods") && !list.contains("goods-data"));
        let offered = |line: &str| complete_line(COMMANDS, line, &town.anna());
        assert_eq!(offered("/plot flag set goo"), ["/plot flag set goods"]);
        let denied = town.ordinary(1).without("soulplots.set.flag.goods");
        let told = lines("/plot flag set goods hoe", &denied).remove(0);
        assert!(told.ends_with("soulplots.set.flag.goods."), "{told}");
        let much = "a".repeat(flag::MAX_BYTES - "bow".len());
        town.change(1, 1, |plot| {
            let set = plot.edit_more(|more| more.set_foreign("goods-data", Some(&much)));
            assert_eq!(set, Ok(()));
        });
        assert_eq!(
            typed("/plot flag set goods hoe")[0],
            "Flag goods is hoe on plot 1;1 now."
        );
        assert!(typed("/plot flag set goods hoes")[0].starts_with("The flag goods has too much"));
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
