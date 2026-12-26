//! The works that are not done yet.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::trim::unowned_near;
use super::{Component, Ended, Which};
use crate::grid::{Grid, Joins, Plan, PlotId};
use crate::view::{View, WorkNo};

/// What a work does. Roads, walls and signs around its plots follow by themselves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// Puts the untouched ground back.
    Clear,
    /// The same for plots that are free now.
    Delete,
    /// Makes the roads between joined plots part of them.
    Merge,
    /// Brings the roads back between plots that were joined.
    Unlink,
    /// The same if the plots are free now, so that their walls change as well.
    Release,
    /// Gives walls the tops that fit whether the plots have an owner.
    Frame,
    /// Only writes the signs anew.
    Signs,
    /// Gives a component other blocks.
    Set {
        /// Which one.
        component: Component,
        /// The blocks as text.
        blocks: Box<str>,
        /// Decides which of several blocks comes where.
        seed: u64,
    },
    /// Changes the biome to the one with this name.
    Biome(Box<str>),
    /// Makes the ground of the whole area, roads and unowned plots included.
    Ground,
    /// Copies the ground to the goal.
    Copy {
        /// New ids of beings are made of it, the same ones each time.
        seed: u64,
    },
    /// Brings the ground to the goal and puts the untouched one back here.
    Move {
        /// As for a copy.
        seed: u64,
    },
    /// Exchanges the ground with that of the goal.
    Swap {
        /// As for a copy.
        seed: u64,
    },
    /// Only makes a backup.
    Save,
    /// Only writes down the ground a single plot has [before it is one](crate::original::Originals).
    Note,
    /// Brings back the ground of a backup.
    Load {
        /// The name of its file.
        file: Box<str>,
        /// As for a copy.
        seed: u64,
        /// Only beings that are not there any more come back, and everything else stays. The seed
        /// is that of the work that has brought them.
        only_missing: bool,
    },
    /// Puts a schematic on the plots.
    Paste {
        /// The name of its file below the folder of schematics. It is copied before the ground
        /// changes.
        file: Box<str>,
        /// As for a copy.
        seed: u64,
    },
    /// Makes the roads and walls in a part of the world anew. It has no plots of its own.
    Roads {
        /// Which part.
        part: Plan,
        /// Layers of air above them.
        height: u32,
    },
    /// Makes the ground nobody owns in a part of the world anew, with its roads and walls. It has no
    /// plots of its own.
    Unowned {
        /// Which part.
        part: Plan,
    },
    /// Moves plots of the area to free places within a radius, with works of their own. It has no
    /// plots itself.
    Condense {
        /// How many ids from 0;0 on each axis.
        radius: u32,
        /// How many plots it has moved.
        moved: u32,
    },
}

impl Order {
    /// Its name, as files and other plugins have it.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Delete => "delete",
            Self::Merge => "merge",
            Self::Unlink => "unlink",
            Self::Release => "release",
            Self::Frame => "frame",
            Self::Signs => "signs",
            Self::Set { .. } => "set",
            Self::Biome(_) => "biome",
            Self::Copy { .. } => "copy",
            Self::Move { .. } => "move",
            Self::Swap { .. } => "swap",
            Self::Save => "save",
            Self::Note => "note",
            Self::Load { .. } => "load",
            Self::Paste { .. } => "paste",
            Self::Roads { .. } => "roads",
            Self::Unowned { .. } => "unowned",
            Self::Ground => "ground",
            Self::Condense { .. } => "condense",
        }
    }
}

/// Something to do on the ground of some plots.
///
/// It may have two parts. The first one changes no blocks: it writes down the ground that is needed
/// later, as a backup or to put it elsewhere. Only when that is complete and noted here, the ground
/// changes, and from then on the files count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    /// What to do.
    pub order: Order,
    /// Where.
    pub at: Place,
    /// Where the ground goes to, for those that have such a place.
    pub goal: Option<Place>,
    /// The player who wanted it; `None` for the console.
    pub by: Option<u128>,
    /// Whether the ground becomes a backup before it changes.
    pub has_backup: bool,
    /// Whether everything is written down that is needed from now on.
    pub is_prepared: bool,
    /// How far the ground is.
    pub stage: Stage,
    /// Which order of another plugin it is; `None` for all others.
    pub ordered: Option<Arc<Ordered>>,
}

/// How far the ground of a work is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// It is not done.
    #[default]
    Begun,
    /// It is done, but may not be on the disk, so the plots stay locked. After a crash all of it is
    /// done again. Only what the work has brought is replaced then: something may have come since that
    /// has nothing to do with it, such as an item somebody has thrown over the wall.
    Landed,
    /// It is done, and the plots are free. The work is only noted for the case that the server crashes
    /// before it has saved the chunks.
    Settled,
}

/// An order of another plugin. The same one again begins nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ordered {
    /// The number the plugin has given it.
    pub id: u128,
    /// The id of the plugin.
    pub plugin: Box<str>,
}

/// Some plots of an area on whose ground a work is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The full name of the area.
    pub area: Arc<str>,
    /// The ids it is about, with the parts of the road that belonged to them before it.
    pub lots: Vec<(PlotId, Joins)>,
    /// The ids whose signs may have to come, go or change.
    pub signs: Vec<PlotId>,
    /// What a crash would undo, once the ground is done.
    pub left: Left,
}

/// Chunks a work has changed and the server may not have saved. If it crashes, these are as before
/// and have to be done again, and only these, because players may have built in the others
/// meanwhile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Left {
    /// The server says when it has saved them. The work is over with the last one. While a work
    /// lands, these are all chunks it has changed.
    pub unsaved: BTreeSet<[i32; 2]>,
    /// It need not say it of these: only beings have changed there, or they were saved while the
    /// work ran. If it does, somebody has changed them since, and they must not be done again.
    pub quiet: BTreeSet<[i32; 2]>,
}

/// The works that are not done yet, the oldest first.
#[derive(Clone, Debug, Default)]
pub struct Works {
    all: Arc<Vec<(WorkNo, Arc<Work>)>>,
    /// Those of areas that are not there. They wait in the file.
    absent: Arc<Vec<WorkNo>>,
    /// Those that have not locked all of their plots, as an older one was not done there when the
    /// server crashed. The oldest first.
    behind: Arc<Vec<WorkNo>>,
    /// The orders of other plugins that are over, by the numbers of their works.
    pub(super) ended: Arc<Vec<(WorkNo, Arc<Ended>)>>,
    last: u32,
}

impl Order {
    /// Whether nobody may change anything on the plots until it is done. Only works that touch
    /// nothing inside of them do without.
    pub const fn locks(&self) -> bool {
        !matches!(
            self,
            Self::Frame | Self::Signs | Self::Roads { .. } | Self::Condense { .. }
        )
    }

    /// Whether it writes ground as the settings of the area have it.
    pub(super) const fn restores_ground(&self) -> bool {
        matches!(
            self,
            Self::Clear
                | Self::Delete
                | Self::Merge
                | Self::Unlink
                | Self::Release
                | Self::Move { .. }
                | Self::Roads { .. }
                | Self::Unowned { .. }
        )
    }

    /// Whether it only writes ground down and changes nothing.
    pub const fn only_saves(&self) -> bool {
        matches!(self, Self::Save | Self::Note)
    }

    /// Whether something that players have built is lost by it.
    pub const fn destroys(&self) -> bool {
        matches!(
            self,
            Self::Clear | Self::Delete | Self::Unlink | Self::Release | Self::Set { .. }
        )
    }

    /// Whether it puts a schematic on its plots, which has to lie in its folder.
    pub fn lays_schematic(&self) -> bool {
        match self {
            Self::Paste { .. } => true,
            // Those that were taken over are schematics.
            Self::Load { file, .. } => crate::backup::is_schematic(file),
            _ => false,
        }
    }

    /// Whether it has files to look after before the ground changes, with or without a backup.
    const fn has_files(&self) -> bool {
        matches!(
            self,
            Self::Delete
                | Self::Release
                | Self::Copy { .. }
                | Self::Move { .. }
                | Self::Swap { .. }
                | Self::Save
                | Self::Note
                | Self::Load { .. }
                | Self::Paste { .. }
        )
    }

    /// Which places get their ground from files, each with the one whose file it is. Whether beings are
    /// lost there can be found out later.
    pub fn arrivals(&self) -> &'static [(Which, Which)] {
        match self {
            Self::Copy { .. } | Self::Move { .. } => &[(Which::Goal, Which::Here)],
            Self::Swap { .. } => &[(Which::Goal, Which::Here), (Which::Here, Which::Goal)],
            Self::Load { .. } if !self.lays_schematic() => &[(Which::Here, Which::Here)],
            _ => &[],
        }
    }

    /// Whether it brings plots elsewhere. Then its files can be all that is left of some ground, until
    /// the server has it on the disk in its new place.
    pub const fn goes_elsewhere(&self) -> bool {
        matches!(
            self,
            Self::Copy { .. } | Self::Move { .. } | Self::Swap { .. }
        )
    }

    /// Whether it makes roads part of plots, or roads of them again. Nothing else would ever do that
    /// again, so it stays noted until the server has them on the disk.
    pub const fn changes_joins(&self) -> bool {
        matches!(self, Self::Merge | Self::Unlink)
    }

    /// What the ids of beings that come with it are made of; `None` if none come.
    pub const fn seed(&self) -> Option<u64> {
        match self {
            Self::Copy { seed }
            | Self::Move { seed }
            | Self::Swap { seed }
            | Self::Load { seed, .. }
            | Self::Paste { seed, .. } => Some(*seed),
            _ => None,
        }
    }

    /// Whether nothing stays of what was on the plots.
    pub const fn replaces_ground(&self) -> bool {
        matches!(
            self,
            Self::Clear
                | Self::Delete
                | Self::Release
                | Self::Copy { .. }
                | Self::Move { .. }
                | Self::Swap { .. }
                | Self::Load { .. }
        )
    }

    /// Whether the plots are the same as before if it is given up before the ground changes.
    pub const fn can_be_dropped(&self) -> bool {
        matches!(
            self,
            Self::Clear | Self::Set { .. } | Self::Save | Self::Load { .. } | Self::Paste { .. }
        )
    }
}

impl Work {
    /// A work that begins now.
    pub(super) const fn new(
        order: Order,
        at: Place,
        goal: Option<Place>,
        by: Option<u128>,
    ) -> Self {
        let is_prepared = !order.has_files();
        Self {
            order,
            at,
            goal,
            by,
            has_backup: false,
            is_prepared,
            stage: Stage::Begun,
            ordered: None,
        }
    }

    /// The same after a start of the server.
    pub(super) const fn is_prepared_by_itself(&self) -> bool {
        !self.has_backup && !self.order.has_files()
    }

    /// Whether the ground is done and the plots are free.
    pub const fn is_settled(&self) -> bool {
        matches!(self.stage, Stage::Settled)
    }

    /// Where it is: one place, or two.
    pub fn places(&self) -> impl Iterator<Item = &Place> {
        [&self.at].into_iter().chain(&self.goal)
    }

    /// The parts of the world it changes at one of its places, in the grid of the area there.
    pub fn plans(&self, place: &Place, grid: &Grid) -> Vec<Plan> {
        match self.order {
            Order::Ground => grid.extent().into_iter().collect(),
            Order::Roads { part, .. } | Order::Unowned { part } => vec![part],
            _ => {
                let ids = place.lots.iter().map(|lot| lot.0);
                ids.map(|id| grid.whole_cell(id)).collect()
            }
        }
    }

    /// Its area has another name now. Answers whether it was this one.
    pub fn rename_area(&mut self, from: &str, to: &str) -> bool {
        let mut is_here = false;
        for place in self.places_mut().filter(|place| *place.area == *from) {
            place.area = to.into();
            is_here = true;
        }
        is_here
    }

    fn places_mut(&mut self) -> impl Iterator<Item = &mut Place> {
        [&mut self.at].into_iter().chain(&mut self.goal)
    }
}

impl Place {
    /// The id of the plot it is about: the lowest one.
    pub fn id(&self) -> PlotId {
        let lowest = self.lots.iter().map(|lot| lot.0).min();
        lowest.unwrap_or(PlotId::new(0, 0))
    }

    /// The lowest x and the lowest z of its ids. It lies the same in every plot of this shape.
    fn corner(&self) -> PlotId {
        let ids = self.lots.iter().map(|lot| lot.0);
        let lowest = |one: PlotId, two: PlotId| PlotId::new(one.x.min(two.x), one.z.min(two.z));
        ids.reduce(lowest).unwrap_or(PlotId::new(0, 0))
    }

    /// The same number for places of the same shape, now and in all versions.
    pub fn shape(&self) -> u64 {
        let corner = self.corner();
        let mut lots: Vec<_> = self.lots.iter().collect();
        lots.sort_unstable_by_key(|lot| lot.0);
        let bytes = lots.into_iter().flat_map(|(id, joins)| {
            let [x, z] = [id.x - corner.x, id.z - corner.z].map(i32::to_le_bytes);
            x.into_iter().chain(z).chain([joins.0])
        });
        // FNV-1a.
        bytes.fold(0xcbf2_9ce4_8422_2325, |all, byte| {
            (all ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }
}

impl Left {
    /// All of them.
    pub fn all(&self) -> BTreeSet<[i32; 2]> {
        &self.unsaved | &self.quiet
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.unsaved.is_empty() && self.quiet.is_empty()
    }

    /// Whether one of these is among them.
    pub fn has_any(&self, chunks: &BTreeSet<[i32; 2]>) -> bool {
        !self.unsaved.is_disjoint(chunks) || !self.quiet.is_disjoint(chunks)
    }

    fn saved(&mut self, chunks: &BTreeSet<[i32; 2]>) {
        for left in [&mut self.unsaved, &mut self.quiet] {
            left.retain(|chunk| !chunks.contains(chunk));
        }
    }
}

impl Works {
    /// All of them, the oldest first.
    pub fn iter(&self) -> impl Iterator<Item = (WorkNo, &Arc<Work>)> {
        self.all.iter().map(|(number, work)| (*number, work))
    }

    /// The one with this number.
    pub fn get(&self, number: WorkNo) -> Option<&Arc<Work>> {
        let at = self.all.binary_search_by_key(&number, |entry| entry.0);
        Some(&self.all[at.ok()?].1)
    }

    /// The work that carries out an order, as long as it is noted.
    pub fn ordered(&self, order: &Ordered) -> Option<(WorkNo, &Arc<Work>)> {
        self.iter()
            .find(|(_, work)| work.ordered.as_deref() == Some(order))
    }

    /// Whether a work has this number, also one whose area is not there.
    pub fn has(&self, number: WorkNo) -> bool {
        self.get(number).is_some() || self.absent.contains(&number)
    }

    /// Whether both are the same list, not only equal.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.all, &other.all)
    }

    /// Never gives this number or a lower one to a new work.
    pub fn skip(&mut self, number: WorkNo) {
        self.last = self.last.max(number.0);
    }

    fn put(&mut self, number: WorkNo, work: Work) {
        self.skip(number);
        let all = Arc::make_mut(&mut self.all);
        let at = all.partition_point(|entry| entry.0 < number);
        all.insert(at, (number, Arc::new(work)));
    }
}

impl View {
    /// The number of the next work.
    pub(super) const fn next_work(&self) -> WorkNo {
        WorkNo(self.works.last.saturating_add(1))
    }

    /// Puts in a work and locks its plots. The caller has looked whether they are free.
    pub(super) fn add_work(&mut self, work: Work) -> WorkNo {
        let number = self.next_work();
        self.put_work(number, work);
        number
    }

    /// Puts back a work from a file. An error if one of its areas is not there now.
    pub fn restore_work(&mut self, number: WorkNo, work: Work) -> Result<(), Box<Work>> {
        self.works.skip(number);
        if work.places().any(|place| self.find(&place.area).is_none()) {
            Arc::make_mut(&mut self.works.absent).push(number);
            return Err(Box::new(work));
        }
        self.put_work(number, work);
        Ok(())
    }

    fn put_work(&mut self, number: WorkNo, work: Work) {
        if !self.lock(&work, number) {
            Arc::make_mut(&mut self.works.behind).push(number);
        }
        self.works.put(number, work);
    }

    /// Locks the plots of a work. Answers whether it has all of them; others keep what they have.
    fn lock(&mut self, work: &Work, number: WorkNo) -> bool {
        let mut has_all = true;
        for place in work.places().filter(|_| work.order.locks()) {
            let area = self.find(&place.area).map(|(area, _)| area);
            if let Some(area) = area.and_then(|area| self.area_mut(area)) {
                if work.order == Order::Ground {
                    has_all &= area.locks.lock_all(number).is_ok();
                }
                let ids: Vec<_> = match &work.order {
                    Order::Unowned { part } => unowned_near(&area.plots, part),
                    _ => place.lots.iter().map(|lot| lot.0).collect(),
                };
                for id in ids {
                    has_all &= area.locks.lock([id], number).is_ok();
                }
            }
        }
        has_all
    }

    fn edit_work(&mut self, number: WorkNo, edit: impl FnOnce(&mut Work)) -> Option<Arc<Work>> {
        let all = Arc::make_mut(&mut self.works.all);
        let at = all.binary_search_by_key(&number, |entry| entry.0).ok()?;
        let work = &mut all[at].1;
        edit(Arc::make_mut(work));
        Some(Arc::clone(work))
    }

    /// So many more plots have moved for a work that condenses an area.
    pub(super) fn count_moved(&mut self, number: WorkNo, more: u32) {
        self.edit_work(number, |work| {
            if let Order::Condense { moved, .. } = &mut work.order {
                *moved = moved.saturating_add(more);
            }
        });
    }

    /// This work carries out an order of another plugin.
    pub fn order_work(&mut self, number: WorkNo, order: &Arc<Ordered>) {
        self.edit_work(number, |work| work.ordered = Some(Arc::clone(order)));
    }

    /// The ground becomes a backup before this work changes it, if something could be lost.
    pub fn keep_backup(&mut self, number: WorkNo) {
        let area = self.works.get(number).map(|work| &work.at.area);
        let area = area.and_then(|area| self.find(area));
        let keeps = area.is_some_and(|(_, area)| area.keeps_ground());
        self.edit_work(number, |work| {
            let destroys = match work.order {
                Order::Set { .. } => true,
                // On the world's own ground these change nothing.
                _ => work.order.destroys() && !keeps,
            };
            if destroys || work.order == Order::Save {
                (work.has_backup, work.is_prepared) = (true, false);
            }
        });
    }

    /// Everything is written down that a work needs: from now on its ground changes.
    pub fn prepared_work(&mut self, number: WorkNo) {
        self.edit_work(number, |work| work.is_prepared = true);
    }

    /// The ground of a work is done, but its plots stay locked until the server has these chunks at
    /// its places on the disk. [`Self::end_work`] follows then.
    pub fn land_work(&mut self, number: WorkNo, changed: [BTreeSet<[i32; 2]>; 2]) {
        self.edit_work(number, |work| {
            // One an earlier version has settled: only what it names may be done again.
            if !work.is_settled() {
                work.stage = Stage::Landed;
                for (place, changed) in work.places_mut().zip(changed) {
                    place.left.unsaved = changed;
                }
            }
        });
        let work = self.works.get(number).cloned();
        for place in work.iter().flat_map(|work| work.places()) {
            let area = self.find(&place.area).map(|(area, _)| area);
            if let Some(area) = area.and_then(|area| self.area_mut(area)) {
                area.locks.land(number);
            }
        }
    }

    /// The ground of a work is done: its plots are free for the next one. It is noted until the
    /// server has saved the chunks it has changed at its places.
    pub fn settle_work(&mut self, number: WorkNo, changed: [Left; 2]) {
        if changed.iter().all(|left| left.unsaved.is_empty()) {
            self.end_work(number);
            return;
        }
        let work = self.edit_work(number, |work| {
            work.stage = Stage::Settled;
            for (place, changed) in work.places_mut().zip(changed) {
                place.left = changed;
            }
        });
        if let Some(work) = work {
            self.unlock(&work, number);
        }
    }

    /// The server has saved chunks of a world. `is_settled` says which works were done before.
    pub fn chunks_saved(
        &mut self,
        world: &str,
        chunks: &BTreeSet<[i32; 2]>,
        is_settled: impl Fn(WorkNo) -> bool,
    ) {
        let is_here = |view: &Self, place: &Place| {
            let area = view.find(&place.area);
            area.is_some_and(|(_, area)| area.world.eq_ignore_ascii_case(world))
        };
        let works = self.works.iter().filter(|(number, work)| {
            let mut places = work.places();
            is_settled(*number)
                && places.any(|place| place.left.has_any(chunks) && is_here(self, place))
        });
        let works: Vec<_> = works.map(|(number, _)| number).collect();
        for number in works {
            let Some(work) = self.works.get(number) else {
                continue;
            };
            let mut left = [Left::default(), Left::default()];
            for (left, place) in left.iter_mut().zip(work.places()) {
                left.clone_from(&place.left);
                if is_here(self, place) {
                    left.saved(chunks);
                }
            }
            self.settle_work(number, left);
        }
    }

    fn unlock(&mut self, work: &Work, number: WorkNo) {
        for place in work.places() {
            let area = self.find(&place.area).map(|(area, _)| area);
            if let Some(area) = area.and_then(|area| self.area_mut(area)) {
                area.locks.unlock(number);
            }
        }
        if self.works.behind.is_empty() {
            return;
        }
        let mut behind = std::mem::take(&mut self.works.behind);
        Arc::make_mut(&mut behind).retain(|&other| {
            let next = self.works.get(other).filter(|_| other != number).cloned();
            next.is_some_and(|next| !self.lock(&next, other))
        });
        self.works.behind = behind;
    }

    /// Takes out a work whose area has no plots any more. It waits in the file, and so do its own
    /// files.
    pub fn leave_work(&mut self, number: WorkNo) -> Option<Arc<Work>> {
        let work = self.end_work(number)?;
        Arc::make_mut(&mut self.works.absent).push(number);
        Some(work)
    }

    /// Puts back a work that has waited in the file if its areas are there now. Answers whether
    /// they are.
    pub fn return_work(&mut self, number: WorkNo, work: Work) -> bool {
        if work.places().any(|place| self.find(&place.area).is_none()) {
            return false;
        }
        Arc::make_mut(&mut self.works.absent).retain(|other| *other != number);
        self.put_work(number, work);
        true
    }

    /// A work is over and forgotten: its plots are free for the next one.
    pub fn end_work(&mut self, number: WorkNo) -> Option<Arc<Work>> {
        let work = Arc::clone(self.works.get(number)?);
        Arc::make_mut(&mut self.works.all).retain(|entry| entry.0 != number);
        self.unlock(&work, number);
        Some(work)
    }
}
