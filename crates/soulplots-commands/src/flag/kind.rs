//! The types of arguments of these commands, and what values a flag can have.

use soulkit::command::kind::{Kind as Argument, Rest};
use soulkit::command::{Caller, Fault, Offers};
use soulkit::message::{Message, Tone};
use soulplots_core::flag::{Flag, Kind};
use soulplots_core::plot::AnyFlag;
use soulplots_core::view::View;

use super::Values;
use crate::kind::offer_blocks;
use crate::{SoulPlots, access, look};

/// How many similar names are offered.
const SIMILAR: usize = 3;

/// A flag players can set.
#[derive(Debug)]
pub struct OneFlag;

/// All flags players can set, those of other plugins last.
pub fn settable(view: &View) -> impl Iterator<Item = AnyFlag> {
    let foreign = view.foreign().visible().cloned().map(AnyFlag::Foreign);
    let own = Flag::all().filter(|flag| !flag.is_internal());
    own.map(AnyFlag::Own).chain(foreign)
}

/// The flag in front of what is typed.
fn earlier(caller: &dyn Caller<SoulPlots>, offers: &Offers<'_>) -> Option<AnyFlag> {
    let flag = AnyFlag::find(offers.earlier("flag")?, caller.own().view.foreign())?;
    (!flag.is_internal()).then_some(flag)
}

impl Argument<SoulPlots> for OneFlag {
    type Value = AnyFlag;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulPlots>) -> Result<AnyFlag, Fault> {
        let view = &caller.own().view;
        let flag = AnyFlag::find(text, view.foreign()).filter(|flag| !flag.is_internal());
        flag.ok_or_else(|| Fault::all(text, unknown(text, view)))
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        settable(&caller.own().view).for_each(|flag| offers.add(flag.name()));
    }

    fn explain(&self) -> Message {
        Message::new("flag.kind.flag")
    }
}

/// With up to three names that could have been meant.
fn unknown(text: &str, view: &View) -> Message {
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
    let names = settable(view).map(|flag| (far(flag.name()), flag.name().to_owned()));
    let mut names: Vec<_> = names.filter(|(far, _)| *far <= most).collect();
    if names.is_empty() {
        return unknown;
    }
    names.sort_unstable();
    names.truncate(SIMILAR);
    let names = Message::listed(names.into_iter().map(|(_, name)| Message::typed(name)));
    let similar = Message::new("flag.similar").arg(names).tone(Tone::Quiet);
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
        let Some(flag) = earlier(caller, offers) else {
            return;
        };
        match flag.kind() {
            Kind::Switch => ["true", "false"].iter().for_each(|text| offers.add(text)),
            Kind::Choice(choices) => choices.iter().for_each(|names| offers.add(names[0])),
            Kind::Until => ["true", "1w"].iter().for_each(|text| offers.add(text)),
            Kind::Blocks => offer_blocks(caller, offers, "#"),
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

/// What is taken out of the value of the flag in front of it: only what is in it.
#[derive(Debug)]
pub struct EntryOfFlag;

impl Argument<SoulPlots> for EntryOfFlag {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let Some(flag) = earlier(caller, offers) else {
            return;
        };
        let Ok(spot) = access::spot(caller, None) else {
            return;
        };
        let area = caller.own().view.area(spot.area);
        let plot = area.and_then(|area| access::owned(area, spot.id).ok());
        if let Some(value) =
            plot.and_then(|(_, plot)| flag.of_plot(plot, &Values::of(caller).reading()))
        {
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
            return Message::new("flag.values.choice").arg(Message::listed(names));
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
