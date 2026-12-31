//! What commands see and change: the plots as they are when a line is typed, and the server around
//! them.

use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use soulkit::command::Sender;
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulkit::selection::Selection;
use soulplots_core::backup::Backup;
use soulplots_core::blank::Levels;
use soulplots_core::expiry::Found;
use soulplots_core::flag::StateTable;
use soulplots_core::grid::{Plan, PlotId};
use soulplots_core::plot::Plot;
use soulplots_core::profile::Profile;
use soulplots_core::settings::{AreaSettings, Areas, Presets, Settings};
use soulplots_core::store::{Checked, Exchanged};
use soulplots_core::view::{AreaNo, View, WorkNo, WorldKey};
use soulplots_core::work::{Ordered, Tables, Work};

use crate::access::{self, Right, Spot};
use crate::file::Schematics;
use crate::pay::Bank;
use crate::setup::Draft;

/// What commands need of the server around them. The plugin implements it, and tests do.
pub trait Server: Send + Sync {
    /// Changes the plots in one step. An error changes nothing. The change counts at once and is
    /// saved soon. `edit` must not ask the server for anything. `by` is who wants it, which others
    /// are told.
    fn change(&self, by: &Changer, edit: Edit<'_>) -> Result<(), Message>;

    /// The plots as they are now, which can be ahead of [`Seen::view`].
    fn newest(&self) -> Arc<View>;

    /// Runs something off the tick with the newest state as soon as all changes up to now are on
    /// disk. For what must not begin before, such as work on the ground.
    fn saved(&self, then: Saved);

    /// Writes all changes up to now to the disk and answers whether they are there. If not, they are
    /// tried again. Only off the tick.
    fn save(&self) -> bool;

    /// The world with this id of its dimension.
    fn world(&self, id: &str) -> Option<WorldKey>;

    /// Where a player in the game is.
    fn position(&self, player: u128) -> Option<(WorldKey, BlockPos)>;

    /// Where exactly a player in the game stands and looks.
    fn stand(&self, player: u128) -> Option<Stand>;

    /// Whether a player in the game is hidden from the others.
    fn is_hidden(&self, player: u128) -> bool;

    /// Whether the server knows a player with this name. Asks nobody else.
    fn knows_name(&self, name: &str) -> bool;

    /// What is kept of a player in the game; `None` for all others and in the moment after they
    /// have come.
    fn profile(&self, player: u128) -> Option<Arc<Profile>>;

    /// Changes it; `false` if there is none. `change` must not ask the server for anything.
    fn change_profile(&self, player: u128, change: Change<'_>) -> bool;

    /// The same for any player. Touches files, so only off the tick; `None` if they cannot be
    /// read.
    fn any_profile(&self, player: u128) -> Option<Arc<Profile>>;

    /// Changes what is kept of any player; `false` if the file cannot be read. Only off the tick.
    fn change_any_profile(&self, player: u128, change: Change<'_>) -> bool;

    /// Who keeps the players' money; `None` if nobody does.
    fn bank(&self) -> Option<&dyn Bank>;

    /// The blocks inside the border of a world; `None` if it is not known.
    fn border(&self, world: WorldKey) -> Option<Plan>;

    /// When a player who is not in the game was seen last, in milliseconds since 1970.
    fn last_seen(&self, player: u128) -> Option<i64>;

    /// Whether a player in the game has a permission, whoever runs the command.
    fn may(&self, player: u128, node: &str) -> bool;

    /// Whether somebody has denied it on purpose, also when that cannot be told.
    fn is_denied(&self, player: u128, node: &str) -> bool;

    /// Lets the server know a permission no command has, right before it is asked for: operators
    /// have every one it does not know, whatever the settings say.
    fn know(&self, node: &str);

    /// The blocks of the server; `None` while they are not read.
    fn states(&self) -> Option<Arc<StateTable>>;

    /// The same with the biomes.
    fn tables(&self) -> Option<Tables>;

    /// The same, read now if they are not yet. Takes a moment, so only off the tick; `None` if they
    /// cannot be read.
    fn read_tables(&self) -> Option<Tables>;

    /// How many blocks would be lost if a merged plot was unlinked. Waits for the world, so only off
    /// the tick; `None` if that takes too long or the world is not loaded.
    fn lost_blocks(&self, spot: Spot) -> Option<u64>;

    /// The heights of the ground in an area; `None` if its settings cannot be used.
    fn levels(&self, area: AreaNo) -> Option<Levels>;

    /// The backups of a plot, the newest first, with those of whoever gave it up before. Touches files,
    /// so only off the tick. The error is for the log.
    fn backups(&self, area: &str, id: PlotId) -> Result<Vec<Backup>, String>;

    /// The files with schematics.
    fn schematics(&self) -> &dyn Schematics;

    /// Finds the parts of an area's world that exist, each as large as one of its files, and gives
    /// what `then` answers. Waits for the world, so only off the tick. A server on which nobody can
    /// wait answers nothing here and tells `to` later.
    fn regions(&self, area: AreaNo, to: Sender, then: InRegions) -> Result<Vec<Message>, Message>;

    /// Begins to remove the chunks no plot needs from the world of an area, and with `renews` to make
    /// the free ground beside plots anew. Answers how many parts of the world there are. Waits for the
    /// disk, so only off the tick.
    fn trim(&self, area: AreaNo, renews: bool, by: Option<u128>) -> Result<usize, Message>;

    /// Gives the world of an area the generator of the plugin in place of the one it has, and loads
    /// it. The chunks that exist stay. Waits for the server, so only off the tick.
    fn take_over(&self, area: AreaNo) -> Result<(), Message>;

    /// What is being trimmed now.
    fn trimming(&self) -> Option<Trimming>;

    /// Whether a work is running on the ground right now.
    fn is_running(&self, work: WorkNo) -> bool;

    /// Whether there is an item with this name.
    fn has_item(&self, name: &str) -> bool;

    /// The names of all music discs, without `minecraft:`.
    fn discs(&self) -> Vec<String>;

    /// What `/plot components` offers.
    fn presets(&self) -> Arc<Presets>;

    /// The settings of all areas in force.
    fn areas(&self) -> Arc<Areas>;

    /// A loaded world by its name or the id of its dimension.
    fn loaded_world(&self, name: &str) -> Option<LoadedWorld>;

    /// Whether the plugin itself makes new chunks. If not, the server can repeat plots and roads, but
    /// there are no roads in landscapes.
    fn makes_chunks(&self) -> bool;

    /// Whether the server repeats the ground of an area's world. New chunks stay as at first then.
    fn is_repeated(&self, area: &str) -> bool;

    /// Whether the generator of a loaded world can make its landscape again, apart from the world.
    fn has_landscape(&self, world: WorldKey) -> bool;

    /// Adds an area, which the settings name from then on, and makes its world if it has one of its
    /// own. Touches files and waits for the world, so only off the tick. After an error the area
    /// is not there, unless the error says otherwise.
    fn add_area(&self, name: &str, settings: &AreaSettings) -> Result<(), Message>;

    /// Shows or changes what a player has answered so far to be given an area; `false` if they are
    /// not in the game. `change` must not ask the server for anything.
    fn draft(&self, player: u128, change: &mut dyn FnMut(&mut Draft)) -> bool;

    /// What a player has selected with SoulEdit; `None` without it.
    fn selection(&self, player: u128) -> Option<Selection>;

    /// The plots nobody uses any more, as the last look has found them; `None` while plots do not
    /// expire.
    fn due(&self) -> Option<Arc<Found>>;

    /// What goes on in the background. Can wait for a file, so only off the tick.
    fn running(&self) -> Running;

    /// Lets a player act where work is running, or not any more. Answers which of them.
    fn toggle_unsafe(&self, player: u128) -> bool;

    /// Writes all plots into a readable file. Only off the tick, like the two below.
    fn export(&self) -> io::Result<String>;

    /// Writes a copy of the plots that stays.
    fn back_up(&self) -> io::Result<String>;

    /// Compares the file of the plots with what is known here.
    fn check(&self) -> io::Result<Checked>;

    /// Gives an area, and those beside it in its world, the plots that were put aside last because
    /// another world came under the name. What they have now is put aside. Touches files.
    fn take_back(&self, area: AreaNo) -> io::Result<Vec<Exchanged>>;

    /// The time in milliseconds since 1970.
    fn now_ms(&self) -> i64;

    /// The folder of the plugin.
    fn folder(&self) -> PathBuf;

    /// The folder with those of all plugins.
    fn plugins(&self) -> Option<PathBuf>;

    /// Whether the plugin may read the folder of another one. The WASM build needs a grant for each.
    fn may_read(&self, folder: &str) -> bool;

    /// Writes these lines into a file in the plugin's folder and answers how it is called. The error
    /// is for people. Touches files.
    fn write_report(&self, lines: &[Message]) -> Result<String, Message>;

    /// Reads settings, areas and, if it was damaged, the file with the plots again. Touches files,
    /// so only for work off the tick.
    fn reload(&self) -> Renewed;
}

/// The world whose chunks are being removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trimming {
    /// The full name of its area.
    pub area: Arc<str>,
    /// How many parts are done.
    pub done: usize,
    /// How many there are.
    pub all: usize,
}

/// A world of the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedWorld {
    /// Its number.
    pub key: WorldKey,
    /// Its name, as areas have it.
    pub name: String,
    /// The lowest and the highest layer with blocks.
    pub heights: [i32; 2],
}

/// What goes on in the background.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Running {
    /// The works that wait, run, have failed, and are done but not saved with their chunks yet.
    pub works: [usize; 4],
    /// Those that have failed, the oldest first.
    pub troubles: Vec<Trouble>,
    /// What the handlers that are awake are for.
    pub handlers: Vec<String>,
    /// Whether all changes are on the disk.
    pub is_saved: bool,
}

/// A work that has failed and is tried again after a pause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    /// The work.
    pub work: Arc<Work>,
    /// How many attempts have failed.
    pub tries: u32,
    /// Why the last one did.
    pub why: String,
    /// The time until the next one.
    pub next: Duration,
}

/// What came of reading everything again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Renewed {
    /// What is wrong with the settings; then the old ones stay in force.
    pub problems: Vec<Problem>,
    /// What waits for the next start, and settings the file has that are gone.
    pub waiting: Vec<Problem>,
    /// What is wrong with the file of the plots, if it had to be read again.
    pub plots: Vec<Problem>,
}

/// Changes what is kept of a player. Called at most once.
pub type Change<'a> = &'a mut dyn FnMut(&mut Profile);

/// A place in a world, and where one looks there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// The world.
    pub world: WorldKey,
    /// x, y and z of the feet.
    pub at: [f64; 3],
    /// The direction one looks, in degrees.
    pub yaw: f32,
    /// How far down one looks, in degrees.
    pub pitch: f32,
}

/// One step of a change, called once.
pub type Edit<'a> = &'a mut dyn FnMut(&mut View) -> Result<(), Message>;

/// What follows when the parts of a world are known; `None` if it is not loaded.
pub type InRegions = Box<dyn FnOnce(Option<Vec<Plan>>) -> Result<Message, Message> + Send>;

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
    /// Who acts here.
    pub by: Changer,
    /// What is changed instead of the plots, to see what would come of it.
    pub trial: Option<Arc<Trial>>,
    /// The order whose work begins here, if no other one is named.
    pub order: Option<Arc<Ordered>>,
    /// The payments for what is changed here. Their numbers get into the same state as the change, and
    /// so onto the disk together with it.
    pub paying: Arc<[u64]>,
}

/// Plots nobody else sees: a copy that commands can change without changing anything. Works begin in
/// it, too, and never run.
#[derive(Debug)]
pub struct Trial(Mutex<Arc<View>>);

impl Trial {
    /// Begins with this state.
    pub const fn new(view: Arc<View>) -> Self {
        Self(Mutex::new(view))
    }

    /// The state as it is by now.
    pub fn view(&self) -> Arc<View> {
        Arc::clone(&self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn change<R>(&self, edit: impl FnOnce(&mut View) -> Result<R, Message>) -> Result<R, Message> {
        let mut view = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = View::clone(&view);
        let result = edit(&mut next)?;
        *view = Arc::new(next);
        Ok(result)
    }
}

/// Somebody who changes plots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changer {
    /// Somebody who has typed something.
    Sender(Sender),
    /// Another plugin.
    Plugin(Arc<str>),
    /// SoulPlots by itself, such as when nobody has used a plot for long.
    Own,
}

impl Changer {
    /// The other plugin, if it is one.
    pub const fn plugin(&self) -> Option<&Arc<str>> {
        match self {
            Self::Plugin(plugin) => Some(plugin),
            Self::Sender(_) | Self::Own => None,
        }
    }
}

impl Seen {
    /// The plots, settings and server as they are for this one.
    pub fn new(
        view: Arc<View>,
        settings: Arc<Settings>,
        server: Arc<dyn Server>,
        by: Changer,
    ) -> Self {
        Self {
            view,
            settings,
            server,
            by,
            trial: None,
            order: None,
            paying: Arc::default(),
        }
    }

    /// Changes plots and gives what `edit` answers. It gets the newest state, which can be ahead of
    /// [`Self::view`], so whatever was checked before has to be checked again in it. An error
    /// changes nothing, whatever `edit` has done until then.
    pub fn change<R>(
        &self,
        edit: impl FnOnce(&mut View) -> Result<R, Message>,
    ) -> Result<R, Message> {
        if let Some(trial) = &self.trial {
            return trial.change(edit);
        }
        let mut edit = Some(edit);
        let mut result = None;
        self.server.change(&self.by, &mut |view| {
            if let Some(edit) = edit.take() {
                result = Some(edit(view)?);
                for &number in &*self.paying {
                    view.note_payment(number);
                }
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
