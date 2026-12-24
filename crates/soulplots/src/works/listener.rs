//! A work while it runs.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use souledit_core::common::section::SectionContent;
use souledit_core::engine::{
    Change, EntityChange, EntityTruth, Progress, RecordError, Recorder, Summary,
};
use souledit_core::world::Entity;
use souledit_world::Listener;
use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit::pos::{ChunkPos, SectionPos};
use soulplots_core::view::WorkNo;
use soulplots_core::work::{Order, Work};

use super::Works;

/// The chunks a work has changed since the server runs, also in attempts that failed.
#[derive(Clone, Debug, Default)]
pub struct Changed(Arc<Mutex<BTreeSet<[i32; 2]>>>);

/// Hears of one work.
#[derive(Debug)]
pub struct Follow {
    pub works: Works,
    pub number: WorkNo,
    pub work: Arc<Work>,
    pub changed: Changed,
    /// When to tell the player the next time; `None` for never.
    pub next: Option<Duration>,
}

impl Changed {
    pub fn all(&self) -> BTreeSet<[i32; 2]> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Recorder for Changed {
    fn record(&mut self, chunk: ChunkPos, _: &[Change<'_>]) -> Result<(), RecordError> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert([chunk.x, chunk.z]);
        Ok(())
    }

    fn correct(&mut self, _: ChunkPos, _: &[SectionContent]) -> Result<(), RecordError> {
        Ok(())
    }

    fn record_entities(&mut self, _: EntityChange, _: &[Entity]) -> Result<(), RecordError> {
        Ok(())
    }

    fn correct_entities(&mut self, _: EntityChange, _: &[EntityTruth]) -> Result<(), RecordError> {
        Ok(())
    }

    fn flush(&mut self) -> Result<(), RecordError> {
        Ok(())
    }

    fn finish(&mut self, _: &Summary, _: &[SectionPos]) -> Result<(), RecordError> {
        Ok(())
    }
}

impl Listener for Follow {
    fn progress(&mut self, progress: &Progress, _: usize) {
        let running = Duration::from_nanos(progress.running_ns);
        let (Some(next), Some(player)) = (self.next, self.work.by) else {
            return;
        };
        if running < next {
            return;
        }
        self.next = Some(running + self.works.pause());
        let percent = progress.done * 100 / progress.chunks.max(1);
        let what = Message::new(if self.work.order == Order::Ground {
            "work.progress-area"
        } else {
            "work.progress"
        });
        let what = what
            .arg(percent.to_string())
            .arg(running.as_secs().to_string());
        self.works.texts().send(Sender::Player(player), vec![what]);
    }

    fn finished(&mut self, summary: &Summary) {
        self.works.finished(self, summary);
    }
}
