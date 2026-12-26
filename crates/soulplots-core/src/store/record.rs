//! A plot as the JSON that stands in `plots.log`, made so that an admin can read and mend it.
//!
//! ```json
//! {"owner":"…","claimed":1766540000000,"trusted":["*"],"flags":{"pvp":"true"},"alias":"castle"}
//! ```
//!
//! Fields without a content are left out. A merged plot has `lots` instead of an owner: each id
//! with its owner and the sides it is joined at.

use std::borrow::Cow;
use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, Visitor};
use serde::ser::{Serialize, Serializer};
use soulkit::uuid;

use super::Fault;
use crate::flag::{Flag, Reading, Unread, Value};
use crate::grid::{PlotId, Side, Sides};
use crate::plot::{Comment, Home, Inbox, Lot, MAX_COMMENTS, Members, Plot, Rating, Role};

#[derive(serde::Serialize, serde::Deserialize)]
struct Record<'a> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<Player>,
    #[serde(default)]
    claimed: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    added: Vec<Who>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    trusted: Vec<Who>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    denied: Vec<Who>,
    #[serde(borrow, default, skip_serializing_if = "Pairs::is_empty")]
    flags: Pairs<Text<'a>, Text<'a>>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    alias: Option<Text<'a>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    home: Option<HomeRecord>,
    #[serde(default, skip_serializing_if = "Pairs::is_empty")]
    ratings: Pairs<Player, Vec<u8>>,
    #[serde(borrow, default, skip_serializing_if = "Vec::is_empty")]
    comments: Vec<CommentRecord<'a>>,
    #[serde(default, skip_serializing_if = "Pairs::is_empty")]
    lots: Pairs<Id, LotRecord>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct HomeRecord {
    x: f64,
    y: f64,
    z: f64,
    #[serde(default)]
    yaw: f32,
    #[serde(default)]
    pitch: f32,
}

impl From<Home> for HomeRecord {
    fn from(home: Home) -> Self {
        let [x, y, z] = home.at;
        Self {
            x,
            y,
            z,
            yaw: home.yaw,
            pitch: home.pitch,
        }
    }
}

impl From<HomeRecord> for Home {
    fn from(home: HomeRecord) -> Self {
        Self {
            at: [home.x, home.y, home.z],
            yaw: home.yaw,
            pitch: home.pitch,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CommentRecord<'a> {
    to: InboxName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    player: Option<Player>,
    #[serde(borrow)]
    name: Text<'a>,
    #[serde(default)]
    at: i64,
    #[serde(borrow)]
    text: Text<'a>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum InboxName {
    Owner,
    Public,
    Report,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct LotRecord {
    owner: Player,
    /// Letters of the sides, such as `es` for east and south.
    joins: Joins,
}

/// A plot as JSON.
pub(super) fn write(plot: &Plot) -> Result<String, String> {
    let list = |role| {
        let everybody = plot.members.everybody() == Some(role);
        let everybody = everybody.then_some(Who::Everybody);
        let players = plot.members.list(role).map(|id| Who::Player(Player(id)));
        everybody.into_iter().chain(players).collect()
    };
    let flags = plot.flags.iter().map(|(flag, value)| {
        let text = Cow::Owned(value.to_string());
        (Text(flag.name().into()), Text(text))
    });
    // What this version could not read, unless the flag has got another value since.
    let unread = plot.flags.unread().iter();
    let unread =
        unread.filter(|one| Flag::find(&one.name).is_none_or(|flag| !plot.flags.has(flag)));
    let foreign = plot.foreign().iter();
    let unread = unread
        .chain(foreign)
        .map(|one| (Text((&*one.name).into()), Text((&*one.text).into())));
    let more = plot.more();
    let ratings = more.map_or(&[][..], |more| &more.ratings).iter();
    let comments = more.map_or(&[][..], |more| &more.comments).iter();
    let first = plot.lots().first().map(|lot| Player(lot.owner()));
    let lots = plot.lots().iter().filter(|_| plot.is_merged());
    let record = Record {
        owner: first.filter(|_| !plot.is_merged()),
        claimed: plot.claimed_ms,
        added: list(Role::Added),
        trusted: list(Role::Trusted),
        denied: list(Role::Denied),
        flags: Pairs(flags.chain(unread).collect()),
        alias: plot.alias().map(|alias| Text(alias.into())),
        home: plot.home().map(HomeRecord::from),
        ratings: Pairs(
            ratings
                .map(|one| (Player(one.player), one.points.to_vec()))
                .collect(),
        ),
        comments: comments
            .map(|one| CommentRecord {
                to: match one.inbox {
                    Inbox::Owner => InboxName::Owner,
                    Inbox::Public => InboxName::Public,
                    Inbox::Report => InboxName::Report,
                },
                player: one.player.map(Player),
                name: Text((&*one.name).into()),
                at: one.at_ms,
                text: Text((&*one.text).into()),
            })
            .collect(),
        lots: Pairs(
            lots.map(|lot| {
                let (owner, joins) = (Player(lot.owner()), Joins(lot.joins()));
                (Id(lot.id()), LotRecord { owner, joins })
            })
            .collect(),
        ),
    };
    serde_json::to_string(&record).map_err(|error| error.to_string())
}

/// The plot with this id from its JSON. Flags this version cannot use are kept as they stand there.
pub(super) fn read(id: PlotId, json: &str, reading: &Reading<'_>) -> Result<Plot, Fault> {
    let record: Record<'_> =
        serde_json::from_str(json).map_err(|error| Fault::Form(error.to_string()))?;
    let lots = record.lots.0.iter();
    let lots: Vec<_> = lots
        .map(|(id, lot)| Lot::new(id.0, lot.owner.0, lot.joins.0))
        .collect();
    let mut plot = match record.owner {
        Some(owner) if lots.is_empty() => Plot::new(id, owner.0, record.claimed),
        None if !lots.is_empty() => Plot::merged(lots, record.claimed).map_err(Fault::Shape)?,
        _ => return Err(Fault::Owner),
    };
    if plot.id() != id {
        return Err(Fault::Base(plot.id()));
    }
    plot.members = members(&record)?;
    let mut unread = Vec::new();
    let reading = Reading {
        keeps_tags: true,
        ..*reading
    };
    for (name, text) in record.flags.0 {
        let Some(flag) = Flag::find(&name.0) else {
            plot.edit_more(|more| more.keep_foreign(&name.0, Some(&text.0)));
            continue;
        };
        let value = Value::parse(flag.kind(), &text.0, &reading);
        // The value is always of the flag's kind.
        if !value.is_ok_and(|value| plot.flags.set(flag, value)) {
            unread.push(Unread {
                name: name.0.into(),
                text: text.0.into(),
            });
        }
    }
    plot.flags.set_unread(unread);
    let alias = record.alias.as_ref().map(|alias| &*alias.0);
    plot.set_alias(alias).map_err(|_| Fault::Name)?;
    let is_plain = record.home.is_none() && record.ratings.is_empty() && record.comments.is_empty();
    if !is_plain {
        plot.edit_more(|more| {
            more.home = record.home.map(Home::from);
            let ratings = record.ratings.0.into_iter();
            more.ratings = ratings
                .map(|(player, points)| Rating {
                    player: player.0,
                    points: points.into(),
                })
                .collect();
            for one in record.comments {
                more.comment(
                    Comment {
                        inbox: match one.to {
                            InboxName::Owner => Inbox::Owner,
                            InboxName::Public => Inbox::Public,
                            InboxName::Report => Inbox::Report,
                        },
                        player: one.player.map(|player| player.0),
                        name: Arc::from(one.name.0),
                        at_ms: one.at,
                        text: Arc::from(one.text.0),
                    },
                    MAX_COMMENTS,
                );
            }
        });
    }
    Ok(plot)
}

fn members(record: &Record<'_>) -> Result<Members, Fault> {
    let mut members = Members::default();
    // Whoever stands in two lists counts as denied.
    for (role, list) in [
        (Role::Added, &record.added),
        (Role::Trusted, &record.trusted),
        (Role::Denied, &record.denied),
    ] {
        for who in list {
            match who {
                Who::Everybody => members.set_everybody(Some(role)),
                Who::Player(player) => {
                    members.put(player.0, role).map_err(|_| Fault::Members)?;
                }
            }
        }
    }
    Ok(members)
}

/// A text that is copied only if there are strokes in it. Numbers and switches an admin has
/// written without quotes are texts, too.
struct Text<'a>(Cow<'a, str>);

impl Serialize for Text<'_> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.0)
    }
}

impl<'de: 'a, 'a> Deserialize<'de> for Text<'a> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any;
        impl<'de> Visitor<'de> for Any {
            type Value = Text<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a text")
            }

            fn visit_borrowed_str<E: Error>(self, text: &'de str) -> Result<Self::Value, E> {
                Ok(Text(text.into()))
            }

            fn visit_str<E: Error>(self, text: &str) -> Result<Self::Value, E> {
                Ok(Text(text.to_owned().into()))
            }

            fn visit_bool<E: Error>(self, is_on: bool) -> Result<Self::Value, E> {
                Ok(Text(is_on.to_string().into()))
            }

            fn visit_i64<E: Error>(self, number: i64) -> Result<Self::Value, E> {
                Ok(Text(number.to_string().into()))
            }

            fn visit_u64<E: Error>(self, number: u64) -> Result<Self::Value, E> {
                Ok(Text(number.to_string().into()))
            }

            fn visit_f64<E: Error>(self, number: f64) -> Result<Self::Value, E> {
                Ok(Text(number.to_string().into()))
            }
        }
        from.deserialize_any(Any)
    }
}

/// Something that is written as a short text.
macro_rules! as_text {
    ($type:ident, $what:literal, $write:expr, $read:expr) => {
        impl Serialize for $type {
            fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                let write: fn(&Self) -> String = $write;
                to.serialize_str(&write(self))
            }
        }

        impl<'de> Deserialize<'de> for $type {
            fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                let text = Text::deserialize(from)?.0;
                let read: fn(&str) -> Option<Self> = $read;
                read(&text)
                    .ok_or_else(|| D::Error::custom(format_args!("\"{text}\" is no {}", $what)))
            }
        }
    };
}

#[derive(Clone, Copy)]
struct Player(u128);
as_text!(Player, "UUID", |player| uuid::write(player.0), |text| {
    uuid::read(text).map(Self)
});

struct Id(PlotId);
as_text!(Id, "plot id such as 3;-2", |id| id.0.to_string(), |text| {
    // One way to write it, or a later version's fields could not be found again.
    let id = PlotId::parse(text).filter(|id| id.to_string() == text);
    id.map(Self)
});

/// Somebody in a list.
enum Who {
    /// `*`.
    Everybody,
    Player(Player),
}
as_text!(
    Who,
    "UUID or *",
    |who| match who {
        Self::Everybody => "*".to_owned(),
        Self::Player(player) => uuid::write(player.0),
    },
    |text| match text {
        "*" => Some(Self::Everybody),
        text => uuid::read(text).map(|id| Self::Player(Player(id))),
    }
);

const SIDES: [(char, Side); 4] = [
    ('n', Side::North),
    ('e', Side::East),
    ('s', Side::South),
    ('w', Side::West),
];

struct Joins(Sides);
as_text!(
    Joins,
    "list of sides such as \"es\"",
    |joins| {
        let sides = SIDES.iter().filter(|(_, side)| joins.0.has(*side));
        sides.map(|(letter, _)| letter).collect()
    },
    |text| {
        let side = |letter| SIDES.iter().find(|(known, _)| *known == letter);
        text.chars()
            .try_fold(Sides::NONE, |all, letter| Some(all.with(side(letter)?.1)))
            .map(Self)
    }
);

/// An object that keeps its order.
struct Pairs<K, V>(Vec<(K, V)>);

impl<K, V> Default for Pairs<K, V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K, V> Pairs<K, V> {
    const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<K: Serialize, V: Serialize> Serialize for Pairs<K, V> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(self.0.iter().map(|(key, value)| (key, value)))
    }
}

impl<'de, K: Deserialize<'de>, V: Deserialize<'de>> Deserialize<'de> for Pairs<K, V> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All<K, V>(PhantomData<(K, V)>);
        impl<'de, K: Deserialize<'de>, V: Deserialize<'de>> Visitor<'de> for All<K, V> {
            type Value = Pairs<K, V>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("names with values in braces")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut pairs = Vec::new();
                while let Some(pair) = map.next_entry()? {
                    pairs.push(pair);
                }
                Ok(Pairs(pairs))
            }
        }
        from.deserialize_map(All(PhantomData))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag;

    const ID: PlotId = PlotId::new(1, -1);

    fn comes_back(plot: &Plot) {
        let json = write(plot).unwrap();
        let read = read(plot.id(), &json, &Reading::default());
        assert_eq!(read.as_ref(), Ok(plot), "{json}");
        assert!(!json.contains('\n'));
    }

    fn full() -> Plot {
        let mut plot = Plot::new(ID, 7, 1_766_540_000_000);
        for (player, role) in [(1, Role::Added), (2, Role::Trusted), (3, Role::Denied)] {
            plot.members.put(player, role).unwrap();
        }
        plot.members.set_everybody(Some(Role::Denied));
        plot.set_alias(Some("schloß\"\\")).unwrap();
        for (flag, text) in [
            (flag::PVP, "true"),
            (flag::GREETING, "Hi \"you\"\n"),
            (flag::PLOT_TITLE, r#""a" "b \"c\"""#),
            (flag::PRICE, "12.5"),
            (flag::FEED, "10 2"),
            (flag::KEEP, "1766540000000"),
        ] {
            let value = Value::parse(flag.kind(), text, &Reading::default()).unwrap();
            assert!(plot.flags.set(flag, value));
        }
        plot.edit_more(|more| more.keep_foreign("of-tomorrow", Some("1")));
        plot.edit_more(|more| {
            more.home = Some(Home {
                at: [0.5, 64.0, -3.25],
                yaw: 90.1,
                pitch: -4.0,
            });
            more.ratings.push(Rating {
                player: 9,
                points: [8, 3].into(),
            });
            for (inbox, player) in [(Inbox::Owner, None), (Inbox::Report, Some(4))] {
                more.comment(
                    Comment {
                        inbox,
                        player,
                        name: "Kim".into(),
                        at_ms: 5,
                        text: "Hi".into(),
                    },
                    MAX_COMMENTS,
                );
            }
        });
        plot
    }

    #[test]
    fn a_plot_is_read_as_it_was_written() {
        comes_back(&Plot::new(ID, 0, 0));
        comes_back(&full());
        let lots = [
            Lot::new(ID, 1, Sides::of(&[Side::East, Side::South])),
            Lot::new(ID.next(Side::East), 2, Sides::of(&[Side::West])),
            Lot::new(ID.next(Side::South), 1, Sides::of(&[Side::North])),
        ];
        comes_back(&Plot::merged(lots.to_vec(), 3).unwrap());
    }

    #[test]
    fn the_shape_of_the_file_stays() {
        let plot = Plot::new(ID, 7, 5);
        let owner = "00000000-0000-0000-0000-000000000007";
        assert_eq!(
            write(&plot).unwrap(),
            format!(r#"{{"owner":"{owner}","claimed":5}}"#)
        );
        // As somebody would write it by hand, and with fields of a later version.
        let json = format!(
            r#"{{ "flags": {{"PVP": true, "of-tomorrow": 5}}, "color": "red", "owner": "{}" }}"#,
            owner.replace('-', "")
        );
        let plot = read(ID, &json, &Reading::default()).unwrap();
        assert!(plot.is_owner(7) && plot.flags.is_on(flag::PVP));
        assert_eq!(&*plot.foreign()[0].name, "of-tomorrow");
        assert_eq!(&*plot.foreign()[0].text, "5");
    }

    #[test]
    fn a_value_that_cannot_be_used_is_kept() {
        let json = |plot: &Plot| write(plot).unwrap();
        let text = json(&Plot::new(ID, 7, 5)).replace('}', r#","flags":{"use":"stone,#new"}}"#);
        // Without the blocks of the server no list of blocks can be read.
        let mut plot = read(ID, &text, &Reading::default()).unwrap();
        assert!(!plot.flags.has(flag::USE));
        assert_eq!(json(&plot), text);
        plot.flags.set_unread(vec![Unread {
            name: "pvp".into(),
            text: "maybe".into(),
        }]);
        assert!(plot.flags.set(flag::PVP, Value::Switch(true)));
        assert!(json(&plot).ends_with(r#""flags":{"pvp":"true"}}"#));
    }

    #[test]
    fn what_makes_no_plot_is_refused() {
        let good = write(&full()).unwrap();
        assert!(read(ID, &good, &Reading::default()).is_ok());
        let owner = r#""owner":"00000000-0000-0000-0000-000000000007""#;
        for (from, to, fault) in [
            (owner, r#""owner":"Kim""#, None),
            (owner, r#""of":1"#, Some(Fault::Owner)),
            ("\"alias\":\"", "\"alias\":\"a ", Some(Fault::Name)),
            (owner, r#""lots":{"1;-1":{"owner":"*","joins":""}}"#, None),
        ] {
            let bad = good.replacen(from, to, 1);
            assert_ne!(bad, good);
            let read = read(ID, &bad, &Reading::default()).unwrap_err();
            assert!(
                fault
                    .as_ref()
                    .map_or(matches!(read, Fault::Form(_)), |fault| read == *fault),
                "{read:?}"
            );
        }
        let other = read(PlotId::new(0, 0), &good, &Reading::default());
        assert!(other.is_ok(), "a plot alone has the id of its key");
    }
}
