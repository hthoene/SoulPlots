//! The record of a plot.

use std::sync::Arc;

use super::members::{halves, whole};
use super::more::check_name;
use super::shape::{self, ShapeError};
use super::{Home, Members, More, NameError, Online, Role, Standing};
use crate::flag::{self, Flags, Unread};
use crate::grid::{PlotId, Sides};

/// A plot with an owner. A merged one is a single plot with several [`Lot`]s; members, flags and
/// everything else are those of the whole.
///
/// Its ids and joins change only through [`Plots`](crate::set::Plots), which keeps its table of
/// cells in step.
#[derive(Clone, Debug, PartialEq)]
pub struct Plot {
    /// The lot with the lowest id.
    base: Lot,
    /// All lots by id, the base included; `None` if there is only that one.
    lots: Option<Arc<Vec<Lot>>>,
    /// Who is added, trusted and denied.
    pub members: Members,
    /// The flags that are set on it.
    pub flags: Flags,
    more: Option<Arc<More>>,
    /// When it was claimed, in milliseconds since 1970.
    pub claimed_ms: i64,
}

/// One id of a plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lot {
    id: PlotId,
    owner: [u64; 2],
    joins: Sides,
}

impl Lot {
    /// An id with its owner and the sides where it is joined with a neighbour.
    pub const fn new(id: PlotId, owner: u128, joins: Sides) -> Self {
        Self {
            id,
            owner: halves(owner),
            joins,
        }
    }

    /// Which id.
    #[inline]
    pub const fn id(&self) -> PlotId {
        self.id
    }

    /// Whose it is, or was before it became a [plot of the server](Plot::is_of_server), and whose
    /// it will be when it stands alone again. Whether that gives rights, [`Plot::is_owner`] says.
    #[inline]
    pub const fn owner(&self) -> u128 {
        whole(self.owner)
    }

    /// Where it is joined with a neighbour.
    #[inline]
    pub const fn joins(&self) -> Sides {
        self.joins
    }
}

impl Plot {
    /// A plot of a single id.
    pub fn new(id: PlotId, owner: u128, claimed_ms: i64) -> Self {
        Self::alone(Lot::new(id, owner, Sides::NONE), claimed_ms)
    }

    fn alone(base: Lot, claimed_ms: i64) -> Self {
        Self {
            base,
            lots: None,
            members: Members::default(),
            flags: Flags::default(),
            more: None,
            claimed_ms,
        }
    }

    /// A plot of these lots, in any order: for reading files. Each join has to be there from both
    /// sides, and together they have to make one piece.
    pub fn merged(mut lots: Vec<Lot>, claimed_ms: i64) -> Result<Self, ShapeError> {
        lots.sort_unstable_by_key(Lot::id);
        shape::check(&lots)?;
        let base = *lots.first().ok_or(ShapeError::Empty)?;
        let mut plot = Self::alone(base, claimed_ms);
        plot.set_lots(lots);
        Ok(plot)
    }

    /// Takes lots that are sorted and [make one piece](shape::check).
    pub(super) fn set_lots(&mut self, lots: Vec<Lot>) {
        if let Some(&base) = lots.first() {
            self.base = base;
        }
        self.lots = (lots.len() > 1).then(|| lots.into());
    }

    /// The base plot: the lowest id, which stands for the whole.
    #[inline]
    pub const fn id(&self) -> PlotId {
        self.base.id
    }

    /// All ids with their owners and joins, by id. One, if the plot is not merged.
    #[inline]
    pub fn lots(&self) -> &[Lot] {
        self.lots
            .as_ref()
            .map_or(std::slice::from_ref(&self.base), |lots| lots)
    }

    /// The lot with this id.
    pub fn lot(&self, id: PlotId) -> Option<&Lot> {
        shape::find(self.lots(), id)
    }

    /// Whether it has more than one id.
    pub const fn is_merged(&self) -> bool {
        self.lots.is_some()
    }

    /// Whether it belongs to the server, by the flag [`SERVER_PLOT`](flag::SERVER_PLOT). Then it
    /// has no owner, whatever its lots say.
    #[inline]
    pub fn is_of_server(&self) -> bool {
        self.flags.is_on(flag::SERVER_PLOT)
    }

    /// Everybody who owns part of it, each once; nobody for a plot of the server.
    pub fn owners(&self) -> impl Iterator<Item = u128> {
        let lots = if self.is_of_server() {
            &[]
        } else {
            self.lots()
        };
        let is_first = |at: usize| lots[..at].iter().all(|lot| lot.owner != lots[at].owner);
        (0..lots.len())
            .filter(move |&at| is_first(at))
            .map(|at| lots[at].owner())
    }

    /// Whether this player is one of the owners.
    #[inline]
    pub fn is_owner(&self, player: u128) -> bool {
        let player = halves(player);
        self.lots().iter().any(|lot| lot.owner == player) && !self.is_of_server()
    }

    /// Gives all of it to a player, who no longer stands in any list then. A plot of the server
    /// stays one until its flag is removed.
    pub fn set_owner(&mut self, owner: u128) {
        self.base.owner = halves(owner);
        if let Some(lots) = &mut self.lots {
            for lot in Arc::make_mut(lots) {
                lot.owner = halves(owner);
            }
        }
        self.members.remove(owner);
    }

    /// How a player belongs to it. Whoever is named in a list belongs there, whatever holds for
    /// `*`.
    #[inline]
    pub fn standing(&self, player: u128) -> Standing {
        if self.is_owner(player) {
            return Standing::Owner;
        }
        match self.members.role(player) {
            Some(Role::Added) => Standing::Added,
            Some(Role::Trusted) => Standing::Trusted,
            Some(Role::Denied) => Standing::Denied,
            None => Standing::Guest,
        }
    }

    /// Whether added players may build now: while an owner is online, on a plot of the server
    /// always.
    pub fn is_attended(&self, online: &(impl Online + ?Sized)) -> bool {
        self.is_of_server() || self.lots().iter().any(|lot| online.is_online(lot.owner()))
    }

    /// Whether a player has the right to build, whatever flags allow besides.
    pub fn may_build(&self, player: u128, online: &(impl Online + ?Sized)) -> bool {
        match self.standing(player) {
            Standing::Owner | Standing::Trusted => true,
            Standing::Added => self.is_attended(online),
            Standing::Guest | Standing::Denied => false,
        }
    }

    /// Its name.
    pub fn alias(&self) -> Option<&str> {
        self.more.as_ref()?.alias.as_deref()
    }

    /// Gives it a name or takes it away. That the name is free,
    /// [`Plots::change`](crate::set::Plots::change) checks.
    pub fn set_alias(&mut self, name: Option<&str>) -> Result<(), NameError> {
        name.map_or(Ok(()), check_name)?;
        self.edit_more(|more| more.alias = name.map(Into::into));
        Ok(())
    }

    /// Where visitors arrive; `None`: where the area says.
    pub fn home(&self) -> Option<Home> {
        self.more.as_ref()?.home
    }

    /// Name, home, ratings, comments and flags of other plugins; `None` if it has none of them.
    pub fn more(&self) -> Option<&More> {
        self.more.as_deref()
    }

    /// The values of flags this version does not know, most of them those of other plugins.
    pub fn foreign(&self) -> &[Unread] {
        self.more().map_or(&[], More::foreign)
    }

    /// Changes home, ratings, comments and flags of other plugins.
    pub fn edit_more<R>(&mut self, edit: impl FnOnce(&mut More) -> R) -> R {
        let more = Arc::make_mut(self.more.get_or_insert_default());
        let result = edit(more);
        self.more.take_if(|more| more.is_empty());
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag::Value;

    const ID: PlotId = PlotId::new(1, 1);

    #[test]
    fn a_plot_of_the_server_has_no_owner() {
        let mut plot = Plot::new(ID, 1, 0);
        assert_eq!(plot.members.put(2, Role::Added), Ok(true));
        assert!(plot.flags.set(flag::SERVER_PLOT, Value::Switch(true)));
        assert_eq!(plot.standing(1), Standing::Guest);
        assert_eq!(plot.owners().count(), 0);
        assert!(plot.may_build(2, &|_| false));
        plot.flags.remove(flag::SERVER_PLOT);
        assert_eq!(plot.standing(1), Standing::Owner);
        assert!(!plot.may_build(2, &|_| false));
    }

    #[test]
    fn a_new_owner_stands_in_no_list() {
        let mut plot = Plot::new(ID, 1, 0);
        assert_eq!(plot.members.put(2, Role::Denied), Ok(true));
        plot.set_owner(2);
        assert!(plot.is_owner(2) && !plot.is_owner(1) && plot.members.is_empty());
    }

    #[test]
    fn what_is_emptied_takes_no_memory() {
        let mut plot = Plot::new(ID, 1, 0);
        assert_eq!(plot.set_alias(Some("castle")), Ok(()));
        assert_eq!(plot.alias(), Some("castle"));
        assert_eq!(plot.set_alias(None), Ok(()));
        assert_eq!(plot, Plot::new(ID, 1, 0));
        assert!(size_of::<Plot>() <= 88);
    }
}
