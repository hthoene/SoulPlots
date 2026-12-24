//! A work while it runs: its edits, and what they have changed.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use souledit_core::common::section::SectionContent;
use souledit_core::engine::{
    Change, End, EntityChange, EntityTruth, Progress, RecordError, Recorder, Summary,
};
use souledit_core::world::Entity;
use souledit_world::Listener;
use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit::pos::{ChunkPos, SectionPos};
use soulplots_core::view::WorkNo;
use soulplots_core::work::{Left, Work};

use super::{Works, roads};

/// The chunks a work has changed at a place since the server runs, also in attempts that failed.
#[derive(Clone, Debug, Default)]
pub struct Changed(Arc<Mutex<Chunks>>);

#[derive(Debug, Default)]
struct Chunks {
    /// Those with other blocks.
    blocks: BTreeSet<[i32; 2]>,
    /// Those with other beings. The server does not say when it has saved these.
    beings: BTreeSet<[i32; 2]>,
    /// Those of the first that the server has said to be saved since. They are clean now, so it
    /// will not name them again. The last change may have missed that by a hair.
    saved: BTreeSet<[i32; 2]>,
}

/// How an attempt ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Over {
    Done,
    /// The plugin stops.
    Stopped,
    /// The reason, for the log.
    Failed(String),
}

/// One attempt at a part of a work: all of its edits.
#[derive(Debug)]
pub struct Run {
    pub works: Works,
    pub number: WorkNo,
    pub work: Arc<Work>,
    /// The edits that are not over yet, and the first thing that went wrong.
    left: Mutex<(usize, Over)>,
}

/// Hears of one edit of a work.
#[derive(Debug)]
pub struct Follow {
    pub run: Arc<Run>,
    /// When to tell the player the next time; `None` for never.
    pub next: Option<Duration>,
}

impl Run {
    pub fn new(works: Works, number: WorkNo, work: Arc<Work>, edits: usize) -> Arc<Self> {
        Arc::new(Self {
            works,
            number,
            work,
            left: Mutex::new((edits, Over::Done)),
        })
    }

    /// An edit is over. From any thread; answers with the end of all if it was the last one.
    pub fn over(&self, end: Over) -> Option<Over> {
        let mut left = self.left.lock().unwrap_or_else(PoisonError::into_inner);
        left.0 = left.0.saturating_sub(1);
        if left.1 == Over::Done || end == Over::Stopped {
            left.1 = end;
        }
        (left.0 == 0).then(|| left.1.clone())
    }
}

impl Changed {
    fn chunks(&self) -> MutexGuard<'_, Chunks> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The server has handed chunks to its storage while the work runs.
    pub fn saved(&self, chunks: &BTreeSet<[i32; 2]>) {
        let mut all = self.chunks();
        let saved: Vec<_> = all.blocks.intersection(chunks).copied().collect();
        all.saved.extend(saved);
    }

    /// What a crash would undo now.
    pub fn left(&self) -> Left {
        let all = self.chunks();
        let unsaved = &all.blocks - &all.saved;
        let quiet = &(&all.blocks | &all.beings) - &unsaved;
        Left { unsaved, quiet }
    }
}

impl Recorder for Changed {
    fn record(&mut self, chunk: ChunkPos, _: &[Change<'_>]) -> Result<(), RecordError> {
        let mut all = self.chunks();
        let chunk = [chunk.x, chunk.z];
        all.saved.remove(&chunk);
        all.blocks.insert(chunk);
        Ok(())
    }

    fn correct(&mut self, _: ChunkPos, _: &[SectionContent]) -> Result<(), RecordError> {
        Ok(())
    }

    fn record_entities(&mut self, _: EntityChange, all: &[Entity]) -> Result<(), RecordError> {
        let chunks = all.iter().map(Entity::chunk);
        let chunks = chunks.map(|chunk| [chunk.x, chunk.z]);
        self.chunks().beings.extend(chunks);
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
        let (Some(next), Some(player)) = (self.next, self.run.work.by) else {
            return;
        };
        if running < next {
            return;
        }
        self.next = Some(running + self.run.works.pause());
        let percent = progress.done * 100 / progress.chunks.max(1);
        let what = Message::new("work.progress");
        let what = what
            .arg(percent.to_string())
            .arg(running.as_secs().to_string());
        self.run
            .works
            .texts()
            .send(Sender::Player(player), vec![what]);
    }

    fn finished(&mut self, summary: &Summary) {
        let end = match &summary.end {
            // Those that are not there would stay as they were.
            // There are no roads yet where the world is not made.
            End::Done if summary.not_loaded > 0 && roads::part(&self.run.work).is_none() => {
                Over::Failed(format!("{} chunks could not be loaded", summary.not_loaded))
            }
            End::Done => Over::Done,
            End::Stopped => Over::Stopped,
            End::Failed(failure) => Over::Failed(failure.to_string()),
            End::Cancelled | End::LimitReached => Over::Failed("cancelled".to_owned()),
        };
        self.run.works.over(&self.run, end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_while_the_work_runs_is_not_waited_for() {
        let mut changed = Changed::default();
        changed.record(ChunkPos::new(0, 0), &[]).unwrap();
        changed.record(ChunkPos::new(0, 1), &[]).unwrap();
        changed.saved(&BTreeSet::from([[0, 0], [5, 5]]));
        let left = changed.left();
        assert_eq!(left.unsaved, BTreeSet::from([[0, 1]]));
        assert_eq!(left.quiet, BTreeSet::from([[0, 0]]));

        // Nothing would ever say that it is over.
        changed.saved(&BTreeSet::from([[0, 1]]));
        assert!(changed.left().unsaved.is_empty());

        changed.record(ChunkPos::new(0, 0), &[]).unwrap();
        assert_eq!(changed.left().unsaved, BTreeSet::from([[0, 0]]));
    }
}
