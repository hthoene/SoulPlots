//! Plots only invited players may claim.

use soulkit::uuid;

use super::Area;
use crate::grid::{Limits, PlotId};

/// A rectangle of plots in which only its owner and those invited may claim.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    /// What it is called.
    pub name: Box<str>,
    /// Who it belongs to.
    pub owner: u128,
    /// The ids at its ends, both in it.
    pub limits: Limits,
    /// Who manages it besides the owner.
    pub helpers: Vec<u128>,
    /// Who may claim in it besides them.
    pub invited: Vec<u128>,
    /// What a later version has written about it, which stays as it is.
    pub more: serde_json::Map<String, serde_json::Value>,
}

/// It as it stands in `plots.log`, below its name.
#[derive(serde::Serialize, serde::Deserialize)]
struct Record {
    owner: String,
    from: [i32; 2],
    to: [i32; 2],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    helpers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    invited: Vec<String>,
    #[serde(flatten)]
    more: serde_json::Map<String, serde_json::Value>,
}

impl Cluster {
    /// One in which only its owner may claim.
    pub fn new(name: &str, owner: u128, limits: Limits) -> Self {
        Self {
            name: name.into(),
            owner,
            limits,
            helpers: Vec::new(),
            invited: Vec::new(),
            more: serde_json::Map::new(),
        }
    }

    /// Whether a player may claim a plot in it.
    pub fn may_claim(&self, player: u128) -> bool {
        self.owner == player || self.helpers.contains(&player) || self.invited.contains(&player)
    }

    /// Reads the JSON of one with this name, or says what is wrong with it.
    pub(crate) fn read(name: &str, json: &str) -> Result<Self, String> {
        let record: Record = serde_json::from_str(json).map_err(|error| error.to_string())?;
        let player = |text: &String| uuid::read(text).ok_or_else(|| format!("{text} is no UUID"));
        let players = |list: &[String]| list.iter().map(player).collect::<Result<Vec<_>, _>>();
        let ([ax, az], [bx, bz]) = (record.from, record.to);
        Ok(Self {
            name: name.into(),
            owner: player(&record.owner)?,
            limits: Limits {
                min: PlotId::new(ax.min(bx), az.min(bz)),
                max: PlotId::new(ax.max(bx), az.max(bz)),
            },
            helpers: players(&record.helpers)?,
            invited: players(&record.invited)?,
            more: record.more,
        })
    }

    pub(crate) fn write(&self) -> String {
        let players = |list: &[u128]| list.iter().map(|&player| uuid::write(player)).collect();
        let Limits { min, max } = self.limits;
        let record = Record {
            owner: uuid::write(self.owner),
            from: [min.x, min.z],
            to: [max.x, max.z],
            helpers: players(&self.helpers),
            invited: players(&self.invited),
            more: self.more.clone(),
        };
        // Texts and numbers can always be written.
        serde_json::to_string(&record).unwrap_or_default()
    }
}

impl Area {
    /// The cluster a plot lies in that keeps a player from claiming it.
    pub fn closed_to(&self, id: PlotId, player: u128) -> Option<&Cluster> {
        let mut clusters = self.clusters.iter();
        clusters.find(|cluster| cluster.limits.has(id) && !cluster.may_claim(player))
    }
}
