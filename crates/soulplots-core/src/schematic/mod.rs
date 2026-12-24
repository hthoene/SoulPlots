//! Schematics: files with plots and roads.
//!
//! | File | For |
//! |---|---|
//! | `name` | [`Name`]s of files, which never lead out of their folder |
//! | `file` | reading and writing them, and those of an area's roads |
//! | `cut` | [`Part`]s of an area that become a file |
//! | `world` | a plot as a [world](save_world) of its own |
//! | `pack` | region files and archives for it |

mod cut;
mod file;
mod name;
mod pack;
#[cfg(test)]
mod tests;
mod world;

pub use cut::{Copying, Part, Task};
pub use file::{Loaded, Losses, designs, explain, load, save};
pub use name::{Name, ROADS, road_file};
pub use world::{Title, save_world};
