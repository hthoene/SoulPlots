//! Works on the ground of plots, which take longer than a call.

use soulkit_api::orders::new_id;
use soulkit_api::sdk::{Ctx, Result as SdkResult, Uuid};
use soulkit_api::{Event, Fault, Function, Orders, Outcome, Taken, record, words};

use crate::SOULPLOTS;

words! {
    /// What to do with a plot.
    pub enum Deed {
        /// Puts the untouched ground back.
        Clear = "clear",
        /// Gives the plot up and puts the untouched ground back. Nobody gets money for it.
        Delete = "delete",
        /// Joins it with the plots of the same owners that lie `way`.
        Merge = "merge",
        /// Makes plots of its parts again, with the roads between them.
        Unlink = "unlink",
        /// Copies it to the plot `to`, which nobody owns. The copy gets the same owner.
        Copy = "copy",
        /// Brings it to the plot `to`, which nobody owns.
        Move = "move",
        /// Exchanges it with the plot `to`.
        Swap = "swap",
        /// Puts the `schematic` on it.
        Paste = "paste",
        /// Gives its `component` other `blocks`.
        Set = "set",
        /// Gives it another `biome`.
        Biome = "biome",
    }
}

words! {
    /// Where the plots are that a plot is joined with.
    pub enum Side {
        /// Towards lower z.
        North = "north",
        /// Towards higher x.
        East = "east",
        /// Towards higher z.
        South = "south",
        /// Towards lower x.
        West = "west",
        /// All around.
        All = "all",
    }
}

words! {
    /// A part of a plot.
    pub enum Component {
        /// Below the floor, without the bedrock.
        Main = "main",
        /// The floor.
        Floor = "floor",
        /// Everything above the floor.
        Air = "air",
        /// Everything but the bedrock.
        All = "all",
        /// The top of the wall.
        Border = "border",
        /// The wall without its top.
        Wall = "wall",
        /// The outermost blocks from the floor up, and the highest layer.
        Outline = "outline",
        /// One block of the floor.
        Middle = "middle",
    }
}

record! {
    /// Another plot.
    pub struct Goal {
        /// The name of its area. Missing: the same area.
        area: Option<String>,
        /// Its id.
        plot: String,
    }
}

impl From<&str> for Goal {
    /// A plot in the same area.
    fn from(plot: &str) -> Self {
        let plot = plot.to_owned();
        Self { area: None, plot }
    }
}

record! {
    /// A work on the ground of a plot. [`Work::clear`] and the others make one.
    #[non_exhaustive]
    pub struct Work {
        /// The id of the order: a random UUID the caller makes up. The same one again does nothing.
        id: Uuid,
        /// The name of the area.
        area: String,
        /// The id of the plot or of any part of it.
        plot: String,
        /// What to do.
        work: Deed,
        /// With `merge`: which plots to join it with.
        way: Option<Side>,
        /// With `copy`, `move` and `swap`: the other plot.
        to: Option<Goal>,
        /// With `paste`: the name of a file in the folder of schematics, as `/plot schematic paste`
        /// takes it.
        schematic: Option<String>,
        /// With `set`: which part.
        component: Option<Component>,
        /// With `set`: the blocks as players type them, `stone` or `50%stone,dirt`.
        blocks: Option<String>,
        /// With `biome`: the id of the biome, `minecraft:desert`.
        biome: Option<String>,
    }
}

impl Work {
    fn of(work: Deed, area: impl Into<String>, plot: impl Into<String>) -> Self {
        Self {
            id: new_id(),
            area: area.into(),
            plot: plot.into(),
            work,
            way: None,
            to: None,
            schematic: None,
            component: None,
            blocks: None,
            biome: None,
        }
    }

    /// Puts the untouched ground back.
    pub fn clear(area: impl Into<String>, plot: impl Into<String>) -> Self {
        Self::of(Deed::Clear, area, plot)
    }

    /// Gives a plot up and puts the untouched ground back.
    pub fn delete(area: impl Into<String>, plot: impl Into<String>) -> Self {
        Self::of(Deed::Delete, area, plot)
    }

    /// Joins a plot with those of the same owners beside it.
    pub fn merge(area: impl Into<String>, plot: impl Into<String>, side: Side) -> Self {
        let way = Some(side);
        let work = Self::of(Deed::Merge, area, plot);
        Self { way, ..work }
    }

    /// Makes plots of the parts of a merged one.
    pub fn unlink(area: impl Into<String>, plot: impl Into<String>) -> Self {
        Self::of(Deed::Unlink, area, plot)
    }

    /// Copies a plot to a free one.
    pub fn copy(area: impl Into<String>, plot: impl Into<String>, to: impl Into<Goal>) -> Self {
        let to = Some(to.into());
        let work = Self::of(Deed::Copy, area, plot);
        Self { to, ..work }
    }

    /// Brings a plot to a free one.
    pub fn relocate(area: impl Into<String>, plot: impl Into<String>, to: impl Into<Goal>) -> Self {
        let to = Some(to.into());
        let work = Self::of(Deed::Move, area, plot);
        Self { to, ..work }
    }

    /// Exchanges two plots.
    pub fn swap(area: impl Into<String>, plot: impl Into<String>, with: impl Into<Goal>) -> Self {
        let to = Some(with.into());
        let work = Self::of(Deed::Swap, area, plot);
        Self { to, ..work }
    }

    /// Puts a schematic on a plot.
    pub fn paste(
        area: impl Into<String>,
        plot: impl Into<String>,
        schematic: impl Into<String>,
    ) -> Self {
        let schematic = Some(schematic.into());
        let work = Self::of(Deed::Paste, area, plot);
        Self { schematic, ..work }
    }

    /// Gives a part of a plot other blocks, as players type them.
    pub fn set(
        area: impl Into<String>,
        plot: impl Into<String>,
        component: Component,
        blocks: impl Into<String>,
    ) -> Self {
        let work = Self::of(Deed::Set, area, plot);
        Self {
            component: Some(component),
            blocks: Some(blocks.into()),
            ..work
        }
    }

    /// Gives a plot another biome.
    pub fn biome(
        area: impl Into<String>,
        plot: impl Into<String>,
        biome: impl Into<String>,
    ) -> Self {
        let biome = Some(biome.into());
        let work = Self::of(Deed::Biome, area, plot);
        Self { biome, ..work }
    }

    /// Orders it and answers its id. `end` runs once, when it is over; for that [`WORKS`] has to
    /// listen. After an error it does not run.
    ///
    /// If the error [is unclear](Fault::is_unclear), start the same work again: it is not carried out
    /// twice. With [`Outcome::Lost`] SoulPlots was switched off, and the work goes on when it is back:
    /// [`progress`] tells of it by the id.
    pub fn start(
        &self,
        ctx: &Ctx<'_>,
        end: impl FnOnce(&Ctx<'_>, Outcome<Done>) -> SdkResult<()> + Send + 'static,
    ) -> Result<Uuid, Fault> {
        WORKS.start(ctx, &WORK, self.id, self.clone(), end)?;
        Ok(self.id)
    }
}

words! {
    /// How an order has ended.
    pub enum End {
        /// The ground is as it should be, and the plot is open again.
        Done = "done",
        /// It has come to nothing, as `text` says. The plot is as it was.
        Failed = "failed",
    }
}

record! {
    /// An order is over.
    #[non_exhaustive]
    pub struct Done {
        /// Its id.
        id: Uuid,
        /// The plugin that gave it.
        plugin: String,
        /// How it has ended.
        end: End,
        /// What went wrong, one sentence for a log.
        text: Option<String>,
        /// What it was about.
        work: Deed,
        /// The name of the area.
        area: String,
        /// The plot, the lowest id of a merged one.
        plot: String,
    }
}

impl Done {
    /// The end of the order `id` of `plugin`, a `work` on the plot with this area and id. `problem`:
    /// why it has come to nothing.
    pub fn new(
        (id, plugin): (Uuid, String),
        work: Deed,
        [area, plot]: [String; 2],
        problem: Option<String>,
    ) -> Self {
        Self {
            id,
            plugin,
            end: if problem.is_some() {
                End::Failed
            } else {
                End::Done
            },
            text: problem,
            work,
            area,
            plot,
        }
    }

    /// Whether everything is as it should be.
    pub fn is_done(&self) -> bool {
        self.end == End::Done
    }
}

words! {
    /// How far an order is.
    pub enum State {
        /// It has not begun, or not gone on since the server has started. Others may be before it.
        Waiting = "waiting",
        /// It is under way.
        Running = "running",
        /// It did not work, and is tried again until it does.
        Failing = "failing",
        /// It is over.
        Ended = "ended",
    }
}

record! {
    /// How far an order is.
    #[non_exhaustive]
    pub struct Progress {
        /// Whether it waits, runs, is failing or is over.
        state: State,
        /// With `failing`: what went wrong, one sentence for a log.
        text: Option<String>,
        /// With `failing`: when it is tried again, in milliseconds from now.
        next_ms: Option<u64>,
        /// Once it is over: how it ended, as the event says it.
        end: Option<Done>,
    }
}

impl Progress {
    /// An order that is in this state.
    pub const fn new(state: State) -> Self {
        Self {
            state,
            text: None,
            next_ms: None,
            end: None,
        }
    }

    /// One that has failed and is tried again.
    pub fn failing(text: String, next_ms: u64) -> Self {
        Self {
            text: Some(text),
            next_ms: Some(next_ms),
            ..Self::new(State::Failing)
        }
    }

    /// One that is over.
    pub fn ended(end: Done) -> Self {
        Self {
            end: Some(end),
            ..Self::new(State::Ended)
        }
    }
}

record! {
    /// Which order is meant.
    pub struct Order {
        /// Its id.
        id: Uuid,
    }
}

/// How far an order of this plugin is, also one from before the server was started anew.
pub fn progress(ctx: &Ctx<'_>, id: Uuid) -> Result<Progress, Fault> {
    SOULPLOTS.call(ctx, &PROGRESS, Order { id })
}

/// Orders a work; [`Work::start`] calls it.
pub const WORK: Function<Work, Taken<Done>> = Function::change(
    "plot.work",
    "Orders a work on the ground of a plot, with the same locks and backups as the command. Whom it \
     belongs to and what it is joined with counts at once, and the ground follows. Meanwhile the plot is \
     closed to players, and everything else that would change it is refused with `busy`. The event \
     `soulplots:done` tells the end. What cannot be done at all is refused at once, but for `paste`, \
     whose file is read after the answer. If the server stops or crashes, the work goes on after the \
     start.",
);

/// How far an order is; [`progress`] calls it.
pub const PROGRESS: Function<Order, Progress> = Function::restricted(
    // In two parts: the check of texts in SoulKit 0.5.1 would take it for the key of a text.
    concat!("work", ".get"),
    "How far an order of the calling plugin is, or how it ended. The last 1,024 that are over are \
     remembered for each plugin, also when the server is started anew. `not-found` for all others.",
);

/// An order is over.
pub const DONE: Event<Done> = Event::new(
    "soulplots:done",
    "An order of a plugin is over, and that is on the disk: it is told once, and the same id begins \
     nothing any more. After a crash the plot can be in work again for a moment, for chunks the world had \
     not saved. Works of players do not appear here; `soulplots:ground` tells of all works.",
);

/// The orders of this plugin. `WORKS.listen(load)?` in `load` hears their ends.
pub static WORKS: Orders<Done> = Orders::new(&SOULPLOTS, DONE, |done| done.id);
