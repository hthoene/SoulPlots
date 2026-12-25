//! The types of arguments only SoulPlots has.

use soulkit::command::kind::Kind;
use soulkit::command::{Caller, Fault, Offers};
use soulkit::message::Message;
use soulplots_core::grid::PlotId;
use soulplots_core::view::{AreaNo, View};

use crate::access::{self, Spot};
use crate::{Asker, SoulPlots, look};
use soulkit::command::caller::Sender;

/// How many of one's own plots, or blocks, are suggested.
const OFFERED: usize = 50;

/// A plot by its id, with the name of its area in front if it is not the one the sender is in:
/// `3;-2`, `plotworld;3;-2`.
#[derive(Clone, Copy, Debug)]
pub struct OnePlot;

/// The parts of a text that looks like a plot.
fn parts(text: &str) -> Option<(Option<&str>, PlotId)> {
    if let Some(id) = PlotId::parse(text) {
        return Some((None, id));
    }
    let (rest, z) = text.rsplit_once(';')?;
    let (area, x) = rest.rsplit_once(';')?;
    let id = PlotId::parse(&format!("{x};{z}"))?;
    Some((Some(area), id))
}

/// Where a plot goes to. Without the name of an area it is in that of the plot itself.
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    area: Option<AreaNo>,
    id: PlotId,
}

impl Goal {
    /// The plot there, for one that comes from here.
    pub fn spot(self, caller: Asker<'_>, from: Spot) -> Result<Spot, Message> {
        let (area, id) = (self.area.unwrap_or(from.area), self.id);
        has(&caller.own().view, area, id)?;
        access::spot(caller, Some(Spot { area, id }))
    }
}

/// A [`Goal`], written like [`OnePlot`].
#[derive(Clone, Copy, Debug)]
pub struct OneGoal;

impl Kind<SoulPlots> for OneGoal {
    type Value = Goal;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulPlots>) -> Result<Goal, Fault> {
        let wrong = |what| Fault::all(text, what);
        let (name, id) = parts(text).ok_or_else(|| wrong(Message::new("access.not-plot")))?;
        let find = |name| {
            let found = access::find_area(&caller.own().view, name);
            found.ok_or_else(|| wrong(no_such_area(name)))
        };
        let area = name.map(find).transpose()?;
        Ok(Goal { area, id })
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        OnePlot.suggest(caller, offers);
    }

    fn explain(&self) -> Message {
        OnePlot.explain()
    }
}

/// An error if an id lies outside of the limits of its area.
fn has(view: &View, area: AreaNo, id: PlotId) -> Result<(), Message> {
    // Of a merged plot, too, each id is within them.
    let found = view.area(area);
    if found.is_some_and(|found| found.plots.grid().limits().has(id)) {
        return Ok(());
    }
    Err(Message::new("access.no-such-plot").arg(look::value(id.to_string())))
}

impl OnePlot {
    /// Whether a text has the form of an id, whatever there is.
    pub fn is_one(text: &str) -> bool {
        parts(text).is_some()
    }
}

impl Kind<SoulPlots> for OnePlot {
    type Value = Spot;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulPlots>) -> Result<Spot, Fault> {
        let wrong = |what| Fault::all(text, what);
        let (name, id) = parts(text).ok_or_else(|| wrong(Message::new("access.not-plot")))?;
        let view = &caller.own().view;
        let area = match name {
            Some(name) => access::find_area(view, name).ok_or_else(|| wrong(no_such_area(name))),
            None => access::area_here(caller)
                .ok_or_else(|| wrong(Message::new("access.which-area").arg(area_names(caller)))),
        }?;
        has(view, area, id).map_err(wrong)?;
        Ok(Spot { area, id })
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let Sender::Player(player) = caller.sender() else {
            return;
        };
        let view = &caller.own().view;
        for (area, plot) in view.plots_of(player).take(OFFERED) {
            let id = plot.id();
            offers.add(&look::typed(view, Spot { area, id }));
        }
    }

    fn explain(&self) -> Message {
        Message::new("access.kind.plot")
    }

    fn fits(&self, text: &str, _: &dyn Caller<SoulPlots>) -> bool {
        Self::is_one(text)
    }
}

/// An area by its name, or that of its world.
#[derive(Clone, Copy, Debug)]
pub struct OneArea;

impl Kind<SoulPlots> for OneArea {
    type Value = AreaNo;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulPlots>) -> Result<AreaNo, Fault> {
        let area = access::find_area(&caller.own().view, text);
        area.ok_or_else(|| Fault::all(text, no_such_area(text)))
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        for (_, area) in caller.own().view.areas() {
            offers.add(&area.name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("access.kind.area")
    }
}

fn no_such_area(name: &str) -> Message {
    Message::new("access.no-such-area").arg(look::value(name))
}

/// The names of all areas for a message.
pub fn area_names(caller: &dyn Caller<SoulPlots>) -> Message {
    let areas = caller.own().view.areas();
    let names: Vec<_> = areas.map(|(_, area)| Message::text(&*area.name)).collect();
    if names.is_empty() {
        return Message::new("access.none");
    }
    Message::listed(names)
}

/// The blocks and tags that begin like the last entry of the list; tags have
/// `before_tag` in front of them.
pub fn offer_blocks(caller: Asker<'_>, offers: &mut Offers<'_>, before_tag: &str) {
    let Some(states) = caller.own().server.states() else {
        return;
    };
    let start = offers.typed.rfind(',').map_or(0, |comma| comma + 1);
    let typed = offers.typed.get(start..).unwrap_or_default();
    let typed = typed.to_ascii_lowercase();
    offers.from(start);
    let short = |name: &str| name.strip_prefix("minecraft:").unwrap_or(name).to_owned();
    let names = states.blocks().iter().map(|block| short(block.name()));
    let tags = states
        .tags()
        .map(|tag| format!("{before_tag}{}", short(tag)));
    let fitting = names.chain(tags).filter(|name| name.starts_with(&typed));
    fitting.take(OFFERED).for_each(|name| offers.add(&name));
}

/// Which of several plots, the oldest being the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// This one, from 1 on.
    Number(usize),
    /// The newest one.
    Last,
}

impl Which {
    /// Its place in a list that is not empty; `None` if it ends before.
    pub fn of<T>(self, list: &[T]) -> Option<&T> {
        match self {
            Self::Number(number) => list.get(number.checked_sub(1)?),
            Self::Last => list.last(),
        }
    }

    fn read(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "last" | "n" | "-1" => Some(Self::Last),
            number => {
                let number = number.parse().ok().filter(|&number| number > 0)?;
                Some(Self::Number(number))
            }
        }
    }
}

/// The type of [`Which`].
#[derive(Clone, Copy, Debug)]
pub struct OneOfSeveral;

impl Kind<SoulPlots> for OneOfSeveral {
    type Value = Which;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<Which, Fault> {
        Which::read(text).ok_or_else(|| Fault::all(text, Message::new("find.not-number")))
    }

    fn suggest(&self, _: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        offers.add("1");
        offers.add("last");
    }

    fn explain(&self) -> Message {
        Message::new("find.kind.number")
    }
}
