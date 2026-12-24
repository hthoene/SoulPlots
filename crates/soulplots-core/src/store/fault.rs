//! What can be wrong in `plots.log`, and how the console says it.

use soulkit::message::Message;

use super::line::BadLine;
use crate::grid::PlotId;
use crate::plot::ShapeError;
use crate::set::ChangeError;

/// Why something in the file cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// The line itself.
    Line(BadLine),
    /// The JSON of a plot does not have the expected form.
    Form(String),
    /// Its name is none of an area with an id.
    Key,
    /// The name of a work is not its number.
    Work,
    /// The name of a cluster is not that of an area with its own behind it.
    Cluster,
    /// It has neither an owner nor lots, or both.
    Owner,
    /// Its lots are no plot.
    Shape(ShapeError),
    /// It stands under another id than its lowest one, which is this.
    Base(PlotId),
    /// Its name cannot be one.
    Name,
    /// It has too many members.
    Members,
    /// It cannot be put beside the others.
    Place(ChangeError),
    /// A later version has written the file, in a form this one does not know.
    Version(String),
}

impl Fault {
    pub fn message(&self) -> Message {
        match self {
            Self::Line(BadLine::Torn) => Message::new("store.torn"),
            Self::Line(BadLine::Changed) => Message::new("store.changed"),
            Self::Line(BadLine::Form(why)) | Self::Form(why) => {
                Message::new("store.form").arg(why.clone())
            }
            Self::Key => Message::new("store.key"),
            Self::Work => Message::new("store.work"),
            Self::Cluster => Message::new("store.cluster"),
            Self::Owner => Message::new("store.owner"),
            Self::Shape(ShapeError::Empty) => Message::new("store.no-lots"),
            Self::Shape(ShapeError::Twice(id)) | Self::Place(ChangeError::Taken(id)) => {
                Message::new("store.twice").arg(id.to_string())
            }
            Self::Shape(ShapeError::OneSided(id, _)) => {
                Message::new("store.one-sided").arg(id.to_string())
            }
            Self::Shape(ShapeError::Apart(id)) => Message::new("store.apart").arg(id.to_string()),
            Self::Base(id) => Message::new("store.base").arg(id.to_string()),
            Self::Name => Message::new("store.name"),
            Self::Members => Message::new("store.members"),
            Self::Place(ChangeError::NameTaken(_)) => Message::new("store.name-taken"),
            Self::Place(_) => Message::new("store.no-place"),
            Self::Version(version) => Message::new("store.version").arg(version.clone()),
        }
    }
}
