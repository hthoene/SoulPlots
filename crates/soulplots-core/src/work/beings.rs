//! Beings and things that go together with the ground they stand on.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use souledit_core::engine::RecordError;
use souledit_core::op::{EntityOperation, Within};
use souledit_core::world::Entity;
use soulkit::pos::BlockBox;

use super::repaint::Repaint;
use super::site::{Columns, Scope, Site};

/// Removes all beings but players from the columns that are written as a whole.
#[derive(Debug)]
pub(super) struct Leaving {
    site: Arc<Site>,
    scope: Scope,
    within: BlockBox,
    /// Only in these chunks; `None` for all.
    chunks: Option<BTreeSet<[i32; 2]>>,
    found: Vec<Entity>,
}

impl Leaving {
    pub const fn new(
        site: Arc<Site>,
        scope: Scope,
        within: BlockBox,
        chunks: Option<BTreeSet<[i32; 2]>>,
    ) -> Self {
        Self {
            site,
            scope,
            within,
            chunks,
            found: Vec::new(),
        }
    }
}

impl EntityOperation for Leaving {
    fn within(&self) -> Within {
        Within::Blocks(self.within)
    }

    fn found(&mut self, entities: Vec<Entity>) {
        self.found = entities;
    }

    fn removed(&mut self) -> Result<Vec<Entity>, RecordError> {
        let mut chunks: HashMap<[i32; 2], Columns> = HashMap::new();
        let mut found = std::mem::take(&mut self.found);
        found.retain(|entity| {
            let chunk = entity.chunk();
            let only = self.chunks.as_ref();
            if only.is_some_and(|only| !only.contains(&[chunk.x, chunk.z])) {
                return false;
            }
            let columns = chunks.entry([chunk.x, chunk.z]);
            let columns = columns.or_insert_with(|| self.site.columns(chunk));
            Repaint::is_whole(self.scope, columns.of(entity.block()))
        });
        Ok(found)
    }

    fn added(&mut self) -> Result<Vec<Entity>, RecordError> {
        Ok(Vec::new())
    }
}
