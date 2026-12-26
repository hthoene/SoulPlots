//! A work while it runs: its edits, and what they have changed.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use souledit_core::clipboard::Clipboard;
use souledit_core::common::nbt::{Compound, Limits, Tag};
use souledit_core::common::section::{BlockEntity, SectionContent};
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
use soulplots_core::work::{Left, Order, Work};

use super::{Works, roads};

/// Data that takes more memory than this counts as other data without being compared.
const DATA_BYTES: usize = 1 << 20;

/// The chunks a work has changed at a place since the server runs, also in attempts that failed.
#[derive(Clone, Debug, Default)]
pub struct Changed(Arc<Mutex<Chunks>>);

#[derive(Debug, Default)]
struct Chunks {
    /// Those with other blocks.
    blocks: BTreeSet<[i32; 2]>,
    /// Those with other beings only, or with nothing but data that was there already. The server does
    /// not say when it has saved these.
    quiet: BTreeSet<[i32; 2]>,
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
        let quiet = &(&all.blocks | &all.quiet) - &unsaved;
        Left { unsaved, quiet }
    }
}

/// Whether a section is another one afterwards. The engine also writes data that says less than what
/// is there, such as the text of a sign without its colour; for the server nothing changes then.
fn is_other(change: &Change<'_>) -> bool {
    let (old, new) = (change.old, change.new);
    let is_known = |entity: &BlockEntity| {
        let limits = Limits::of_bytes(DATA_BYTES);
        let before = old.block_entities.iter().find(|e| e.block == entity.block);
        let before = before.and_then(|before| before.data.decode(limits).ok());
        let data = entity.data.decode(limits).ok();
        data.zip(before)
            .is_some_and(|(data, before)| says(&before, &data))
    };
    !new.blocks.changing(&old.blocks).is_empty()
        || !new.differing_biomes(old).is_empty()
        || !new.block_entities.iter().all(is_known)
}

/// Whether data holds everything that other data does.
fn says(all: &Compound, part: &Compound) -> bool {
    part.iter()
        .all(|(name, value)| match (all.get(name), value) {
            (Some(Tag::Compound(all)), Tag::Compound(part)) => says(all, part),
            (all, value) => all == Some(value),
        })
}

impl Recorder for Changed {
    fn record(&mut self, chunk: ChunkPos, sections: &[Change<'_>]) -> Result<(), RecordError> {
        let mut all = self.chunks();
        let chunk = [chunk.x, chunk.z];
        if !sections.iter().any(is_other) {
            all.quiet.insert(chunk);
            return Ok(());
        }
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
        self.chunks().quiet.extend(chunks);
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

#[cfg(test)]
mod tests {
    use souledit_core::common::nbt::EncodedCompound;
    use souledit_core::common::state::StateId;
    use soulkit::pos::BlockIndex;

    use super::*;

    /// A sign with these entries for its front.
    fn sign(front: &[(&str, &str)]) -> SectionContent {
        let entries = front.iter();
        let front = entries.map(|(name, text)| (Box::from(*name), Tag::String((*text).to_owned())));
        let front = Tag::Compound(front.collect());
        let data = Compound::from_iter([(Box::from("front_text"), front)]);
        let mut section = SectionContent::keep(0);
        let block = BlockIndex::at(1, 2, 3);
        section.blocks.set(block, StateId::new(5).unwrap());
        section.block_entities.push(BlockEntity {
            block,
            data: EncodedCompound::new(&data).unwrap(),
        });
        section
    }

    #[test]
    fn what_is_saved_while_the_work_runs_is_not_waited_for() {
        let (old, new) = (SectionContent::keep(0), sign(&[("line", "Anna")]));
        let sections = [Change {
            old: &old,
            new: &new,
        }];
        let mut changed = Changed::default();
        changed.record(ChunkPos::new(0, 0), &sections).unwrap();
        changed.record(ChunkPos::new(0, 1), &sections).unwrap();
        changed.saved(&BTreeSet::from([[0, 0], [5, 5]]));
        let left = changed.left();
        assert_eq!(left.unsaved, BTreeSet::from([[0, 1]]));
        assert_eq!(left.quiet, BTreeSet::from([[0, 0]]));

        // Nothing would ever say that it is over.
        changed.saved(&BTreeSet::from([[0, 1]]));
        assert!(changed.left().unsaved.is_empty());

        changed.record(ChunkPos::new(0, 0), &sections).unwrap();
        assert_eq!(changed.left().unsaved, BTreeSet::from([[0, 0]]));
    }

    #[test]
    fn a_sign_that_says_the_same_is_not_waited_for() {
        let there = sign(&[("color", "black"), ("line", "Anna")]);
        let is_waited_for = |line: &str| {
            let new = sign(&[("line", line)]);
            let mut changed = Changed::default();
            let sections = [Change {
                old: &there,
                new: &new,
            }];
            changed.record(ChunkPos::new(0, 0), &sections).unwrap();
            let left = changed.left();
            assert_ne!(left.unsaved.is_empty(), left.quiet.is_empty());
            !left.unsaved.is_empty()
        };
        assert!(!is_waited_for("Anna"));
        assert!(is_waited_for("Ben"));
    }
}
