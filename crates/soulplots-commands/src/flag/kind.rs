//! The types of arguments of these commands, and what values a flag can have.

use soulkit::command::kind::{Kind as Argument, Rest};
use soulkit::command::{Caller, Fault, Offers};
use soulkit::message::Message;
use soulplots_core::flag::{Flag, Kind};

use crate::{Asker, SoulPlots, access, look};

/// How many similar names are offered.
const SIMILAR: usize = 3;
/// How many blocks are suggested.
const OFFERED: usize = 50;

/// A flag players can set.
#[derive(Debug)]
pub struct OneFlag;

/// All flags players can set.
pub fn settable() -> impl Iterator<Item = Flag> {
    Flag::all().filter(|flag| !flag.is_internal())
}

impl Argument<SoulPlots> for OneFlag {
    type Value = Flag;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<Flag, Fault> {
        let flag = settable().find(|flag| flag.name().eq_ignore_ascii_case(text));
        flag.ok_or_else(|| Fault::all(text, unknown(text)))
    }

    fn suggest(&self, _: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        settable().for_each(|flag| offers.add(flag.name()));
    }

    fn explain(&self) -> Message {
        Message::new("flag.kind.flag")
    }
}

/// With up to three names that could have been meant.
fn unknown(text: &str) -> Message {
    let unknown = Message::new("flag.unknown").arg(look::value(text));
    let typed = text.to_ascii_lowercase();
    let most = (typed.len() / 3).max(1);
    let far = |name: &str| {
        if typed.len() > 2 && name.contains(&*typed) {
            0
        } else {
            distance(typed.as_bytes(), name.as_bytes())
        }
    };
    let names = settable().map(|flag| (far(flag.name()), flag.name()));
    let mut names: Vec<_> = names.filter(|(far, _)| *far <= most).collect();
    if names.is_empty() {
        return unknown;
    }
    names.sort_unstable();
    names.truncate(SIMILAR);
    let names = look::list(names.into_iter().map(|(_, name)| Message::text(name)));
    let similar = Message::new("flag.similar").arg(names);
    Message::join([unknown, Message::text(" "), similar])
}

/// How many letters have to be added, left out or replaced to get from one to the other.
fn distance(one: &[u8], other: &[u8]) -> usize {
    let mut last: Vec<usize> = (0..=other.len()).collect();
    for (row, a) in one.iter().enumerate() {
        let mut diagonal = row;
        last[0] = row + 1;
        for (column, b) in other.iter().enumerate() {
            let replaced = diagonal + usize::from(a != b);
            diagonal = last[column + 1];
            last[column + 1] = replaced.min(last[column] + 1).min(diagonal + 1);
        }
    }
    last[other.len()]
}

/// The value of the flag in front of it: the rest of the line, as it is typed.
#[derive(Debug)]
pub struct ValueOfFlag;

impl Argument<SoulPlots> for ValueOfFlag {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let Some(flag) = offers.earlier("flag").and_then(Flag::find) else {
            return;
        };
        match flag.kind() {
            Kind::Switch => ["true", "false"].iter().for_each(|text| offers.add(text)),
            Kind::Choice(choices) => choices.iter().for_each(|names| offers.add(names[0])),
            Kind::Until => ["true", "1w"].iter().for_each(|text| offers.add(text)),
            Kind::Blocks => blocks(caller, offers),
            _ => {}
        }
    }

    fn explain(&self) -> Message {
        Message::new("flag.kind.value")
    }

    fn rest(&self) -> Rest {
        Rest::All
    }
}

/// The blocks and tags that begin like the last entry of the list.
fn blocks(caller: Asker<'_>, offers: &mut Offers<'_>) {
    let Some(states) = caller.own().server.states() else {
        return;
    };
    let start = offers.typed.rfind(',').map_or(0, |comma| comma + 1);
    let typed = offers.typed.get(start..).unwrap_or_default();
    let typed = typed.to_ascii_lowercase();
    offers.from(start);
    let short = |name: &str| name.strip_prefix("minecraft:").unwrap_or(name).to_owned();
    let names = states.blocks().iter().map(|block| short(block.name()));
    let tags = states.tags().map(|tag| format!("#{}", short(tag)));
    let fitting = names.chain(tags).filter(|name| name.starts_with(&typed));
    fitting.take(OFFERED).for_each(|name| offers.add(&name));
}

/// The same when something is taken out of the value: only what is in it.
#[derive(Debug)]
pub struct EntryOfFlag;

impl Argument<SoulPlots> for EntryOfFlag {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let Some(flag) = offers.earlier("flag").and_then(Flag::find) else {
            return;
        };
        let Ok(spot) = access::spot(caller, None) else {
            return;
        };
        let area = caller.own().view.area(spot.area);
        let plot = area.and_then(|area| access::owned(area, spot.id).ok());
        if let Some(value) = plot.and_then(|(_, plot)| plot.flags.get(flag)) {
            let start = offers.typed.rfind(',').map_or(0, |comma| comma + 1);
            offers.from(start);
            value.entries().iter().for_each(|entry| offers.add(entry));
        }
    }

    fn explain(&self) -> Message {
        Message::new("flag.kind.entry")
    }

    fn rest(&self) -> Rest {
        Rest::All
    }
}

/// What values there are.
pub fn explain(kind: Kind) -> Message {
    Message::new(match kind {
        Kind::Switch => "flag.values.switch",
        Kind::Whole => "flag.values.whole",
        Kind::Decimal => "flag.values.decimal",
        Kind::Choice(choices) => {
            let names = choices.iter().map(|names| Message::text(names[0]));
            return Message::new("flag.values.choice").arg(look::list(names));
        }
        Kind::Text => "flag.values.text",
        Kind::TwoTexts => "flag.values.two-texts",
        Kind::Item => "flag.values.item",
        Kind::Blocks => "flag.values.blocks",
        Kind::Words => "flag.values.words",
        Kind::Interval => "flag.values.interval",
        Kind::Until => "flag.values.until",
        Kind::Moment => "flag.values.moment",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistyped_names_are_close() {
        for (one, other, far) in [
            ("pvp", "pvp", 0),
            ("pvo", "pvp", 1),
            ("", "fly", 3),
            ("us", "use", 1),
        ] {
            assert_eq!(distance(one.as_bytes(), other.as_bytes()), far);
        }
    }
}
