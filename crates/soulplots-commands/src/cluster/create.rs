//! `/plot cluster create`: makes a cluster of the plots between two ids.

use soulkit::arguments;
use soulkit::command::kind::Word;
use soulkit::command::{Outcome, Required};
use soulkit::message::Message;
use soulplots_core::grid::Limits;
use soulplots_core::view::{AreaNo, Cluster, View};

use super::found::refused;
use super::{owners, too_many};
use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, PLOT, SoulPlots, ask, look};

const NODE: &str = "soulplots.cluster";
const OTHER: &str = "soulplots.cluster.create.other";

arguments! {
    struct Input for SoulPlots {
        name: String = Required(Word),
        from: Spot = Required(OnePlot),
        to: Spot = Required(OnePlot),
    }
}

pub const COMMAND: Command = Command::new(
    &["cluster create", "clusters create"],
    "soulplots.cluster.create",
    |given, call| {
        let (input, player) = (Input::read(given)?, call.player()?);
        let (area, limits) = between(input.from, input.to)?;
        // Looks at each plot of the area.
        Ok(Outcome::later(move |caller: Asker<'_>| {
            let allowed = Allowed::new(caller, player, area);
            let new = Cluster::new(&input.name, player, limits);
            let make = |view: &mut View| {
                allowed.check(view)?;
                let area = view.area_mut(area).ok_or_else(access::no_area)?;
                access::is_open(area)?;
                let mut new = new.clone();
                for owner in owners(area, &limits) {
                    // Whoever has a plot there already may go on claiming beside it.
                    let is_new = new.invite(owner).map_err(|_| too_many())?;
                    if is_new && !allowed.takes_others {
                        return Err(others_inside(OTHER));
                    }
                }
                area.add_cluster(new.clone()).map_err(|why| refused(&why))?;
                Ok(new)
            };
            let seen = caller.own();
            let made = make(&mut (*seen.view).clone())?;
            let place = seen.view.area(area).ok_or_else(access::no_area)?;
            ask::about_cluster(caller, "cluster-create", place, &made, &[])?;
            seen.change(make)?;
            let line = Message::new("cluster.create.done").arg(look::value(&*input.name));
            let count = look::value(limits.count().to_string());
            Ok(look::done(line.arg(count)).into())
        }))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("cluster.create");

/// The area and the ends of what lies between two plots.
pub fn between(from: Spot, to: Spot) -> Result<(AreaNo, Limits), Message> {
    if from.area == to.area {
        Ok((from.area, Limits::between(from.id, to.id)))
    } else {
        Err(Message::new("cluster.two-areas"))
    }
}

/// Said if a cluster would take in plots of others.
pub fn others_inside(node: &str) -> Message {
    Message::join([
        Message::new("cluster.others-inside"),
        Message::text(" "),
        access::missing(node),
    ])
}

/// How many clusters somebody can have, and around what.
struct Allowed {
    player: u128,
    /// `None` without a limit.
    most: Option<usize>,
    /// The area whose clusters count; `None` for all.
    counts: Option<AreaNo>,
    takes_others: bool,
}

impl Allowed {
    fn new(caller: Asker<'_>, player: u128, area: AreaNo) -> Self {
        Self {
            player,
            most: access::limit(caller, NODE),
            counts: (!caller.own().settings.limit.global).then_some(area),
            takes_others: access::may(caller, OTHER),
        }
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        let areas = view.areas();
        let areas = areas.filter(|(number, _)| self.counts.is_none_or(|area| area == *number));
        let clusters = areas.flat_map(|(_, area)| area.clusters.iter());
        let has = clusters.filter(|own| own.owner == self.player).count();
        let Some(most) = self.most.filter(|most| has >= *most) else {
            return Ok(());
        };
        let why = if most == 0 {
            Message::new("cluster.no-number")
        } else {
            Message::new("cluster.too-many").arg(look::value(has))
        };
        let needed = access::missing(&format!("{NODE}.{}", has + 1));
        Err(Message::join([why, Message::text(" "), needed]))
    }
}
