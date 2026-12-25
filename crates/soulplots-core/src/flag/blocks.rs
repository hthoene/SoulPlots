//! Lists of blocks: what an owner has written, and which of the server's block states that is.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use souledit_core::common::state::{Block, StateId, StateTable};
use soulkit_protect::BlockState;

use super::{MAX_ENTRIES, Wrong};

/// Blocks, states of blocks and tags, such as `stone`, `oak_door[open=true]` and `#signs`.
///
/// Reading it finds the numbers of the states once, so that a question is one short search. They
/// are those of the [`StateTable`] it was read with, until [`View::renew_lists`] finds them again
/// for new tags. Lists with the same entries are equal: that is what a file has of them.
///
/// [`View::renew_lists`]: crate::view::View::renew_lists
#[derive(Clone, Debug, Default)]
pub struct BlockList {
    entries: Box<[Arc<str>]>,
    /// The first and last number of each run of states, ascending and apart from each other.
    runs: Box<[[u32; 2]]>,
}

impl BlockList {
    /// Reads entries with a comma in between. Commas in brackets belong to an entry.
    pub(super) fn parse(text: &str, table: &StateTable, keeps_tags: bool) -> Result<Self, Wrong> {
        let mut depth = 0_u32;
        let parts = text.split(|letter| {
            match letter {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
            letter == ',' && depth == 0
        });
        Self::of(parts, table, keeps_tags)
    }

    /// The list of these entries. Repeated ones stand once. With `keeps_tags` a tag nobody knows
    /// stands in it and means no block.
    pub fn of<'a>(
        entries: impl IntoIterator<Item = &'a str>,
        table: &StateTable,
        keeps_tags: bool,
    ) -> Result<Self, Wrong> {
        let mut names: Vec<Arc<str>> = Vec::new();
        let mut runs = Vec::new();
        for entry in entries {
            let entry = entry.trim().to_lowercase();
            let entry = match entry.strip_prefix('#') {
                Some(tag) => format!("#{}", short(tag)),
                None => short(&entry).to_owned(),
            };
            if entry.is_empty() || names.iter().any(|name| **name == *entry) {
                continue;
            }
            if names.len() == MAX_ENTRIES {
                return Err(Wrong::TooMany);
            }
            match find(&entry, table, &mut runs) {
                Err(Wrong::UnknownTag(_)) if keeps_tags => {}
                found => found?,
            }
            names.push(entry.into());
        }
        if names.is_empty() {
            return Err(Wrong::Form);
        }
        Ok(Self {
            entries: names.into(),
            runs: tidy(runs),
        })
    }

    /// The same list with the blocks its tags have in this table; `None` if they are the same.
    pub(super) fn renewed(&self, table: &StateTable) -> Option<Self> {
        self.tags().next()?;
        let entries = self.entries.iter().map(AsRef::as_ref);
        let new = Self::of(entries, table, true).ok()?;
        (new.runs != self.runs).then_some(new)
    }

    /// The names of the tags in it.
    pub(super) fn tags(&self) -> impl Iterator<Item = &str> {
        self.entries
            .iter()
            .filter_map(|entry| entry.strip_prefix('#'))
    }

    /// The entries as they were given, in lower case and without `minecraft:`.
    pub fn entries(&self) -> &[Arc<str>] {
        &self.entries
    }

    /// Whether this state is in it.
    #[inline]
    pub fn has(&self, state: BlockState) -> bool {
        let behind = self.runs.partition_point(|run| run[0] <= state.0);
        behind > 0 && state.0 <= self.runs[behind - 1][1]
    }

    /// Whether the block with this name is in it, or everything in the tag with this name. For
    /// questions about a block that nobody has clicked or placed.
    pub fn names(&self, block: &str) -> bool {
        self.entries.iter().any(|entry| {
            let name = entry.split('[').next().unwrap_or(entry);
            name.strip_prefix('#').unwrap_or(name) == block
        })
    }

    /// The entries of both; `None` if they are too many.
    pub(super) fn with(&self, other: &Self) -> Option<Self> {
        let mut entries = self.entries.to_vec();
        let new = other.entries.iter();
        entries.extend(new.filter(|entry| !self.entries.contains(entry)).cloned());
        (entries.len() <= MAX_ENTRIES).then(|| Self {
            entries: entries.into(),
            runs: tidy([&*self.runs, &*other.runs].concat()),
        })
    }
}

impl PartialEq for BlockList {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl Eq for BlockList {}

impl Hash for BlockList {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.entries.hash(state);
    }
}

fn short(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

/// Adds the numbers of an entry's states.
fn find(entry: &str, table: &StateTable, runs: &mut Vec<[u32; 2]>) -> Result<(), Wrong> {
    let mut add = |block: &Block| {
        let states = block.states();
        if !states.is_empty() {
            runs.push([states.start.into(), u32::from(states.end) - 1]);
        }
    };
    if entry == "*" {
        return Err(Wrong::Everything);
    }
    if let Some(tag) = entry.strip_prefix('#') {
        let blocks = table
            .tag(tag)
            .ok_or_else(|| Wrong::UnknownTag(tag.into()))?;
        for &id in blocks {
            add(table.block(id));
        }
        return Ok(());
    }
    let name = entry.split('[').next().unwrap_or(entry);
    let unknown = || Wrong::UnknownBlock(name.into());
    let block = table.block(table.find(name).ok_or_else(unknown)?);
    let Some(values) = entry.strip_prefix(name).filter(|rest| !rest.is_empty()) else {
        add(block);
        return Ok(());
    };
    // Refuses properties and values the block does not have.
    table.parse(entry).map_err(|_| Wrong::Form)?;
    let values = values.trim_matches(['[', ']']);
    let pairs: Vec<_> = values
        .split(',')
        .filter_map(|pair| pair.split_once('='))
        .collect();
    let is_meant = |number: &u16| {
        StateId::new((*number).into()).is_some_and(|state| {
            pairs.iter().all(|(key, value)| {
                let property = block.property(key.trim());
                property.and_then(|property| block.value(state, property)) == Some(value.trim())
            })
        })
    };
    let states = block.states().filter(is_meant);
    runs.extend(states.map(|number| [number.into(); 2]));
    Ok(())
}

/// Ascending runs that neither touch nor overlap.
fn tidy(mut runs: Vec<[u32; 2]>) -> Box<[[u32; 2]]> {
    runs.sort_unstable();
    let mut tidy: Vec<[u32; 2]> = Vec::with_capacity(runs.len());
    for run in runs {
        match tidy.last_mut() {
            Some(last) if run[0] <= last[1] + 1 => last[1] = last[1].max(run[1]),
            _ => tidy.push(run),
        }
    }
    tidy.into()
}
