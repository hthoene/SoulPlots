//! `/plot flag list`: all flags, sorted by their values.

use soulkit::message::Message;
use soulplots_core::flag::Kind;

use super::{about, kind};
use crate::{Command, PLOT, look};

pub const COMMAND: Command = Command::new(
    &["flag list", "setflag list", "f list"],
    "soulplots.flag.list",
    |_, call| {
        let view = &call.own().view;
        let mut lines = vec![Message::new("flag.list.title").heading()];
        for (key, group) in GROUPS {
            let flags = kind::settable(view).filter(|flag| group_of(flag.kind()) == group);
            let names = flags.map(|flag| {
                let command = format!("/plot flag info {}", flag.name());
                look::runs(Message::text(flag.name()), command, about::text(&flag))
            });
            lines.push(Message::new(key).arg(Message::listed(names)));
        }
        Ok(lines.into())
    },
)
.within(&PLOT)
.text("flag.list");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Switch,
    Number,
    Choice,
    Text,
    List,
    Time,
}

const GROUPS: [(&str, Sort); 6] = [
    ("flag.list.switches", Sort::Switch),
    ("flag.list.numbers", Sort::Number),
    ("flag.list.choices", Sort::Choice),
    ("flag.list.texts", Sort::Text),
    ("flag.list.lists", Sort::List),
    ("flag.list.times", Sort::Time),
];

const fn group_of(kind: Kind) -> Sort {
    match kind {
        Kind::Switch => Sort::Switch,
        Kind::Whole | Kind::Decimal => Sort::Number,
        Kind::Choice(_) => Sort::Choice,
        Kind::Text | Kind::TwoTexts | Kind::Item => Sort::Text,
        Kind::Blocks | Kind::Words => Sort::List,
        Kind::Interval | Kind::Until | Kind::Moment => Sort::Time,
    }
}
