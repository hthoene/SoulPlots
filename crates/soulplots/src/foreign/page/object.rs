//! A plot as the values of its page.

use std::collections::BTreeMap;

use soulkit_api::{Fields, Form, Unknown, Value as Sent, Wrong};
use soulkit_server::sdk::Uuid;
use soulkit_server::sdk::calls::Data;
use soulplots_commands::access::Spot;
use soulplots_core::flag::{Flag, ForeignFlags, Kind, Reading, Value};
use soulplots_core::grid::PlotId;
use soulplots_core::plot::{AnyFlag, Plot, Role};
use soulplots_core::settings::TimeFormat;
use soulplots_core::view::{Area, View};

/// Everybody, as an entry of a list of people.
pub const EVERYBODY: &str = "n:*";

/// The lists of people.
pub const LISTS: [(&str, Role); 3] = [
    ("trusted", Role::Trusted),
    ("added", Role::Added),
    ("denied", Role::Denied),
];

/// What follows from the rest of a plot, or is changed by its buttons.
pub const DERIVED: [&str; 10] = [
    "area",
    "plot",
    "owners",
    "parts",
    "merged",
    "claimed",
    "finished",
    "home",
    "busy",
    "set-flags",
];

/// The values of a plot by their paths, each as `SoulPlots` itself writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Object(pub BTreeMap<String, Data>);

impl Sent for Object {
    fn form() -> Form {
        BTreeMap::<String, Data>::form()
    }

    fn into_data(self) -> Data {
        Data::Fields(self.0)
    }

    fn read(data: &Data, unknown: Unknown) -> Result<Self, Wrong> {
        let mut values = BTreeMap::read(data, unknown)?;
        for (path, value) in &mut values {
            let tidy = match path.strip_prefix("flags.") {
                // Of those of other plugins only the plots know the kind.
                Some(flag) => Flag::find(flag).and_then(|flag| tidy(flag.kind(), value)),
                None if path == "alias" => Some(text(value).trim().into()),
                None if LISTS.iter().any(|(list, _)| list == path) => {
                    let (everybody, players) = people(Some(value));
                    stranger(value).is_none().then(|| list(everybody, players))
                }
                None => None,
            };
            // What cannot be read is refused later, with the reason.
            if let Some(tidy) = tidy {
                *value = tidy;
            }
        }
        Ok(Self(values))
    }

    fn size(&self) -> usize {
        self.0.size()
    }
}

impl Fields for Object {}

/// A text; empty if it is none.
pub fn text(data: &Data) -> &str {
    match data {
        Data::Text(text) => text,
        _ => "",
    }
}

/// A player as a panel names one.
pub fn uuid(player: u128) -> String {
    match Uuid::from_u128(player).into() {
        Data::Text(uuid) => uuid,
        _ => String::new(),
    }
}

/// Whether everybody is in a list, and the players in it, each once and in order.
pub fn people(list: Option<&Data>) -> (bool, Vec<u128>) {
    let Some(Data::List(all)) = list else {
        return (false, Vec::new());
    };
    let everybody = all.iter().any(|one| text(one) == EVERYBODY);
    let players = all.iter().filter_map(|one| one.to::<Uuid>().ok());
    let mut players: Vec<_> = players.map(Uuid::to_u128).collect();
    players.sort_unstable();
    players.dedup();
    (everybody, players)
}

/// Somebody in a list who is named and no UUID.
pub fn stranger(list: &Data) -> Option<String> {
    let Data::List(all) = list else { return None };
    let mut names = all.iter().map(text).filter(|one| *one != EVERYBODY);
    let name = names.find_map(|one| one.strip_prefix("n:"))?;
    Some(name.trim().to_owned())
}

fn list(everybody: bool, players: impl IntoIterator<Item = u128>) -> Data {
    let everybody = everybody.then(|| EVERYBODY.into());
    let players = players.into_iter().map(|player| uuid(player).into());
    Data::List(everybody.into_iter().chain(players).collect())
}

/// The value of a flag as somebody would type it.
pub fn typed(data: &Data) -> String {
    match data {
        Data::Text(text) => text.clone(),
        Data::Bool(on) => on.to_string(),
        Data::Int(number) => number.to_string(),
        Data::Float(number) => number.to_string(),
        Data::List(all) => all.iter().map(text).collect::<Vec<_>>().join(","),
        _ => String::new(),
    }
}

/// A value in the form `SoulPlots` gives it, if it can be read.
fn tidy(kind: Kind, data: &Data) -> Option<Data> {
    if let (Kind::Blocks, Data::List(all)) = (kind, data) {
        // Whether there are such blocks is asked later: that takes those of the server.
        let mut blocks = Vec::new();
        for one in all {
            let one = text(one).trim().to_lowercase();
            let (tag, name) = one
                .strip_prefix('#')
                .map_or(("", &*one), |name| ("#", name));
            let name = name.strip_prefix("minecraft:").unwrap_or(name);
            let block = Data::from(format!("{tag}{name}"));
            if !name.is_empty() && !blocks.contains(&block) {
                blocks.push(block);
            }
        }
        return Some(Data::List(blocks));
    }
    let reading = Reading {
        now_ms: crate::files::now_ms(),
        ..Reading::default()
    };
    let value = Value::parse(kind, typed(data).trim(), &reading).ok()?;
    Some(sent(&value))
}

/// The value of a flag for a panel.
pub fn sent(value: &Value) -> Data {
    match value {
        Value::Switch(on) => (*on).into(),
        Value::Whole(number) => (*number).into(),
        Value::Decimal(number) => number.get().into(),
        Value::Blocks(_) | Value::Words(_) => {
            Data::List(value.entries().into_iter().map(Data::from).collect())
        }
        value => value.to_string().into(),
    }
}

/// The text of a flag, as it is kept for whoever does not know the blocks of the server.
pub fn told(kind: Kind, text: &str) -> Data {
    if kind == Kind::Blocks {
        let mut depth = 0_u32;
        let entries = text.split(|letter| {
            match letter {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
            letter == ',' && depth == 0
        });
        return Data::List(entries.map(|entry| entry.trim().into()).collect());
    }
    let value = Value::parse(kind, text, &Reading::default());
    value.map_or_else(|_| text.into(), |value| sent(&value))
}

/// A plot where it is.
#[derive(Clone, Copy, Debug)]
pub struct Place<'a> {
    pub area: &'a Area,
    pub plot: &'a Plot,
    pub foreign: &'a ForeignFlags,
}

/// What a plot is called on the page.
pub fn name(area: &str, id: PlotId) -> String {
    format!("{area} {id}")
}

/// The plot with this name, by its first part.
pub fn find<'v>(view: &'v View, name: &str) -> Option<(Spot, Place<'v>)> {
    let (area, id) = name.rsplit_once(' ')?;
    let id = PlotId::parse(id)?;
    let (number, area) = view.find(area)?;
    let plot = area.plots.get(area.plots.at(id)?)?;
    let place = Place {
        area,
        plot,
        foreign: view.foreign(),
    };
    // A plot of several parts has one name only.
    (plot.id() == id && place.name() == name).then_some((Spot { area: number, id }, place))
}

impl Place<'_> {
    pub fn name(&self) -> String {
        name(&self.area.name, self.plot.id())
    }

    /// One of its values.
    pub fn value(&self, path: &str) -> Option<Data> {
        let plot = self.plot;
        if let Some((_, role)) = LISTS.iter().find(|(list, _)| *list == path) {
            let everybody = plot.members.everybody() == Some(*role);
            return Some(list(everybody, plot.members.list(*role)));
        }
        match path {
            "alias" => Some(plot.alias()?.into()),
            "area" => Some((&*self.area.name).into()),
            "plot" => Some(plot.id().to_string().into()),
            "owners" => Some(Data::List(
                plot.owners().map(|owner| uuid(owner).into()).collect(),
            )),
            "parts" => Some(Data::Int(
                i64::try_from(plot.lots().len()).unwrap_or(i64::MAX),
            )),
            "merged" => Some(plot.is_merged().into()),
            "claimed" => {
                let format = TimeFormat {
                    time_format: "yyyy-MM-dd HH:mm".to_owned(),
                    ..TimeFormat::default()
                };
                Some(format.write(plot.claimed_ms).into())
            }
            "finished" => Some(plot.flags.has(soulplots_core::flag::DONE).into()),
            "home" => {
                let [x, y, z] = plot.home()?.at;
                Some(format!("{x:.1} {y:.1} {z:.1}").into())
            }
            "busy" => {
                let mut lots = plot.lots().iter();
                Some(
                    lots.any(|lot| self.area.locks.by(lot.id()).is_some())
                        .into(),
                )
            }
            "set-flags" => Some(Data::List(
                self.flags().map(|flag| flag.name().into()).collect(),
            )),
            _ => {
                let flag = AnyFlag::find(path.strip_prefix("flags.")?, self.foreign)?;
                let text = match &flag {
                    AnyFlag::Own(flag) => return Some(sent(&plot.flags.get(*flag)?)),
                    AnyFlag::Foreign(flag) => flag
                        .shown(plot.more()?.foreign_text(&flag.name)?)?
                        .into_owned(),
                };
                Some(told(flag.kind(), &text))
            }
        }
    }

    /// The flags that are set on it, besides those only the plugins themselves see.
    fn flags(&self) -> impl Iterator<Item = AnyFlag> {
        let own = self.plot.flags.all().iter().map(AnyFlag::Own);
        let texts = self.plot.foreign().iter();
        let foreign = texts.filter_map(|one| self.foreign.find(&one.name).cloned());
        let all = own.chain(foreign.map(AnyFlag::Foreign));
        all.filter(|flag| !flag.is_internal())
    }

    /// Everything somebody can change about it.
    pub fn read(&self) -> Object {
        let lists = LISTS.iter().map(|(list, _)| (*list).to_owned());
        let flags = self.flags().map(|flag| format!("flags.{}", flag.name()));
        let paths = lists.chain(["alias".to_owned()]).chain(flags);
        let values = paths.filter_map(|path| Some((path.clone(), self.value(&path)?)));
        Object(values.collect())
    }

    /// What holds where the plot says nothing, because its area does.
    pub fn above(&self) -> BTreeMap<String, Data> {
        let area = &self.area.rules.flags;
        let own = area.flags().all().iter().map(AnyFlag::Own);
        let foreign = self.foreign.visible().cloned().map(AnyFlag::Foreign);
        let of_area = |flag: AnyFlag| {
            let (text, whose) = flag.shown(None, area)?;
            let is_above = whose == soulplots_core::plot::Whose::Area && !flag.is_internal();
            is_above.then(|| (format!("flags.{}", flag.name()), told(flag.kind(), &text)))
        };
        own.chain(foreign).filter_map(of_area).collect()
    }
}
