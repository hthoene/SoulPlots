//! A work while it runs: its edits, and what they have changed.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use souledit_core::clipboard::Clipboard;
use souledit_core::common::section::SectionContent;
use souledit_core::engine::{
    Change, End, EntityChange, EntityTruth, Progress, RecordError, Recorder, Summary,
};
use souledit_core::op::Trouble;
use souledit_core::world::Entity;
use souledit_world::Listener;
use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit::pos::{ChunkPos, SectionPos};
use soulplots_core::view::WorkNo;
use soulplots_core::work::{Chunks, Order, Work};

use super::{Works, roads};

/// The chunks a work has changed at a place since the server runs, also in attempts that failed.
#[derive(Clone, Debug, Default)]
pub struct Changed(Arc<Mutex<Chunks>>);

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
    /// Which edit of the work it is, and of how many.
    pub part: [usize; 2],
    /// The ground that is generated for it.
    pub made: Option<Made>,
}

/// Ground that is generated right before an edit.
#[derive(Debug)]
pub struct Made {
    /// Why there is none.
    pub trouble: Arc<OnceLock<Trouble>>,
    /// Where it is.
    pub ground: Arc<Clipboard>,
}

impl Made {
    /// Why nothing was changed, if so.
    fn failure(&self) -> Option<String> {
        if let Some(trouble) = self.trouble.get() {
            return Some(format!("the ground cannot be generated: {trouble:?}"));
        }
        let missing = self.ground.content().err()?;
        Some(format!("the generated ground is not there: {missing:?}"))
    }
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
    fn all(&self) -> MutexGuard<'_, Chunks> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// These are not on the disk either.
    pub fn add(&self, chunks: Chunks) {
        self.all().extend(chunks);
    }

    /// What a crash could undo now.
    pub fn chunks(&self) -> Chunks {
        self.all().clone()
    }
}

impl Recorder for Changed {
    fn record(&mut self, chunk: ChunkPos, _: &[Change<'_>]) -> Result<(), RecordError> {
        self.all().insert([chunk.x, chunk.z]);
        Ok(())
    }

    fn correct(&mut self, _: ChunkPos, _: &[SectionContent]) -> Result<(), RecordError> {
        Ok(())
    }

    fn record_entities(&mut self, _: EntityChange, all: &[Entity]) -> Result<(), RecordError> {
        let chunks = all.iter().map(Entity::chunk);
        self.all().extend(chunks.map(|chunk| [chunk.x, chunk.z]));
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
        // Each part of a large work is an edit of its own.
        let [before, all] = self.part.map(|part| part as u64);
        let percent = progress.done * 100 / progress.chunks.max(1);
        let percent = (before * 100 + percent) / all.max(1);
        let what = Message::new(if self.run.work.order == Order::Ground {
            "work.progress-area"
        } else {
            "work.progress"
        });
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
            End::Done => match self.made.as_ref().and_then(Made::failure) {
                Some(why) => Over::Failed(why),
                None => Over::Done,
            },
            End::Stopped => Over::Stopped,
            End::Failed(failure) => Over::Failed(failure.to_string()),
            End::Cancelled | End::LimitReached => Over::Failed("cancelled".to_owned()),
        };
        self.run.works.over(&self.run, end);
    }
}
