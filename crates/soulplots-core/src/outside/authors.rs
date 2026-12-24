//! Which plugins have changed plots.

use std::sync::Arc;

use crate::grid::PlotId;
use crate::view::{AreaNo, View};

/// Whose changes others have not been told of yet. Several changes can be told as one, so each plot
/// says for itself who it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Authors(Vec<Change>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Change {
    /// The number of [`View::plugin_changes`] that has it.
    number: u64,
    area: AreaNo,
    plot: PlotId,
    plugin: Arc<str>,
}

impl Authors {
    /// Notes the plots a plugin has changed, in the step that does it: `now` was `before`.
    pub fn note(&mut self, plugin: &Arc<str>, before: &View, now: &mut View) {
        now.plugin_changes += 1;
        let number = now.plugin_changes;
        // Of a change that was refused in the end.
        self.0.retain(|change| change.number < number);
        for (area, place) in now.areas() {
            let Some(old) = before.area(area) else {
                continue;
            };
            let changed = place.plots.changed_since(Some(&old.plots)).into_iter();
            let plots = changed.flat_map(|(was, is)| [was, is]).flatten();
            self.0.extend(plots.map(|plot| Change {
                number,
                area,
                plot: plot.id(),
                plugin: Arc::clone(plugin),
            }));
        }
    }

    /// Takes out what is a part of this state.
    #[must_use]
    pub fn take(&mut self, now: &View) -> Self {
        let is_told = |change: &mut Change| change.number <= now.plugin_changes;
        Self(self.0.extract_if(.., is_told).collect())
    }

    /// The plugin that has changed the plot with this lowest id last.
    pub(super) fn of(&self, area: AreaNo, plot: PlotId) -> Option<&str> {
        let mut changes = self.0.iter().rev();
        let change = changes.find(|change| (change.area, change.plot) == (area, plot));
        change.map(|change| &*change.plugin)
    }
}
