//! Which cluster a command is about, and who may change it.

use soulkit::command::kind::Kind;
use soulkit::command::{Caller, Fault, Offers};
use soulkit::message::Message;
use soulplots_core::view::{Area, AreaNo, Cluster, ClusterError};

use crate::access::{self, Spot};
use crate::{Asker, SoulPlots, ask, begin, look};

/// How many names are suggested.
const OFFERED: usize = 50;

/// The name of a cluster.
#[derive(Clone, Copy, Debug)]
pub struct OneCluster;

impl Kind<SoulPlots> for OneCluster {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let areas = caller.own().view.areas();
        let clusters = areas.flat_map(|(_, area)| area.clusters.iter());
        for cluster in clusters.take(OFFERED) {
            offers.add(&cluster.name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("cluster.kind.name")
    }
}

/// A cluster by its area and its exact name.
#[derive(Clone, Debug)]
pub struct Which {
    pub area: AreaNo,
    pub name: Box<str>,
}

/// The one with this name, in the area the sender is in or names before all others, or else the one
/// around the plot in front of the command, or around the sender.
pub fn find(caller: Asker<'_>, plot: Option<Spot>, name: Option<&str>) -> Result<Which, Message> {
    let view = &caller.own().view;
    let which = |area: AreaNo, cluster: &Cluster| Which {
        area,
        name: cluster.name.clone(),
    };
    if let Some(name) = name {
        let here = plot
            .map(|plot| plot.area)
            .or_else(|| access::area_here(caller));
        let others = view.areas().map(|(number, _)| number);
        let others = others.filter(|other| plot.is_none() && Some(*other) != here);
        let mut areas = here.into_iter().chain(others);
        let found = areas.find_map(|area| Some(which(area, view.area(area)?.cluster(name)?)));
        return found.ok_or_else(|| Message::new("cluster.unknown").arg(look::value(name)));
    }
    let none = || Message::new("cluster.none-here");
    if let Some(spot) = plot {
        let area = access::area(view, spot)?;
        let cluster = area.cluster_of(spot.id).ok_or_else(none)?;
        return Ok(which(spot.area, cluster));
    }
    let (Some(world), Some(at)) = (caller.world(), caller.position()) else {
        return Err(Message::new("cluster.which"));
    };
    let world = caller.own().server.world(&world);
    let here = world.and_then(|world| view.here(world, at));
    let here = here.ok_or_else(|| Message::new("access.no-area-here"))?;
    let area = view.area(here.area).ok_or_else(access::no_area)?;
    access::is_open(area)?;
    let cluster = area.cluster_at(at.x, at.z).ok_or_else(none)?;
    Ok(which(here.area, cluster))
}

impl Which {
    /// It as the command has seen it.
    pub fn show<'a>(&self, caller: Asker<'a>) -> Result<(&'a Area, &'a Cluster), Message> {
        let area = caller.own().view.area(self.area);
        self.within(area.ok_or_else(access::no_area)?)
    }

    /// The same in another state of its area.
    pub fn within<'a>(&self, area: &'a Area) -> Result<(&'a Area, &'a Cluster), Message> {
        access::is_open(area)?;
        let mut clusters = area.clusters.iter();
        let cluster = clusters.find(|cluster| cluster.name == self.name);
        Ok((area, cluster.ok_or_else(|| Message::new("access.changed"))?))
    }

    /// Its name for a message.
    pub fn shown(&self) -> Message {
        look::value(&*self.name)
    }

    /// Changes it, if the sender still has the right to that and no other plugin refuses it. They
    /// are told `what` it is with the cluster as it will be. If `edit` changes nothing, nobody is
    /// asked.
    pub fn change<R>(
        &self,
        caller: Asker<'_>,
        right: Right,
        (what, more): (&str, ask::More<'_>),
        edit: impl Fn(&Area, &mut Cluster) -> Result<R, Message>,
    ) -> Result<R, Message> {
        let edited = |area: &Area| {
            let (area, cluster) = self.within(area)?;
            right.check(cluster)?;
            let mut new = cluster.clone();
            let result = edit(area, &mut new)?;
            let is_new = new != *cluster;
            Ok::<_, Message>((result, is_new.then_some(new)))
        };
        let (area, _) = self.show(caller)?;
        let (result, new) = edited(area)?;
        let Some(new) = new else {
            return Ok(result);
        };
        ask::about_cluster(caller, what, area, &new, more)?;
        caller.own().change(|view| {
            let area = view.area_mut(self.area).ok_or_else(access::no_area)?;
            let (result, new) = edited(area)?;
            if let Some(new) = new {
                area.set_cluster(&new);
            }
            Ok(result)
        })
    }
}

/// Who may change something about a cluster by themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rank {
    /// Only its owner.
    Owner,
    /// Its helpers as well.
    Helper,
}

/// Why somebody may change a cluster.
#[derive(Clone, Copy, Debug)]
pub struct Right {
    /// Who, if they have to belong to it.
    player: Option<u128>,
    rank: Rank,
    /// The permission that would do otherwise.
    node: &'static str,
}

impl Right {
    /// The right of the sender. [`Self::check`] says whether it is enough.
    pub fn of(caller: Asker<'_>, rank: Rank, node: &'static str) -> Self {
        let player = begin::who(caller).filter(|_| !access::may(caller, node));
        Self { player, rank, node }
    }

    /// For what everybody may do.
    pub const fn of_anybody() -> Self {
        Self {
            player: None,
            rank: Rank::Helper,
            node: "",
        }
    }

    /// Whether it holds for a cluster; the error names the permission.
    pub fn check(self, cluster: &Cluster) -> Result<(), Message> {
        let is_enough = self.player.is_none_or(|player| {
            cluster.owner == player
                || (self.rank == Rank::Helper && cluster.helpers.contains(&player))
        });
        if is_enough {
            return Ok(());
        }
        let not_yours = Message::new("cluster.not-yours").arg(look::value(&*cluster.name));
        Err(Message::join([
            not_yours,
            Message::text(" "),
            access::missing(self.node),
        ]))
    }

    /// Whether it is as good as that of the owner.
    pub fn is_owners(self, cluster: &Cluster) -> bool {
        self.player.is_none_or(|player| cluster.owner == player)
    }
}

/// Why there cannot be such a cluster, for the player.
pub fn refused(why: &ClusterError) -> Message {
    use soulplots_core::plot::NameError;
    match why {
        ClusterError::Name(NameError::Length) => Message::new("cluster.name.length"),
        ClusterError::Name(NameError::Space) => Message::new("cluster.name.space"),
        ClusterError::Name(NameError::Reserved) => Message::new("cluster.name.reserved"),
        ClusterError::NameTaken => Message::new("cluster.name.taken"),
        ClusterError::Outside(id) => {
            Message::new("access.no-such-plot").arg(look::value(id.to_string()))
        }
        ClusterError::Overlaps(name) => Message::new("cluster.overlaps").arg(look::value(&**name)),
    }
}
