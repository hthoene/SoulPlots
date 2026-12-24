//! A work as JSON, such as
//! `{"area":"plotworld","order":"set","component":"floor","blocks":"stone","seed":7,"lots":{"1;1":0}}`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{Component, Order, Work};
use crate::grid::{Joins, PlotId};

#[derive(Serialize, Deserialize)]
struct Record {
    area: String,
    order: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    component: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    blocks: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    biome: Option<String>,
    /// The player's UUID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    /// With the parts of the road that belonged to them, as the bits of [`Joins`].
    lots: BTreeMap<String, u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    signs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unsaved: Option<BTreeSet<[i32; 2]>>,
}

/// A text that is no work this version knows.
#[derive(Debug)]
pub enum BadRecord {
    /// It is no JSON, or lacks something.
    Json(serde_json::Error),
    /// This value means nothing.
    Value(String),
}

impl fmt::Display for BadRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => error.fmt(f),
            Self::Value(value) => write!(f, "unknown value \"{value}\""),
        }
    }
}

impl std::error::Error for BadRecord {}

impl Work {
    /// Writes it down for [`Self::read`].
    pub fn write(&self) -> Result<String, BadRecord> {
        let (mut component, mut blocks, mut seed, mut biome) = (None, None, None, None);
        let order = match &self.order {
            Order::Clear => "clear",
            Order::Delete => "delete",
            Order::Merge => "merge",
            Order::Unlink => "unlink",
            Order::Release => "release",
            Order::Frame => "frame",
            Order::Signs => "signs",
            Order::Ground => "ground",
            Order::Set {
                component: one,
                blocks: text,
                seed: number,
            } => {
                component = Some(one.name().to_owned());
                blocks = Some(text.to_string());
                seed = Some(*number);
                "set"
            }
            Order::Biome(name) => {
                biome = Some(name.to_string());
                "biome"
            }
        };
        let lots = self
            .lots
            .iter()
            .map(|(id, joins)| (id.to_string(), joins.0));
        let record = Record {
            area: self.area.to_string(),
            order: order.to_owned(),
            component,
            blocks,
            seed,
            biome,
            by: self.by.map(|by| format!("{by:032x}")),
            lots: lots.collect(),
            signs: self.signs.iter().map(PlotId::to_string).collect(),
            unsaved: self.unsaved.clone(),
        };
        serde_json::to_string(&record).map_err(BadRecord::Json)
    }

    /// Reads what [`Self::write`] has written.
    pub fn read(json: &str) -> Result<Self, BadRecord> {
        let record: Record = serde_json::from_str(json).map_err(BadRecord::Json)?;
        let wrong = |value: &str| BadRecord::Value(value.to_owned());
        let order = match (
            &*record.order,
            record.component,
            record.blocks,
            record.biome,
        ) {
            ("clear", ..) => Order::Clear,
            ("delete", ..) => Order::Delete,
            ("merge", ..) => Order::Merge,
            ("unlink", ..) => Order::Unlink,
            ("release", ..) => Order::Release,
            ("frame", ..) => Order::Frame,
            ("signs", ..) => Order::Signs,
            ("ground", ..) => Order::Ground,
            ("set", Some(component), Some(blocks), _) => Order::Set {
                component: Component::named(&component).ok_or_else(|| wrong(&component))?,
                blocks: blocks.into(),
                seed: record.seed.unwrap_or_default(),
            },
            ("biome", _, _, Some(name)) => Order::Biome(name.into()),
            (order, ..) => return Err(wrong(order)),
        };
        let id = |text: &str| PlotId::parse(text).ok_or_else(|| wrong(text));
        let lots = record.lots.iter();
        let mut lots = lots
            .map(|(text, &joins)| Ok((id(text)?, Joins(joins))))
            .collect::<Result<Vec<_>, _>>()?;
        lots.sort_unstable_by_key(|lot| lot.0);
        let by = |text: String| u128::from_str_radix(&text, 16).map_err(|_| wrong(&text));
        Ok(Self {
            area: record.area.into(),
            order,
            lots,
            signs: record
                .signs
                .iter()
                .map(|text| id(text))
                .collect::<Result<_, _>>()?,
            by: record.by.map(by).transpose()?,
            unsaved: record.unsaved,
        })
    }
}
