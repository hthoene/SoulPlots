//! Plots only invited players may claim.

use soulkit::uuid;

use super::Area;
use crate::grid::{Grid, Limits, Plan, PlotId};
use crate::plot::{Home, MAX_MEMBERS, NameError, TooManyMembers, check_name};
use crate::store::HomeRecord;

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
    /// Where one arrives, x and z from the first block of its lowest plot; `None`: at the plot in
    /// its middle.
    pub home: Option<Home>,
    /// What a later version has written about it, which stays as it is.
    pub more: serde_json::Map<String, serde_json::Value>,
}

/// Why there cannot be such a cluster.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClusterError {
    /// It cannot have this name.
    Name(NameError),
    /// Another one in the area has it.
    NameTaken,
    /// This plot does not exist.
    Outside(PlotId),
    /// It would share plots with the one of this name.
    Overlaps(Box<str>),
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    home: Option<HomeRecord>,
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
            home: None,
            more: serde_json::Map::new(),
        }
    }

    /// Whether a player may claim a plot in it.
    pub fn may_claim(&self, player: u128) -> bool {
        self.owner == player || self.helpers.contains(&player) || self.invited.contains(&player)
    }

    /// Puts a player among the invited ones; `false` if they may claim already.
    pub fn invite(&mut self, player: u128) -> Result<bool, TooManyMembers> {
        if self.may_claim(player) {
            return Ok(false);
        }
        self.has_room()?;
        self.invited.push(player);
        Ok(true)
    }

    /// Makes a player a helper; `false` if they are one already, or the owner.
    pub fn add_helper(&mut self, player: u128) -> Result<bool, TooManyMembers> {
        if self.owner == player || self.helpers.contains(&player) {
            return Ok(false);
        }
        self.has_room()?;
        self.helpers.push(player);
        Ok(true)
    }

    const fn has_room(&self) -> Result<(), TooManyMembers> {
        if self.helpers.len() + self.invited.len() < MAX_MEMBERS {
            Ok(())
        } else {
            Err(TooManyMembers)
        }
    }

    /// Its ground with the roads between its plots, as far as the area reaches.
    pub fn plan(&self, grid: &Grid) -> Plan {
        let Limits { min, max } = *grid.limits();
        let id = |id: PlotId| PlotId::new(id.x.clamp(min.x, max.x), id.z.clamp(min.z, max.z));
        Plan {
            min: grid.plot(id(self.limits.min)).min,
            max: grid.plot(id(self.limits.max)).max,
        }
    }

    /// The plot in its middle.
    pub const fn middle(&self) -> PlotId {
        let Limits { min, max } = self.limits;
        PlotId::new(min.x.midpoint(max.x), min.z.midpoint(max.z))
    }

    /// Gives it other ends. Its home stays where it is, or goes if that is outside now.
    pub fn resize(&mut self, limits: Limits, grid: &Grid) {
        let old = self.plan(grid).min;
        self.limits = limits;
        let new = self.plan(grid).min;
        let home = self.home.map(|home| home.moved(old, new));
        self.home = home.filter(|home| self.has_inside(home, grid));
    }

    /// Whether a home lies in it.
    pub fn has_inside(&self, home: &Home, grid: &Grid) -> bool {
        let Plan { min, max } = self.plan(grid);
        let is_in = |axis: usize, at: f64| {
            let end = f64::from(max[axis]) - f64::from(min[axis]) + 1.0;
            (0.0..end).contains(&at)
        };
        is_in(0, home.at[0]) && is_in(1, home.at[2])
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
            limits: Limits::between(PlotId::new(ax, az), PlotId::new(bx, bz)),
            helpers: players(&record.helpers)?,
            invited: players(&record.invited)?,
            home: record.home.map(Home::from),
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
            home: self.home.map(HomeRecord::from),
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

    /// The cluster with this name; upper and lower case count only if there are two.
    pub fn cluster(&self, name: &str) -> Option<&Cluster> {
        let clusters = || self.clusters.iter();
        let exact = clusters().find(|cluster| *cluster.name == *name);
        exact.or_else(|| {
            let name = name.to_lowercase();
            clusters().find(|cluster| cluster.name.to_lowercase() == name)
        })
    }

    /// The cluster a plot lies in.
    pub fn cluster_of(&self, id: PlotId) -> Option<&Cluster> {
        self.clusters.iter().find(|cluster| cluster.limits.has(id))
    }

    /// The cluster around a column of blocks, which can also be road between two of its plots.
    pub fn cluster_at(&self, x: i32, z: i32) -> Option<&Cluster> {
        let grid = self.plots.grid();
        self.clusters.iter().find(|cluster| {
            let Plan { min, max } = cluster.plan(grid);
            cluster.limits.meets(grid.limits())
                && min[0] <= x
                && x <= max[0]
                && min[1] <= z
                && z <= max[1]
        })
    }

    /// Puts in a new cluster.
    pub fn add_cluster(&mut self, new: Cluster) -> Result<(), ClusterError> {
        check_name(&new.name).map_err(ClusterError::Name)?;
        if self.cluster(&new.name).is_some() {
            return Err(ClusterError::NameTaken);
        }
        self.has_place(new.limits, None)?;
        self.clusters = self.clusters.iter().cloned().chain([new]).collect();
        Ok(())
    }

    /// Whether a cluster can have these ends; the one called `own` does not count.
    pub fn has_place(&self, limits: Limits, own: Option<&str>) -> Result<(), ClusterError> {
        let area = self.plots.grid().limits();
        if let Some(id) = [limits.min, limits.max]
            .into_iter()
            .find(|&id| !area.has(id))
        {
            return Err(ClusterError::Outside(id));
        }
        let mut others = self.clusters.iter();
        let other = others.find(|other| own != Some(&*other.name) && other.limits.meets(&limits));
        other.map_or(Ok(()), |other| {
            Err(ClusterError::Overlaps(other.name.clone()))
        })
    }

    /// Puts a cluster in the place of the one with exactly its name; `false` if there is none.
    pub fn set_cluster(&mut self, new: &Cluster) -> bool {
        let is_it = |old: &Cluster| old.name == new.name;
        if !self.clusters.iter().any(is_it) {
            return false;
        }
        let all = self.clusters.iter();
        let all = all.map(|old| if is_it(old) { new } else { old });
        self.clusters = all.cloned().collect();
        true
    }

    /// Takes out the cluster with exactly this name.
    pub fn remove_cluster(&mut self, name: &str) {
        let rest = self.clusters.iter().filter(|own| *own.name != *name);
        self.clusters = rest.cloned().collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::set::Plots;

    fn limits(from: [i32; 2], to: [i32; 2]) -> Limits {
        Limits::between(PlotId::new(from[0], from[1]), PlotId::new(to[0], to[1]))
    }

    /// Plots of 10 blocks and roads of 4, from -5;-5 to 9;9.
    fn area() -> Area {
        let grid = Grid::new(10, 4, Some(limits([-5, -5], [9, 9]))).unwrap();
        Area::new("w", "w", Plots::new(grid))
    }

    #[test]
    fn clusters_share_neither_names_nor_plots() {
        let mut area = area();
        let new = |name: &str, from, to| Cluster::new(name, 1, limits(from, to));
        assert_eq!(area.add_cluster(new("Market", [3, 2], [1, 4])), Ok(()));
        for (cluster, why) in [
            (new("market", [5, 5], [6, 6]), ClusterError::NameTaken),
            (
                new("a b", [5, 5], [6, 6]),
                ClusterError::Name(NameError::Space),
            ),
            (
                new("port", [3, 4], [6, 6]),
                ClusterError::Overlaps("Market".into()),
            ),
            (
                new("port", [0, 0], [9, 9]),
                ClusterError::Overlaps("Market".into()),
            ),
            (
                new("port", [5, 5], [6, 10]),
                ClusterError::Outside(PlotId::new(6, 10)),
            ),
        ] {
            assert_eq!(area.add_cluster(cluster), Err(why));
        }
        assert_eq!(area.add_cluster(new("port", [4, 2], [4, 4])), Ok(()));
        // One does not stand in its own way.
        let bigger = limits([-1, 2], [3, 4]);
        assert_eq!(area.has_place(bigger, Some("Market")), Ok(()));
        assert!(
            area.has_place(limits([1, 2], [4, 4]), Some("Market"))
                .is_err()
        );
        area.remove_cluster("Market");
        assert!(area.cluster("MARKET").is_none() && area.cluster("PORT").is_some());
    }

    #[test]
    fn the_roads_inside_belong_to_a_cluster() {
        let mut area = area();
        let cluster = Cluster::new("market", 1, limits([1, 1], [2, 2]));
        let plan = cluster.plan(area.plots.grid());
        assert_eq!([0, 1].map(|axis| plan.max[axis] - plan.min[axis]), [23; 2]);
        area.add_cluster(cluster).unwrap();
        let ([x, z], [last, _]) = (plan.min, plan.max);
        assert!(area.cluster_at(x, z).is_some() && area.cluster_at(x + 11, z).is_some());
        assert!(area.cluster_at(last, z).is_some() && area.cluster_at(last + 1, z).is_none());
        assert!(area.cluster_at(x, z - 1).is_none());
    }

    #[test]
    fn a_home_stays_in_its_place_or_goes() {
        let area = area();
        let grid = area.plots.grid();
        let mut cluster = Cluster::new("market", 1, limits([1, 1], [3, 3]));
        cluster.home = Some(Home {
            at: [16.5, 70.0, 2.0],
            yaw: 0.0,
            pitch: 0.0,
        });
        cluster.resize(limits([-1, 1], [3, 3]), grid);
        assert_eq!(cluster.home.unwrap().at, [16.5 + 28.0, 70.0, 2.0]);
        cluster.resize(limits([2, 1], [3, 3]), grid);
        assert_eq!(cluster.home.unwrap().at, [2.5, 70.0, 2.0]);
        cluster.resize(limits([3, 1], [3, 3]), grid);
        assert_eq!(cluster.home, None);
    }
}
