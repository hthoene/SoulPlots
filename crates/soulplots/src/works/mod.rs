//! Does the [works](soulplots_core::work) that stand in the state, one after another where they
//! meet and side by side elsewhere.
//!
//! | File | For |
//! |---|---|
//! | `runner` | [`Works`]: which work begins when, and what follows when it is over |
//! | `listener` | one running work: progress, what it has changed, its end |
//! | `landing` | plots that went elsewhere stay locked until their ground is on the disk |
//! | `joined` | roads between plots that were joined or taken apart stay noted until they are on the disk |
//! | `condense` | moves the next plots of areas that are being condensed |
//! | `roads` | making roads anew behind all other works |
//! | `trim` | removes the chunks of a world no plot needs, on a thread of its own |
//! | `shelf` | the files of works, backups, and schematics on their way |
//! | `arrivals` | after a crash: whether something is missing of ground that came shortly before |
//! | `comparing` | whether the old chunks of an area that was taken over look as its settings say |
//! | `counting` | how many blocks unlinking would destroy |
//! | `measuring` | how much work is in a plot, for expiry |
//! | `guests` | players on the plots: closes their menus before, lifts them out of blocks after |
//!
//! Whoever begins a work only puts it into the state. [`Areas`](crate::areas::Areas) calls
//! [`Works::look`] for each change of them, and it begins as soon as it is on the disk.

mod arrivals;
mod comparing;
mod condense;
mod counting;
mod guests;
mod joined;
mod landing;
mod listener;
mod measuring;
mod roads;
mod runner;
mod shelf;
mod trim;

use soulkit_protect_server::{Handlers, Wake};
use soulkit_server::sdk::Concurrent;
use soulkit_server::sdk::prelude::*;

use crate::plugin::SoulPlots;
pub use runner::{Progress, Works};
pub use shelf::Shelf;

/// What the works hear of, each only as long as they need it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// Chunks are saved. A work that has changed them waits for that.
    Saved,
}

/// Registers the handlers besides those for worlds.
pub fn register(load: &mut Load<SoulPlots, Concurrent>) -> Result<Wake<Topic>> {
    let mut wake = Wake::default();
    let mut handlers = Handlers::new(load, &mut wake);
    handlers.add::<event::ChunksSaved>(Topic::Saved, |plugin, _, event| {
        let chunks = event.chunks().iter().map(|chunk| unpack(*chunk));
        plugin.works.saved(event.world(), chunks);
    })?;
    Ok(wake)
}

/// The chunk with this number: x stands in the lower half, z in the upper one.
#[allow(
    clippy::cast_possible_truncation,
    reason = "each half is taken by itself"
)]
pub const fn unpack(chunk: i64) -> [i32; 2] {
    [chunk as i32, (chunk >> 32) as i32]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_are_unpacked_with_their_signs() {
        assert_eq!(unpack(0x0000_0002_ffff_fffd), [-3, 2]);
        assert_eq!(unpack(-2), [-2, -1]);
    }
}
