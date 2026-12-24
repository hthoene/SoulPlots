//! Beings and things that go together with the ground they stand on.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use souledit_core::engine::RecordError;
use souledit_core::op::{EntityOperation, Within};
use souledit_core::world::Entity;
use soulkit::pos::BlockBox;

use super::repaint::{HEIGHTS, Repaint, area_box};
use super::site::{Columns, Scope, Site, around};
use crate::blank::{Blank, is_from_design};
use crate::grid::Plan;

/// Removes all beings but players from the columns that are written as a whole, and puts those of
/// schematics there.
#[derive(Debug)]
pub(super) struct Leaving {
    site: Arc<Site>,
    scope: Scope,
    within: BlockBox,
    /// Only in these chunks; `None` for all.
    chunks: Option<BTreeSet<[i32; 2]>>,
    /// Only those from schematics go: the ground becomes part of a plot.
    keeps_others: bool,
    coming: Vec<Entity>,
    found: Vec<Entity>,
}

impl Leaving {
    pub fn new(
        site: Arc<Site>,
        blank: &Blank,
        scope: Scope,
        chunks: Option<BTreeSet<[i32; 2]>>,
        keeps_others: bool,
    ) -> Self {
        let within = area_box(&site, scope)
            .unwrap_or_else(|| around(&site.chunks(scope), HEIGHTS[0], HEIGHTS[1]));
        let near = Plan {
            min: [within.min().x, within.min().z],
            max: [within.max().x, within.max().z],
        };
        let coming = blank.beings(&near, |at| {
            let chunk = at.section().chunk();
            let is_asked = |only: &BTreeSet<_>| only.contains(&[chunk.x, chunk.z]);
            let column = site.column(at.x, at.z);
            chunks.as_ref().is_none_or(is_asked)
                && Repaint::is_whole(scope, column)
                && blank.cover(at.x, at.z) == column.now
        });
        Self {
            site,
            scope,
            within,
            chunks,
            keeps_others,
            coming,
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
                && (!self.keeps_others || is_from_design(entity))
        });
        Ok(found)
    }

    fn added(&mut self) -> Result<Vec<Entity>, RecordError> {
        Ok(std::mem::take(&mut self.coming))
    }
}
