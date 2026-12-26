//! After a crash: whether something is missing of the ground plots have got shortly before.
//!
//! The server can call chunks saved whose beings, or even blocks, a crash still takes, and nobody can
//! ask whether they are on the disk. So the ground stays as a backup for a while after the work is
//! over, and after a crash it is compared with the plot. What is missing is only told: somebody may
//! have taken it away since, and then it would be there twice.

use std::fmt;
use std::sync::Arc;

use souledit_core::engine::{End, Progress, SessionId, Summary, Urgency};
use souledit_core::op::Operation;
use souledit_world::{Listener, Order, Start, Work};
use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::{Error, Result, error, scheduler};
use soulplots_core::backup::Backup;
use soulplots_core::grid::PlotId;
use soulplots_core::view::View;
use soulplots_core::work::{Comparison, Kept, Missing, shape_at};

use super::Works;
use super::runner::world_of;

/// Far from the numbers of works.
const SESSION: u128 = 1 << 42;

/// The ground that came before the crash and is still to be looked at.
#[derive(Debug, Default)]
pub struct Arrivals {
    /// Those nobody has looked at, the newest first.
    left: Vec<Arrival>,
    /// One at a time.
    is_looking: bool,
    /// Whether everything is known that came before.
    is_known: bool,
}

#[derive(Clone, Debug)]
struct Arrival {
    area: Arc<str>,
    plot: PlotId,
    backup: Backup,
}

/// Goes on when one has been compared.
struct Over {
    works: Works,
    arrival: Arrival,
    comparison: Comparison,
}

impl fmt::Debug for Over {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Over")
            .field("arrival", &self.arrival)
            .finish_non_exhaustive()
    }
}

impl Listener for Over {
    fn progress(&mut self, _: &Progress, _: usize) {}

    fn finished(&mut self, summary: &Summary) {
        let (works, arrival) = (self.works.clone(), self.arrival.clone());
        let missing = (summary.end == End::Done).then(|| self.comparison.missing());
        // The engine does not like to be asked meanwhile.
        let told = scheduler::run_async(move || {
            if let Some(missing) = missing {
                works.tell_missing(&arrival, missing);
            }
            works.arrivals().is_looking = false;
            works.next_arrival();
        });
        if let Err(error) = told {
            error!("plots that came before the crash are not looked at to the end: {error}");
        }
    }
}

impl Works {
    /// Finds out what came before the server crashed, if it has. Belongs before the first work of this
    /// start, as that may bring ground again. Reads one small file, and more only after a crash.
    pub fn arrivals_from_before(&self) {
        let mut arrivals = self.arrivals();
        match self.shelf().arrivals().read() {
            Ok(None) => {}
            Ok(Some(since)) => {
                let view = self.areas().get();
                for (_, area) in view.areas() {
                    match self.backups().arrived(&area.name) {
                        Ok(all) => {
                            let all = all.into_iter().filter(|(_, it)| it.made_ms >= since);
                            arrivals.left.extend(all.map(|(plot, backup)| Arrival {
                                area: Arc::clone(&area.name),
                                plot,
                                backup,
                            }));
                        }
                        Err(error) => error!("backups of {} cannot be read: {error}", area.name),
                    }
                }
                arrivals
                    .left
                    .sort_by_key(|one| std::cmp::Reverse(one.backup.made_ms));
            }
            Err(error) => error!("nobody knows what came before the last start: {error}"),
        }
        arrivals.is_known = true;
    }

    /// Looks at what came before a crash, as far as its worlds are loaded.
    pub fn look_at_arrivals(&self) {
        if self.arrivals().left.is_empty() {
            return;
        }
        let this = self.clone();
        if let Err(error) = scheduler::run_async(move || this.next_arrival()) {
            error!("plots that came before the crash are not looked at: {error}");
        }
    }

    fn next_arrival(&self) {
        loop {
            let view = self.areas().get();
            let arrival = {
                let mut arrivals = self.arrivals();
                let is_there = |one: &Arrival| {
                    let area = view.find(&one.area).map(|(number, _)| number);
                    area.is_some_and(|area| view.world_of(area).is_some())
                };
                let next = arrivals.left.iter().position(is_there);
                let Some(next) = next.filter(|_| !arrivals.is_looking) else {
                    return;
                };
                arrivals.is_looking = true;
                arrivals.left.remove(next)
            };
            match self.look_at(&view, &arrival) {
                Ok(true) => return,
                Ok(false) => {}
                Err(error) => {
                    let Arrival { area, plot, .. } = &arrival;
                    error!("plot {plot} in area {area} is not looked at after the crash: {error}");
                }
            }
            self.arrivals().is_looking = false;
        }
    }

    /// Begins to compare one. Answers whether there is something to compare.
    fn look_at(&self, view: &View, arrival: &Arrival) -> Result<bool> {
        let Arrival { area, plot, backup } = arrival;
        // Whatever was going on there brings its ground once more, or changes it.
        let mut works = view.works().iter().flat_map(|(_, work)| work.places());
        let is_busy =
            works.any(|place| place.area == *area && place.lots.iter().any(|(lot, _)| lot == plot));
        let found = view.find(area).filter(|(_, area)| area.is_open);
        let (Some((number, found)), Some(seed)) = (found, backup.seed) else {
            return Ok(false);
        };
        if is_busy || shape_at(found, *plot) != backup.shape {
            return Ok(false);
        }
        let Some(world) = world_of(view, number) else {
            return Ok(false);
        };
        let wrong = |error: &dyn fmt::Display| Error::msg(error.to_string());
        let path = self.backups().path(area, *plot, &backup.file);
        // It has gone somewhere else meanwhile, or something newer has come.
        if !path.try_exists().map_err(|error| wrong(&error))? {
            return Ok(false);
        }
        let kept = Kept::open(&path, &self.areas().files().tables()?);
        let kept = (Arc::new(kept.map_err(|error| wrong(&error))?), seed);
        let compared = found.compare_arrival(*plot, kept, self.blank(found)?);
        let Some((job, comparison)) = compared.map_err(|error| wrong(&error))? else {
            return Ok(false);
        };
        self.edits()?.submit(Order {
            session: SessionId(SESSION),
            work: Work::Ready(Box::new(Start {
                whose: Sender::Console,
                world,
                urgency: Urgency::Bulk,
                operation: Operation::Column(job.blocks),
                entities: job.beings,
                limit: None,
                generate: false,
                allowed: None,
                forbidden: None,
                breaker: None,
                payment: None,
                updates: None,
                recorder: None,
            })),
            listener: Box::new(Over {
                works: self.clone(),
                arrival: arrival.clone(),
                comparison,
            }),
        });
        Ok(true)
    }

    fn tell_missing(&self, arrival: &Arrival, missing: Missing) {
        let Arrival { area, plot, backup } = arrival;
        let name = format!("{area};{plot}");
        let all = self.backups().list(area, *plot).unwrap_or_default();
        let Some(number) = all.iter().position(|one| one.file == backup.file) else {
            return;
        };
        let load = format!("/plot {name} backup load {}", number + 1);
        let mut lines = Vec::new();
        if missing.chunks > 0 {
            let line = Message::new("work.lost.ground").arg(missing.chunks.to_string());
            lines.push(line.arg(name.clone()).arg(load.clone()));
        }
        if missing.beings > 0 {
            let line = Message::new("work.lost.beings").arg(missing.beings.to_string());
            let line = line.arg(missing.of.to_string()).arg(name);
            lines.push(line.arg(format!("{load} missing")));
        }
        for line in lines {
            self.texts()
                .send(Sender::Console, vec![line.tone(Tone::Error)]);
        }
    }

    /// The server stops as it should and saves its worlds after this. Whatever nobody could look at
    /// stays for the next start.
    pub(super) fn leave_arrivals(&self) {
        let arrivals = self.arrivals();
        if arrivals.is_known
            && arrivals.left.is_empty()
            && !arrivals.is_looking
            && let Err(error) = self.shelf().arrivals().over()
        {
            error!("the next start looks at plots as after a crash: {error}");
        }
    }
}
