//! What commands see and change: the plots as they are when a line is typed, and the server around
//! them.

use std::fmt;
use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulplots_core::flag::StateTable;
use soulplots_core::plot::Plot;
use soulplots_core::settings::Settings;
use soulplots_core::view::{View, WorldKey};
use soulplots_core::work::Tables;

use crate::access::{self, Right, Spot};

/// What commands need of the server around them. The plugin implements it, and tests do.
pub trait Server: Send + Sync {
    /// Changes the plots in one step. An error changes nothing. The change counts at once and is
    /// saved soon. `edit` must not ask the server for anything.
    fn change(&self, edit: Edit<'_>) -> Result<(), Message>;

    /// Runs something off the tick with the newest state as soon as all changes up to now are on
    /// disk. For what must not begin before, such as work on the ground.
    fn saved(&self, then: Saved);

    /// The world with this id of its dimension.
    fn world(&self, id: &str) -> Option<WorldKey>;

    /// Where a player in the game is.
    fn position(&self, player: u128) -> Option<(WorldKey, BlockPos)>;

    /// When a player who is not in the game was seen last, in milliseconds since 1970.
    fn last_seen(&self, player: u128) -> Option<i64>;

    /// Whether a player in the game has a permission, whoever runs the command.
    fn may(&self, player: u128, node: &str) -> bool;

    /// Lets the server know a permission no command has, right before it is asked for: operators
    /// have every one it does not know, whatever the settings say.
    fn know(&self, node: &str);

    /// The blocks of the server; `None` while they are not read.
    fn states(&self) -> Option<Arc<StateTable>>;

    /// The same with the biomes.
    fn tables(&self) -> Option<Tables>;

    /// How many blocks would be lost if a merged plot was unlinked. Waits for the world, so only off
    /// the tick; `None` if that takes too long or the world is not loaded.
    fn lost_blocks(&self, spot: Spot) -> Option<u64>;

    /// Whether there is an item with this name.
    fn has_item(&self, name: &str) -> bool;

    /// The time in milliseconds since 1970.
    fn now_ms(&self) -> i64;

    /// Reads settings, areas and, if it was damaged, the file with the plots again. Touches files,
    /// so only for work off the tick.
    fn reload(&self) -> Renewed;
}

/// What came of reading everything again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Renewed {
    /// What is wrong with the settings; then the old ones stay in force.
    pub problems: Vec<Problem>,
    /// What waits for the next start.
    pub waiting: Vec<Problem>,
    /// What is wrong with the file of the plots, if it had to be read again.
    pub plots: Vec<Problem>,
}

/// One step of a change, called once.
pub type Edit<'a> = &'a mut dyn FnMut(&mut View) -> Result<(), Message>;

/// What follows when changes are on disk.
pub type Saved = Box<dyn FnOnce(&Arc<View>) + Send>;

/// What a typed line sees.
#[derive(Clone)]
pub struct Seen {
    /// The plots it began with.
    pub view: Arc<View>,
    /// The settings in force.
    pub settings: Arc<Settings>,
    /// The server, through which plots are changed.
    pub server: Arc<dyn Server>,
}

impl Seen {
    /// Changes plots and gives what `edit` answers. It gets the newest state, which can be ahead of
    /// [`Self::view`], so whatever was checked before has to be checked again in it. An error
    /// changes nothing, whatever `edit` has done until then.
    pub fn change<R>(
        &self,
        edit: impl FnOnce(&mut View) -> Result<R, Message>,
    ) -> Result<R, Message> {
        let mut edit = Some(edit);
        let mut result = None;
        self.server.change(&mut |view| {
            if let Some(edit) = edit.take() {
                result = Some(edit(view)?);
            }
            Ok(())
        })?;
        result.ok_or_else(|| Message::new("access.closed"))
    }

    /// The same for one plot, as long as the sender still has the right to it.
    pub fn change_plot<R>(
        &self,
        spot: Spot,
        right: Right,
        edit: impl FnOnce(&mut Plot) -> Result<R, Message>,
    ) -> Result<R, Message> {
        self.change(|view| {
            let area = view.area_mut(spot.area).ok_or_else(access::no_area)?;
            let (number, _) = right.check(area, spot.id)?;
            let changed = area.plots.change(number, edit);
            changed.map_err(|why| access::refused(&why, area))?
        })
    }
}

impl fmt::Debug for Seen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Seen")
            .field("view", &self.view)
            .finish_non_exhaustive()
    }
}
