//! Works that other plugins order. Which orders there are and how they have ended stands with the
//! plots, so a crash changes nothing about it. Here is only what a file cannot hold.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulkit::command::Caller as _;
use soulkit_api::{Fault, Reason, Refused, Taken, Wrong};
use soulkit_server::api::Tell;
use soulkit_server::sdk::{Ctx, Uuid, error};
use soulplots_api::{self as api, Deed};
use soulplots_commands::access::Spot;
use soulplots_commands::foreign::{self, By, Reply, Standing, Way, standing};
use soulplots_core::grid::{PlotId, Side};
use soulplots_core::plot::Plot;
use soulplots_core::schematic::Name;
use soulplots_core::view::View;
use soulplots_core::work::{Component, Ended, Ordered};

use super::caller::Call;
use super::change::spot;
use crate::files::Files;
use crate::plugin::SoulPlots;
use crate::works::Progress;

/// What is known of orders besides what stands with the plots. Copies share it.
#[derive(Clone, Debug)]
pub struct Orders {
    done: Tell<api::Done>,
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    /// Those whose files are being read, so that their works have not begun yet.
    beginning: Vec<Arc<Ordered>>,
    /// Those that are over. Nobody hears of it before it is on the disk, or a crash could undo it.
    unsaved: Vec<Arc<Ended>>,
}

impl Default for Orders {
    fn default() -> Self {
        Self {
            done: Tell::new(api::DONE),
            state: Arc::default(),
        }
    }
}

impl Orders {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells that an order is over, as soon as that is on the disk.
    pub fn ended(&self, files: &Files, ended: Option<Arc<Ended>>) {
        let Some(ended) = ended else { return };
        self.state().unsaved.push(Arc::clone(&ended));
        let this = self.clone();
        files.saved(Box::new(move |_| {
            let mut state = this.state();
            let mut unsaved = state.unsaved.iter();
            let at = unsaved.position(|one| Arc::ptr_eq(one, &ended));
            if let Some(at) = at {
                state.unsaved.remove(at);
                drop(state);
                this.done.add(done(&ended));
            }
        }));
    }

    /// Tells what has not been told. In `disable`, when everything is on the disk.
    pub fn finish(&self, ctx: &Ctx<'_>) {
        let State { unsaved, .. } = std::mem::take(&mut *self.state());
        for ended in unsaved {
            self.done.add(done(&ended));
        }
        self.done.finish(ctx);
    }

    /// What a call is answered that gives an order again.
    fn known(&self, view: &View, order: &Ordered) -> Option<Taken<api::Done>> {
        let end = match standing(view, order) {
            Some(Standing::Ended(ended)) => Some(done(&ended)),
            Some(Standing::Open(_)) => None,
            None if self.is_beginning(order) => None,
            None => return None,
        };
        Some(Taken { end })
    }

    fn is_beginning(&self, order: &Ordered) -> bool {
        self.state().beginning.iter().any(|one| **one == *order)
    }

    /// Notes an order whose file is read first. Answers whether it is new.
    fn begin(&self, order: &Arc<Ordered>) -> bool {
        let mut state = self.state();
        let is_new = !state.beginning.contains(order);
        if is_new {
            state.beginning.push(Arc::clone(order));
        }
        is_new
    }

    /// Its work has begun or never will.
    fn begun(&self, order: &Ordered) {
        self.state().beginning.retain(|one| **one != *order);
    }

    pub(super) fn open(&self, view: &View, plugin: &str) -> usize {
        let state = self.state();
        let beginning = state.beginning.iter();
        beginning.filter(|one| *one.plugin == *plugin).count() + view.works().open_orders(plugin)
    }
}

/// Takes an order. `most` of a plugin can be open.
pub fn work(
    call: &Call<'_>,
    orders: &Orders,
    most: usize,
    asked: api::Work,
) -> Result<Taken<api::Done>, Fault> {
    let by = &call.around.by;
    let order = Arc::new(Ordered {
        id: asked.id.to_u128(),
        plugin: by.as_ref().into(),
    });
    let view = call.own().server.newest();
    // First of all: a repeated call gets its answer even if the work were refused now.
    if let Some(known) = orders.known(&view, &order) {
        return Ok(known);
    }
    let spot = spot(call, &asked.area, &asked.plot)?;
    let word = asked.work.word().to_owned();
    let deed = deed(call, asked)?;
    let open = orders.open(&view, by);
    if open >= most {
        let text = format!("{open} orders are open, at most {most} may be");
        let most = u64::try_from(most).unwrap_or(u64::MAX);
        return Err(Refused::new(Reason::Limit, text).with("limit", most).into());
    }
    let reads_file = matches!(deed, foreign::Deed::Paste(_));
    if reads_file && !orders.begin(&order) {
        return Ok(Taken { end: None });
    }
    let from = By {
        plugin: Arc::clone(by),
        player: None,
    };
    let rest = match foreign::work(call, &from, order.id, spot, deed) {
        Ok(Reply::Now(begun)) => {
            orders.begun(&order);
            call.bring_away(begun.trips);
            let end = begun.ended.map(|ended| done(&ended));
            return Ok(Taken { end });
        }
        Ok(Reply::Later(rest)) => rest,
        Err(refusal) => {
            orders.begun(&order);
            return Err(call.refused(&refusal).into());
        }
    };
    let ended = Ended {
        order: Arc::clone(&order),
        work: word.into(),
        area: view
            .area(spot.area)
            .map(|area| Arc::clone(&area.name))
            .unwrap_or_default(),
        plot: base(&view, spot),
        problem: None,
    };
    let (this, again) = (orders.clone(), Arc::clone(&order));
    let going = call.around.clone().go_on_with(rest, move |call, begun| {
        if let Err(refused) = begun {
            let problem = Some(refused.text.into());
            let ended = Ended { problem, ..ended };
            match call.own().change(|view| Ok(view.refuse_order(ended))) {
                Ok(ended) => this.ended(call.around.files(), ended),
                Err(why) => error!("the end of an order is lost: {}", call.text(&why)),
            }
        }
        // Not before, so that it is known all the time.
        this.begun(&order);
    });
    if let Err(error) = going {
        orders.begun(&again);
        return Err(error.into());
    }
    Ok(Taken { end: None })
}

/// How far an order of the plugin `by` is.
pub fn progress(plugin: &SoulPlots, by: &str, id: Uuid) -> Result<api::Progress, Fault> {
    let order = Ordered {
        id: id.to_u128(),
        plugin: by.into(),
    };
    let work = match standing(&plugin.areas.get(), &order) {
        Some(Standing::Ended(ended)) => return Ok(api::Progress::ended(done(&ended))),
        Some(Standing::Open(work)) => work,
        None if plugin.orders.is_beginning(&order) => {
            return Ok(api::Progress::new(api::State::Waiting));
        }
        None => return Err(Refused::not_found("order").into()),
    };
    Ok(match plugin.works.progress(work) {
        Progress::Waiting => api::Progress::new(api::State::Waiting),
        Progress::Running => api::Progress::new(api::State::Running),
        Progress::Failing { why, next } => {
            let next = u64::try_from(next.as_millis()).unwrap_or(u64::MAX);
            api::Progress::failing(why, next)
        }
    })
}

/// The lowest id of a plot.
pub(super) fn base(view: &View, spot: Spot) -> PlotId {
    let plots = view.area(spot.area).map(|area| &area.plots);
    let plot = plots.and_then(|plots| plots.get(plots.at(spot.id)?));
    plot.map_or(spot.id, Plot::id)
}

/// The end of an order for the plugin that gave it.
fn done(ended: &Ended) -> api::Done {
    let Ordered { id, plugin } = &*ended.order;
    api::Done::new(
        (Uuid::from_u128(*id), plugin.to_string()),
        Deed::from(&*ended.work),
        [ended.area.to_string(), ended.plot.to_string()],
        ended.problem.as_deref().map(str::to_owned),
    )
}

/// What is to be done, with what it needs.
fn deed(call: &Call<'_>, asked: api::Work) -> Result<foreign::Deed, Fault> {
    let to = asked.to;
    let goal = || {
        let to = to.ok_or_else(|| missing("to"))?;
        let area = match to.area {
            Some(area) => area,
            None => asked.area,
        };
        self::spot(call, &area, &to.plot)
    };
    Ok(match asked.work {
        Deed::Clear => foreign::Deed::Clear,
        Deed::Delete => foreign::Deed::Delete,
        Deed::Merge => foreign::Deed::Merge(match asked.way.ok_or_else(|| missing("way"))? {
            api::Side::North => Way::To(Side::North),
            api::Side::East => Way::To(Side::East),
            api::Side::South => Way::To(Side::South),
            api::Side::West => Way::To(Side::West),
            api::Side::All => Way::All,
            _ => return Err(unknown("way")),
        }),
        Deed::Unlink => foreign::Deed::Unlink,
        Deed::Copy => foreign::Deed::Copy(goal()?),
        Deed::Move => foreign::Deed::Move(goal()?),
        Deed::Swap => foreign::Deed::Swap(goal()?),
        Deed::Paste => {
            let name = asked.schematic.ok_or_else(|| missing("schematic"))?;
            let name = Name::parse(&name).map_err(|_| {
                let what = format!("{name} is no name of a schematic");
                Fault::from(Wrong::new(what).within("schematic"))
            })?;
            foreign::Deed::Paste(name)
        }
        Deed::Set => {
            let component = asked.component.ok_or_else(|| missing("component"))?;
            let component = Component::named(component.word());
            foreign::Deed::Set(
                component.ok_or_else(|| unknown("component"))?,
                asked.blocks.ok_or_else(|| missing("blocks"))?,
            )
        }
        Deed::Biome => foreign::Deed::Biome(asked.biome.ok_or_else(|| missing("biome"))?),
        _ => return Err(unknown("work")),
    })
}

fn missing(field: &'static str) -> Fault {
    Wrong::new("this work needs it").within(field).into()
}

fn unknown(field: &'static str) -> Fault {
    Wrong::new("nobody knows this word").within(field).into()
}
