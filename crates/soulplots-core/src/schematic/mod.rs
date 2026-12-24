//! Schematics: files with plots and roads.
//!
//! | File | For |
//! |---|---|
//! | `name` | [`Name`]s of files, which never lead out of their folder |
//! | `file` | reading and writing them, and those of an area's roads |
//! | `cut` | [`Part`]s of an area that become a file |

mod cut;
mod file;
mod name;
#[cfg(test)]
mod tests;

pub use cut::{Copying, Part, Task};
pub use file::{Loaded, designs, explain, load, save};
pub use name::{Name, ROADS, road_file};
