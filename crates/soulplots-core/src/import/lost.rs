//! What an import could not take over, or not as it was.

use soulkit::message::Message;

use crate::grid::PlotId;

/// The same thing at one or many plots of an area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost {
    /// The name of the area, if it is about one.
    pub area: String,
    /// What it is.
    pub what: Message,
    /// The plots it is about, if it is about some.
    pub plots: Vec<PlotId>,
}

/// So many entries are looked through for the same thing, so that a damaged file with something else
/// at each plot takes no longer.
const SAME: usize = 1000;

/// All of it, in the order it was found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Losses(Vec<Lost>);

impl Losses {
    /// This happened to a plot.
    pub fn at(&mut self, area: &str, plot: PlotId, what: Message) {
        self.add(area, what, Some(plot));
    }

    /// This happened, and to no plot in particular.
    pub fn say(&mut self, area: &str, what: Message) {
        self.add(area, what, None);
    }

    fn add(&mut self, area: &str, what: Message, plot: Option<PlotId>) {
        // The newest ones are the likeliest to come again, as tables are read one by one.
        let known = self.0.iter_mut().rev().take(SAME);
        let mut same = known.filter(|lost| lost.area == area && lost.what == what);
        if let Some(lost) = same.next() {
            lost.plots.extend(plot);
        } else {
            self.0.push(Lost {
                area: area.to_owned(),
                what,
                plots: plot.into_iter().collect(),
            });
        }
    }

    /// Everything, one entry for each thing.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Lost> {
        self.0.iter()
    }

    /// Whether nothing is lost.
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
