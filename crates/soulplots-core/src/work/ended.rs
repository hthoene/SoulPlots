//! Orders of other plugins that are over. They are remembered in the line that ends their work, so
//! the same order again begins nothing, whenever the server has crashed.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Ordered, Works};
use crate::grid::PlotId;
use crate::view::{View, WorkNo};

/// How many are remembered of each plugin.
pub(super) const MOST: usize = 1024;

/// An order that is over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// Which one.
    pub order: Arc<Ordered>,
    /// What it was about, as [`Order::name`](super::Order::name) says it.
    pub work: Box<str>,
    /// The full name of the area.
    pub area: Arc<str>,
    /// The lowest id of the plot.
    pub plot: PlotId,
    /// Why it has come to nothing; `None` if it is done.
    pub problem: Option<Box<str>>,
}

#[derive(Serialize, Deserialize)]
struct Record {
    id: String,
    plugin: Box<str>,
    work: Box<str>,
    area: String,
    plot: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    problem: Option<Box<str>>,
}

impl Ended {
    /// Writes it down for [`Self::read`].
    pub fn write(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&Record {
            id: format!("{:032x}", self.order.id),
            plugin: self.order.plugin.clone(),
            work: self.work.clone(),
            area: self.area.to_string(),
            plot: self.plot.to_string(),
            problem: self.problem.clone(),
        })
    }

    /// Reads what [`Self::write`] has written; `None` if it is something else.
    pub fn read(json: &str) -> Option<Self> {
        let record: Record = serde_json::from_str(json).ok()?;
        Some(Self {
            order: Arc::new(Ordered {
                id: u128::from_str_radix(&record.id, 16).ok()?,
                plugin: record.plugin,
            }),
            work: record.work,
            area: record.area.into(),
            plot: PlotId::parse(&record.plot)?,
            problem: record.problem,
        })
    }
}

impl Works {
    /// How an order has ended, with the number of its work.
    pub fn ended(&self, order: &Ordered) -> Option<(WorkNo, &Arc<Ended>)> {
        self.all_ended().find(|(_, ended)| *ended.order == *order)
    }

    /// The orders that are over, the oldest first.
    pub fn all_ended(&self) -> impl Iterator<Item = (WorkNo, &Arc<Ended>)> {
        self.ended.iter().map(|(number, ended)| (*number, ended))
    }

    /// Whether both know the same orders that are over, not only equal ones.
    pub fn has_same_ended(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.ended, &other.ended)
    }

    /// How many orders of a plugin are not over.
    pub fn open_orders(&self, plugin: &str) -> usize {
        let orders = self.iter().filter(|(_, work)| !work.is_settled());
        let orders = orders.filter_map(|(_, work)| work.ordered.as_ref());
        orders.filter(|order| *order.plugin == *plugin).count()
    }

    fn put_ended(&mut self, number: WorkNo, ended: Arc<Ended>) {
        self.skip(number);
        let all = Arc::make_mut(&mut self.ended);
        let at = all.partition_point(|entry| entry.0 < number);
        let is_its = |other: &(WorkNo, Arc<Ended>)| {
            let plugin = &ended.order.plugin;
            other.1.order.plugin == *plugin
        };
        if all.iter().filter(|other| is_its(other)).count() >= MOST
            && let Some(oldest) = all.iter().position(is_its)
        {
            all.remove(oldest);
            all.insert(at.saturating_sub(1), (number, ended));
            return;
        }
        all.insert(at, (number, ended));
    }
}

impl View {
    /// The order a work carries out is over: done, or a `problem` has ended it. Belongs into the step
    /// that settles or ends the work. `None` if it carries none out, or that was over already, as
    /// after a crash that has only undone some chunks.
    pub fn end_order(&mut self, number: WorkNo, problem: Option<&str>) -> Option<Arc<Ended>> {
        let work = self.works.get(number)?;
        let order = work.ordered.as_ref()?;
        if self.works.ended(order).is_some() {
            return None;
        }
        let ended = Arc::new(Ended {
            order: Arc::clone(order),
            work: work.order.name().into(),
            area: Arc::clone(&work.at.area),
            plot: work.at.id(),
            problem: problem.map(Into::into),
        });
        self.works.put_ended(number, Arc::clone(&ended));
        Some(ended)
    }

    /// The same for an order whose work could not begin.
    pub fn refuse_order(&mut self, ended: Ended) -> Option<Arc<Ended>> {
        let works = &self.works;
        if works.ended(&ended.order).is_some() || works.ordered(&ended.order).is_some() {
            return None;
        }
        let ended = Arc::new(ended);
        self.works.put_ended(self.next_work(), Arc::clone(&ended));
        Some(ended)
    }

    /// Puts back one from a file.
    pub fn restore_ended(&mut self, number: WorkNo, ended: Ended) {
        self.works.put_ended(number, Arc::new(ended));
    }
}
