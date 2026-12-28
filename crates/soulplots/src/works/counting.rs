//! Counting what unlinking would destroy, before anybody is asked.

use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use souledit_core::engine::{End, Progress, SessionId, Summary, Urgency};
use souledit_core::op::Operation;
use souledit_world::{Listener, Order, Start, Work};
use soulkit::command::Sender;
use soulkit_server::by_target;
use soulkit_server::sdk::{Error, Result, WorldHandle};
use soulplots_commands::access::Spot;
use soulplots_core::work::{Losses, SignText};

use super::Works;

/// Nobody waits longer for a question.
const PATIENCE: Duration = Duration::from_secs(10);
/// Far from the numbers of works.
const SESSION: u128 = 1 << 40;

/// Tells whoever waits that the counting is over.
#[derive(Debug)]
struct Over(SyncSender<bool>);

/// As WASM a plugin does one thing at a time: while it waits, nothing is counted.
const CAN_WAIT: bool = by_target(true, false);

impl Listener for Over {
    fn progress(&mut self, _: &Progress, _: usize) {}

    fn finished(&mut self, summary: &Summary) {
        // Nobody may be waiting any more.
        let _ = self.0.try_send(summary.end == End::Done);
    }
}

impl Works {
    /// How many blocks players have built between the lots of a plot. Waits for the world, so never
    /// within a tick; `None` if it cannot be found out soon.
    pub fn lost_blocks(&self, spot: Spot) -> Option<u64> {
        if CAN_WAIT {
            self.count(spot).ok().flatten()
        } else {
            None
        }
    }

    fn count(&self, spot: Spot) -> Result<Option<u64>> {
        let view = self.areas().get();
        let gone = || Error::msg("the plot is gone");
        let area = view.area(spot.area).ok_or_else(gone)?;
        if area.is_natural() {
            // The landscape there would have to be generated, which takes longer than anybody waits.
            return Ok(None);
        }
        let plot = area.plots.at(spot.id).and_then(|plot| area.plots.get(plot));
        let world = view.world_of(spot.area).ok_or_else(gone)?;
        let blank = self.blank(area)?;
        // Nothing is written, so no sign either.
        let no_sign = |_: &_| SignText::default();
        let tables = self.areas().files().tables()?;
        let with = self.materials(&blank, &tables, &no_sign);
        let (losses, count) = Losses::new(area, plot.ok_or_else(gone)?, &with);
        let (over, waits) = sync_channel(1);
        self.edits()?.submit(Order {
            session: SessionId(SESSION),
            work: Work::Ready(Box::new(Start {
                whose: Sender::Console,
                world: WorldHandle {
                    index: world.index,
                    generation: world.generation,
                },
                urgency: Urgency::Interactive,
                operation: Operation::Column(Box::new(losses)),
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
            listener: Box::new(Over(over)),
        });
        let is_done = waits.recv_timeout(PATIENCE).unwrap_or(false);
        Ok(is_done.then(|| count.load(std::sync::atomic::Ordering::Relaxed)))
    }
}
