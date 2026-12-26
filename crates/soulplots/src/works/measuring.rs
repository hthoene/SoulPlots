//! Measuring how much work is in plots, for expiry and for admins who ask.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::vec::IntoIter;

use souledit_core::engine::{End, Progress, SessionId, Summary, Urgency};
use souledit_core::op::Operation;
use souledit_world::{Listener, Order, Start, Work};
use soulkit::command::Sender;
use soulkit_server::sdk::{Error, Result, WorldHandle, error, scheduler};
use soulplots_commands::access::Spot;
use soulplots_core::analysis::Values;
use soulplots_core::work::{Measured, Measuring};

use super::Works;

/// Far from the numbers of works.
const SESSION: u128 = 1 << 41;

/// Gets the values, or `None` if they cannot be found out.
type Done = Box<dyn FnOnce(Option<Values>) + Send>;
/// Gets those of all plots.
type All = Box<dyn FnOnce(Vec<Option<Values>>) + Send>;

/// Hands over what was measured when all columns were looked at.
struct Over {
    measured: Measured,
    done: Option<Done>,
}

impl fmt::Debug for Over {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Over").finish_non_exhaustive()
    }
}

impl Listener for Over {
    fn progress(&mut self, _: &Progress, _: usize) {}

    fn finished(&mut self, summary: &Summary) {
        if let Some(done) = self.done.take() {
            done((summary.end == End::Done).then(|| self.measured.values()));
        }
    }
}

impl Works {
    /// Measures how much work is in these plots, one after another. `None` where that is not possible.
    pub fn measure_all(
        &self,
        spots: Vec<Spot>,
        done: impl FnOnce(Vec<Option<Values>>) + Send + 'static,
    ) {
        let found = Vec::with_capacity(spots.len());
        self.measure_next(spots.into_iter(), found, Box::new(done));
    }

    fn measure_next(&self, mut left: IntoIter<Spot>, found: Vec<Option<Values>>, done: All) {
        let Some(spot) = left.next() else {
            done(found);
            return;
        };
        let (this, rest) = (
            self.clone(),
            Arc::new(Mutex::new(Some((left, found, done)))),
        );
        let kept = Arc::clone(&rest);
        let go_on = move |values: Option<Values>| {
            let rest = kept.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some((left, mut found, done)) = rest {
                found.push(values);
                this.measure_next(left, found, done);
            }
        };
        let after = go_on.clone();
        // What has been measured is told by the engine, which does not like to be asked meanwhile.
        let told = move |values| {
            if let Err(error) = scheduler::run_async(move || after(values)) {
                error!("plots are not measured to the end: {error}");
            }
        };
        if self.measure(spot, Box::new(told)).is_err() {
            go_on(None);
        }
    }

    /// Measures how much work is in a plot and hands it to `done`, but not after an error.
    pub fn measure(&self, spot: Spot, done: Done) -> Result<()> {
        let view = self.areas().get();
        let gone = || Error::msg("the plot is gone");
        let area = view.area(spot.area).ok_or_else(gone)?;
        let plot = area.plots.at(spot.id).and_then(|plot| area.plots.get(plot));
        let world = view.world_of(spot.area).ok_or_else(gone)?;
        let tables = self.areas().files().tables()?;
        let (measuring, measured) =
            Measuring::new(area, plot.ok_or_else(gone)?, self.blank(area)?, &tables);
        self.edits()?.submit(Order {
            session: SessionId(SESSION),
            work: Work::Ready(Box::new(Start {
                whose: Sender::Console,
                world: WorldHandle {
                    index: world.index,
                    generation: world.generation,
                },
                urgency: Urgency::Bulk,
                operation: Operation::Column(Box::new(measuring)),
                entities: None,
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
                measured,
                done: Some(done),
            }),
        });
        Ok(())
    }
}
