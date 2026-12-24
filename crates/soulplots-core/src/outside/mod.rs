//! What other plugins hear and read of plots, as texts that need no version in common with them.
//!
//! | File | For |
//! |---|---|
//! | `authors` | [`Authors`]: which plugin has changed a plot |
//! | `event` | the data of SoulPlots' own events |
//! | `placeholder` | the values of the placeholders `%soulplots_…%` |

mod authors;
mod event;
mod placeholder;

pub use authors::Authors;
pub use event::{
    ASK, CLUSTER, CROSSED, GROUND, Lines, PLOT, ask, ask_cluster, changes, cluster_changes,
    crossing, differences, flags, ground_done, player, players,
};
pub use placeholder::{Around, Asked, Placeholder, about};
