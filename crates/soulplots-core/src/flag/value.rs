//! The values of flags, read from what players and files write.

use std::fmt;
use std::sync::Arc;

use souledit_core::common::state::StateTable;

use super::BlockList;

/// Entries of one list.
pub const MAX_ENTRIES: usize = 4096;

/// What values a flag has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `true` or `false`.
    Switch,
    /// A whole number from 0 on.
    Whole,
    /// A number from 0 on.
    Decimal,
    /// One of these; each with its other names behind it.
    Choice(&'static [&'static [&'static str]]),
    /// Any text.
    Text,
    /// Two texts in quotes; the second one may be missing.
    TwoTexts,
    /// The name of an item. Whether there is one, only the server knows.
    Item,
    /// Blocks, states of blocks and tags, with a comma in between.
    Blocks,
    /// Words with a comma in between.
    Words,
    /// Seconds from 1 on, and an amount, which is 1 if it is missing.
    Interval,
    /// `true` for ever, or a time from now on, such as `5w3h`. Files have milliseconds since 1970.
    Until,
    /// Milliseconds since 1970.
    Moment,
}

/// The value of a flag. [`fmt::Display`] writes it so that [`Value::parse`] reads the same again.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    /// Of [`Kind::Switch`].
    Switch(bool),
    /// Of [`Kind::Whole`].
    Whole(u32),
    /// Of [`Kind::Decimal`].
    Decimal(Decimal),
    /// Of [`Kind::Choice`]: the first of its names.
    Choice(&'static str),
    /// Of [`Kind::Text`] and [`Kind::Item`], the latter in lower case and without `minecraft:`.
    Text(Arc<str>),
    /// Of [`Kind::TwoTexts`].
    TwoTexts(Arc<[Box<str>; 2]>),
    /// Of [`Kind::Blocks`].
    Blocks(Arc<BlockList>),
    /// Of [`Kind::Words`]: in lower case, each once.
    Words(Arc<[Box<str>]>),
    /// Of [`Kind::Interval`].
    Interval {
        /// So often.
        seconds: u32,
        /// So much each time.
        amount: u32,
    },
    /// Of [`Kind::Until`]: without an end.
    Forever,
    /// Of [`Kind::Until`] and [`Kind::Moment`], in milliseconds since 1970.
    Moment(i64),
}

/// A finite number from 0 on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Decimal(u64);

/// What reading a value needs besides the text.
#[derive(Clone, Copy, Debug, Default)]
pub struct Reading<'a> {
    /// The blocks of the server. Without them no list of blocks can be read.
    pub states: Option<&'a StateTable>,
    /// The time, in milliseconds since 1970.
    pub now_ms: i64,
    /// Whether a list of blocks may have a tag nobody knows, which means no block until a data pack
    /// brings it: for what is stored already.
    pub keeps_tags: bool,
}

/// Why a text is no value of a kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// It does not have the form of this kind.
    Form,
    /// The list has more than [`MAX_ENTRIES`].
    TooMany,
    /// There is no such block.
    UnknownBlock(Arc<str>),
    /// There is no such tag.
    UnknownTag(Arc<str>),
    /// `*` does not stand for all blocks.
    Everything,
}

impl Decimal {
    /// `None` for what is not finite or below 0.
    pub fn new(number: f64) -> Option<Self> {
        // Adding 0 turns -0 into 0, so that equal numbers have equal bits.
        (number.is_finite() && number >= 0.0).then(|| Self((number + 0.0).to_bits()))
    }

    /// The number.
    pub const fn get(self) -> f64 {
        f64::from_bits(self.0)
    }
}

impl Value {
    /// Reads what a player types or a file has.
    pub fn parse(kind: Kind, text: &str, reading: &Reading<'_>) -> Result<Self, Wrong> {
        let word = text.trim();
        let is = |name: &str| word.eq_ignore_ascii_case(name);
        let value = match kind {
            Kind::Switch if is("true") => Some(Self::Switch(true)),
            Kind::Switch if is("false") => Some(Self::Switch(false)),
            Kind::Switch => None,
            Kind::Whole => word.parse().ok().map(Self::Whole),
            Kind::Decimal => word.parse().ok().and_then(Decimal::new).map(Self::Decimal),
            Kind::Choice(choices) => choices
                .iter()
                .find(|names| names.iter().any(|name| is(name)))
                .map(|names| Self::Choice(names[0])),
            Kind::Text => Some(Self::Text(text.into())),
            Kind::TwoTexts => two_texts(word).map(|texts| Self::TwoTexts(texts.into())),
            Kind::Item => item(word).map(|name| Self::Text(name.into())),
            Kind::Blocks => {
                let table = reading.states.ok_or(Wrong::Form)?;
                return BlockList::parse(word, table, reading.keeps_tags)
                    .map(|list| Self::Blocks(list.into()));
            }
            Kind::Words => return words(word),
            Kind::Interval => interval(word),
            Kind::Until if is("true") => Some(Self::Forever),
            Kind::Until => word
                .parse()
                .ok()
                .or_else(|| reading.now_ms.checked_add(span_ms(word)?))
                .map(Self::Moment),
            Kind::Moment => word.parse().ok().map(Self::Moment),
        };
        value.ok_or(Wrong::Form)
    }

    /// Whether a flag of this kind can have it.
    pub fn is(&self, kind: Kind) -> bool {
        match self {
            Self::Switch(_) => kind == Kind::Switch,
            Self::Whole(_) => kind == Kind::Whole,
            Self::Decimal(_) => kind == Kind::Decimal,
            Self::Choice(name) => {
                matches!(kind, Kind::Choice(all) if all.iter().any(|names| names[0] == *name))
            }
            Self::Text(_) => matches!(kind, Kind::Text | Kind::Item),
            Self::TwoTexts(_) => kind == Kind::TwoTexts,
            Self::Blocks(_) => kind == Kind::Blocks,
            Self::Words(_) => kind == Kind::Words,
            Self::Interval { .. } => kind == Kind::Interval,
            Self::Forever => kind == Kind::Until,
            Self::Moment(_) => matches!(kind, Kind::Until | Kind::Moment),
        }
    }

    /// Whether a flag with this value is on: everything but `false` and `disabled`.
    pub fn is_on(&self) -> bool {
        !matches!(
            self,
            Self::Switch(false) | Self::Choice("disabled" | "false")
        )
    }

    /// What `/plot flag add` makes of this value and a new one: both lists in one; for all other
    /// kinds the new one.
    pub fn with(&self, new: &Self) -> Result<Self, Wrong> {
        match (self, new) {
            (Self::Blocks(old), Self::Blocks(new)) => old
                .with(new)
                .map(|list| Self::Blocks(list.into()))
                .ok_or(Wrong::TooMany),
            (Self::Words(old), Self::Words(new)) => {
                let new = new.iter().filter(|word| !old.contains(word));
                let all: Arc<[_]> = old.iter().chain(new).cloned().collect();
                if all.len() > MAX_ENTRIES {
                    return Err(Wrong::TooMany);
                }
                Ok(Self::Words(all))
            }
            _ => Ok(new.clone()),
        }
    }

    /// The entries of a list, each as a permission names it; empty for all other kinds.
    pub fn entries(&self) -> Vec<&str> {
        match self {
            Self::Blocks(list) => list.entries().iter().map(AsRef::as_ref).collect(),
            Self::Words(words) => words.iter().map(AsRef::as_ref).collect(),
            _ => Vec::new(),
        }
    }
}

/// `"one" "two"`, where `\"` and `\\` stand for a quote and a stroke inside.
fn two_texts(text: &str) -> Option<[Box<str>; 2]> {
    let mut texts = [String::new(), String::new()];
    let mut letters = text.chars();
    let mut count = 0;
    while let Some(letter) = letters.next() {
        if letter == ' ' {
            continue;
        }
        let text = texts.get_mut(count).filter(|_| letter == '"')?;
        loop {
            match letters.next()? {
                '"' => break,
                '\\' => text.push(letters.next()?),
                letter => text.push(letter),
            }
        }
        count += 1;
    }
    (count > 0).then(|| texts.map(Into::into))
}

fn item(text: &str) -> Option<String> {
    let name = text.to_lowercase();
    let name = name.strip_prefix("minecraft:").unwrap_or(&name);
    let is_fine = |letter: char| {
        letter.is_ascii_lowercase() || letter.is_ascii_digit() || "_-./:".contains(letter)
    };
    (!name.is_empty() && name.chars().all(is_fine)).then(|| name.to_owned())
}

fn words(text: &str) -> Result<Value, Wrong> {
    let mut words: Vec<Box<str>> = Vec::new();
    for word in text.split(',') {
        let word = word.trim().to_lowercase();
        let is_new = !word.is_empty() && words.iter().all(|known| **known != *word);
        if is_new && words.len() == MAX_ENTRIES {
            return Err(Wrong::TooMany);
        }
        if is_new {
            words.push(word.into());
        }
    }
    if words.is_empty() {
        return Err(Wrong::Form);
    }
    Ok(Value::Words(words.into()))
}

fn interval(text: &str) -> Option<Value> {
    let mut numbers = text
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u32>().ok());
    let seconds = numbers.next()??;
    let amount = numbers.next().unwrap_or(Some(1))?;
    (seconds > 0 && numbers.next().is_none()).then_some(Value::Interval { seconds, amount })
}

/// The milliseconds of a time such as `5w3h`.
fn span_ms(text: &str) -> Option<i64> {
    let (mut sum, mut number) = (0_i64, None::<i64>);
    for letter in text.chars() {
        if let Some(digit) = letter.to_digit(10) {
            let so_far = number.unwrap_or(0).checked_mul(10)?;
            number = Some(so_far.checked_add(digit.into())?);
            continue;
        }
        let seconds = match letter.to_ascii_lowercase() {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            'd' => 86_400,
            'w' => 604_800,
            'y' => 31_536_000,
            _ => return None,
        };
        let part = number.take()?.checked_mul(seconds * 1000)?;
        sum = sum.checked_add(part)?;
    }
    (number.is_none() && sum > 0).then_some(sum)
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let quoted = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
        match self {
            Self::Switch(on) => write!(f, "{on}"),
            Self::Whole(number) => write!(f, "{number}"),
            Self::Decimal(number) => write!(f, "{}", number.get()),
            Self::Choice(name) => f.write_str(name),
            Self::Text(text) => f.write_str(text),
            Self::TwoTexts(texts) => {
                write!(f, "\"{}\" \"{}\"", quoted(&texts[0]), quoted(&texts[1]))
            }
            Self::Blocks(_) | Self::Words(_) => f.write_str(&self.entries().join(",")),
            Self::Interval { seconds, amount } => write!(f, "{seconds} {amount}"),
            Self::Forever => f.write_str("true"),
            Self::Moment(ms) => write!(f, "{ms}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use souledit_core::common::state::{DataVersion, StateInfo, StateTableBuilder};
    use soulkit_protect::BlockState;

    use super::*;
    use crate::flag::{self, Flag};

    /// Air, stone, a door with two states, a sign; the last two in tags.
    fn table() -> StateTable {
        let mut builder = StateTableBuilder::new(DataVersion(1));
        let mut first = 0;
        for (name, states) in [
            ("minecraft:air", &[""][..]),
            ("minecraft:stone", &[""]),
            ("minecraft:oak_door", &["[open=true]", "[open=false]"]),
            ("minecraft:oak_sign", &[""]),
        ] {
            let info = |state: &&str| StateInfo {
                text: format!("{name}{state}"),
                ..StateInfo::default()
            };
            let id = StateId::new(first).unwrap();
            builder
                .add_block(name, id, id, states.iter().map(info))
                .unwrap();
            first += u32::try_from(states.len()).unwrap();
        }
        builder.add_tag("minecraft:signs", ["oak_sign"]).unwrap();
        builder.finish().unwrap()
    }
    use souledit_core::common::state::StateId;

    const NOW: i64 = 1_000_000;

    fn read(flag: Flag, text: &str) -> Result<Value, Wrong> {
        let table = table();
        let reading = Reading {
            states: Some(&table),
            now_ms: NOW,
            keeps_tags: false,
        };
        Value::parse(flag.kind(), text, &reading)
    }

    #[test]
    fn values_are_written_as_they_are_read() {
        for (flag, text, written) in [
            (flag::PVP, "TRUE", "true"),
            (flag::MOB_CAP, "20", "20"),
            (flag::PRICE, "12.5", "12.5"),
            (flag::FLY, "true", "enabled"),
            (flag::LIQUID_FLOW, "false", "disabled"),
            (flag::GAMEMODE, "1", "creative"),
            (flag::GREETING, "Hi, you ", "Hi, you "),
            (flag::PLOT_TITLE, r#""a \"b\"" "c""#, r#""a \"b\"" "c""#),
            (flag::PLOT_TITLE, r#""one""#, r#""one" """#),
            (flag::MUSIC, "minecraft:Music_Disc_Cat", "music_disc_cat"),
            (flag::USE, "stone, #minecraft:signs,stone", "stone,#signs"),
            (flag::USE, "oak_door[open=true]", "oak_door[open=true]"),
            (flag::BLOCKED_CMDS, "Home, spawn", "home,spawn"),
            (flag::HEAL, "5", "5 1"),
            (flag::FEED, "10 3", "10 3"),
            (flag::KEEP, "true", "true"),
            (flag::KEEP, "1d2h", "94600000"),
            (flag::KEEP, "77", "77"),
        ] {
            let value = read(flag, text).unwrap();
            assert_eq!(value.to_string(), written);
            assert!(value.is(flag.kind()));
            assert_eq!(read(flag, written), Ok(value));
        }
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for (flag, text) in [
            (flag::PVP, "yes"),
            (flag::MOB_CAP, "-1"),
            (flag::PRICE, "-0.5"),
            (flag::PRICE, "inf"),
            (flag::HEAL, "0"),
            (flag::HEAL, "1 2 3"),
            (flag::KEEP, "false"),
            (flag::KEEP, "5w3"),
            (flag::KEEP, "99999999999999999999d"),
            (flag::PLOT_TITLE, "hello"),
            (flag::PLOT_TITLE, r#""a" "b" "c""#),
            (flag::MUSIC, "a b"),
            (flag::USE, "oak_door[open=maybe]"),
            (flag::USE, ""),
        ] {
            assert_eq!(read(flag, text), Err(Wrong::Form), "{flag:?} {text}");
        }
        assert_eq!(read(flag::USE, "*"), Err(Wrong::Everything));
        let unknown = Err(Wrong::UnknownBlock("stome".into()));
        assert_eq!(read(flag::USE, "stome"), unknown);
        assert_eq!(read(flag::USE, "#a"), Err(Wrong::UnknownTag("a".into())));
    }

    #[test]
    fn a_list_of_blocks_has_their_states() {
        let states = |text| {
            let Ok(Value::Blocks(list)) = read(flag::USE, text) else {
                panic!("{text}");
            };
            let all = (0..6).filter(|&state| list.has(BlockState(state)));
            all.collect::<Vec<_>>()
        };
        assert_eq!(states("stone"), [1]);
        assert_eq!(states("oak_door,stone"), [1, 2, 3]);
        assert_eq!(states("oak_door[open=false],#signs"), [3, 4]);
    }

    #[test]
    fn lists_grow_and_everything_else_is_replaced() {
        let both = |flag, old, new| {
            let (old, new) = (read(flag, old).unwrap(), read(flag, new).unwrap());
            old.with(&new).unwrap().to_string()
        };
        assert_eq!(both(flag::USE, "stone", "#signs,stone"), "stone,#signs");
        assert_eq!(both(flag::BLOCKED_CMDS, "a", "b,a"), "a,b");
        assert_eq!(both(flag::GREETING, "a", "b"), "b");
    }
}
