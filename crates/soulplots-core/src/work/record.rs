//! A work as JSON, such as
//! `{"area":"plotworld","order":"set","component":"floor","blocks":"stone","seed":7,"lots":{"1;1":0}}`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{Component, Left, Order, Place, Work};
use crate::grid::{Joins, Plan, PlotId};

/// A set of chunks.
type Chunks = BTreeSet<[i32; 2]>;

#[derive(Serialize, Deserialize)]
struct Record {
    #[serde(flatten)]
    at: Spot,
    order: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    component: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    blocks: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    biome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    /// The lowest x and z, then the highest ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    part: Option<[i32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    goal: Option<Spot>,
    /// The player's UUID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    /// The ground becomes a backup first.
    #[serde(default, skip_serializing_if = "is_false")]
    backup: bool,
    /// The files it needs are complete.
    #[serde(default, skip_serializing_if = "is_false")]
    prepared: bool,
}

/// A place of a work.
#[derive(Serialize, Deserialize)]
struct Spot {
    area: String,
    /// With the parts of the road that belonged to them, as the bits of [`Joins`].
    lots: BTreeMap<String, u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    signs: Vec<String>,
    /// Only there when the work is done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unsaved: Option<Chunks>,
    #[serde(default, skip_serializing_if = "Chunks::is_empty")]
    quiet: Chunks,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde asks for it like this"
)]
const fn is_false(is_so: &bool) -> bool {
    !*is_so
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

impl Spot {
    fn write(place: &Place, is_settled: bool) -> Self {
        let lots = place.lots.iter();
        Self {
            area: place.area.to_string(),
            lots: lots.map(|(id, joins)| (id.to_string(), joins.0)).collect(),
            signs: place.signs.iter().map(PlotId::to_string).collect(),
            unsaved: is_settled.then(|| place.left.unsaved.clone()),
            quiet: place.left.quiet.clone(),
        }
    }

    fn read(self) -> Result<Place, BadRecord> {
        let id = |text: &str| PlotId::parse(text).ok_or_else(|| wrong(text));
        let lots = self.lots.iter();
        let mut lots = lots
            .map(|(text, &joins)| Ok((id(text)?, Joins(joins))))
            .collect::<Result<Vec<_>, _>>()?;
        lots.sort_unstable_by_key(|lot| lot.0);
        let signs = self.signs.iter().map(|text| id(text));
        Ok(Place {
            area: self.area.into(),
            lots,
            signs: signs.collect::<Result<_, _>>()?,
            left: Left {
                unsaved: self.unsaved.unwrap_or_default(),
                quiet: self.quiet,
            },
        })
    }
}

fn wrong(value: &str) -> BadRecord {
    BadRecord::Value(value.to_owned())
}

impl Work {
    /// Writes it down for [`Self::read`].
    pub fn write(&self) -> Result<String, BadRecord> {
        let mut record = Record {
            at: Spot::write(&self.at, self.is_settled),
            order: String::new(),
            component: None,
            blocks: None,
            seed: None,
            biome: None,
            file: None,
            part: None,
            height: None,
            goal: self
                .goal
                .as_ref()
                .map(|goal| Spot::write(goal, self.is_settled)),
            by: self.by.map(|by| format!("{by:032x}")),
            backup: self.has_backup,
            prepared: self.is_prepared && !self.is_prepared_by_itself(),
        };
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
                component,
                blocks,
                seed,
            } => {
                record.component = Some(component.name().to_owned());
                record.blocks = Some(blocks.to_string());
                record.seed = Some(*seed);
                "set"
            }
            Order::Biome(name) => {
                record.biome = Some(name.to_string());
                "biome"
            }
            Order::Copy { seed } => {
                record.seed = Some(*seed);
                "copy"
            }
            Order::Move { seed } => {
                record.seed = Some(*seed);
                "move"
            }
            Order::Swap { seed } => {
                record.seed = Some(*seed);
                "swap"
            }
            Order::Save => "save",
            Order::Load { file, seed } => {
                record.file = Some(file.to_string());
                record.seed = Some(*seed);
                "load"
            }
            Order::Paste { file, seed } => {
                record.file = Some(file.to_string());
                record.seed = Some(*seed);
                "paste"
            }
            Order::Roads { part, height } => {
                record.part = Some([part.min[0], part.min[1], part.max[0], part.max[1]]);
                record.height = Some(*height);
                "roads"
            }
        };
        order.clone_into(&mut record.order);
        serde_json::to_string(&record).map_err(BadRecord::Json)
    }

    /// Reads what [`Self::write`] has written.
    pub fn read(json: &str) -> Result<Self, BadRecord> {
        let record: Record = serde_json::from_str(json).map_err(BadRecord::Json)?;
        let seed = record.seed.unwrap_or_default();
        let has_goal = record.goal.is_some();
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
                seed,
            },
            ("biome", _, _, Some(name)) => Order::Biome(name.into()),
            ("copy", ..) if has_goal => Order::Copy { seed },
            ("move", ..) if has_goal => Order::Move { seed },
            ("swap", ..) if has_goal => Order::Swap { seed },
            ("save", ..) => Order::Save,
            ("load", ..) => Order::Load {
                file: record.file.unwrap_or_default().into(),
                seed,
            },
            ("paste", ..) => Order::Paste {
                file: record.file.unwrap_or_default().into(),
                seed,
            },
            ("roads", ..) => {
                let [x, z, to_x, to_z] = record.part.ok_or_else(|| wrong("roads"))?;
                Order::Roads {
                    part: Plan {
                        min: [x.min(to_x), z.min(to_z)],
                        max: [x.max(to_x), z.max(to_z)],
                    },
                    height: record.height.unwrap_or_default(),
                }
            }
            (order, ..) => return Err(wrong(order)),
        };
        let by = |text: String| u128::from_str_radix(&text, 16).map_err(|_| wrong(&text));
        let is_settled = record.at.unsaved.is_some();
        let mut work = Self::new(
            order,
            record.at.read()?,
            record.goal.map(Spot::read).transpose()?,
            record.by.map(by).transpose()?,
        );
        work.has_backup = record.backup;
        work.is_prepared = record.prepared || is_settled || work.is_prepared_by_itself();
        work.is_settled = is_settled;
        Ok(work)
    }
}
