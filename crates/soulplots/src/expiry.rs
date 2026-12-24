//! Looks for plots nobody uses any more, in the background and a little at a time: a round asks the
//! server for each owner once, judges all plots, and deletes one after the other what goes by
//! itself. While nothing can expire there is not even a task.
//!
//! What counts as expired says [`soulplots_core::expiry`]. A plot is deleted like by a command: the
//! change is written down first, and the ground follows as a work.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use soulkit::command::players::KnownPlayer;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::{Ctx, OfflinePlayer, Owner, Uuid, error, scheduler};
use soulkit_server::who;
use soulplots_core::expiry::{Due, Found, Known, Owners, Reason, Rules, of_banned};
use soulplots_core::grid::PlotId;
use soulplots_core::store::Closed;
use soulplots_core::view::{AreaNo, View};

use crate::areas::Areas;
use crate::files::now_ms;
use crate::rights::Rights;
use crate::works::Works;

/// Ticks between two steps of a round.
const STEP: u64 = 20;
/// So many owners are asked for in one step; each is a small file.
const OWNERS: usize = 50;
/// Ticks until the next look while plots are being changed: they go first.
const BUSY: u64 = 100;
/// Ticks after the start, when a server has other things to do.
const START: u64 = 600;
/// How long the last round counts.
const ROUND: Duration = Duration::from_secs(3600);
/// Ticks between two looks at who is banned: nobody tells us.
const BANS: u64 = 1200;

/// See the module. Copies share it.
#[derive(Clone)]
pub struct Expiry(Arc<Inner>);

struct Inner {
    areas: Areas,
    rights: Rights,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// What holds; `None` before the first [`Expiry::follow`].
    rules: Option<Arc<Rules>>,
    /// Whether plots of banned players are due.
    has_bans: bool,
    /// Counts the changes of these, so that steps from before end.
    turn: u32,
    /// The owners still to be asked for in this round, and what is known of the others.
    left: Vec<u128>,
    known: Owners,
    is_running: bool,
    /// Whether the console knows that the server does not say who is banned.
    has_no_list: bool,
    /// What goes by itself, the oldest first.
    going: VecDeque<Due>,
    next_round: Option<Instant>,
    expired: Found,
    banned: Vec<Due>,
    /// Both together, for whoever asks.
    all: Arc<Expired>,
    /// How many unsure plots the console knows of.
    told: usize,
}

/// The plots nobody uses any more.
#[derive(Debug, Default)]
pub struct Expired {
    pub found: Arc<Found>,
    by_plot: HashMap<(AreaNo, PlotId), Reason>,
}

impl fmt::Debug for Expiry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Expiry").finish_non_exhaustive()
    }
}

impl State {
    fn is_on(&self) -> bool {
        self.has_bans || self.rules.as_ref().is_some_and(|rules| rules.is_any())
    }

    fn show(&mut self) {
        let mut found = self.expired.clone();
        let is_new = |due: &&Due| {
            let mut others = self.expired.due.iter();
            !others.any(|other| (other.area, other.id) == (due.area, due.id))
        };
        found.due.extend(self.banned.iter().filter(is_new).cloned());
        let by_plot = found.due.iter().map(|due| ((due.area, due.id), due.reason));
        self.all = Arc::new(Expired {
            by_plot: by_plot.collect(),
            found: Arc::new(found),
        });
    }
}

impl Expiry {
    /// Nothing expires before the first [`Self::follow`].
    pub fn new(areas: Areas, rights: Rights) -> Self {
        Self(Arc::new(Inner {
            areas,
            rights,
            state: Mutex::default(),
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The settings in force are these from now on. Something that has changed begins anew.
    pub fn follow(&self) {
        let settings = self.0.areas.files().settings();
        let rules = Arc::new(Rules::of(&settings));
        let has_bans = settings.enabled_components.ban_deleter;
        let mut state = self.state();
        let is_first = state.rules.is_none();
        if state.rules.as_ref() == Some(&rules) && state.has_bans == has_bans {
            return;
        }
        let turn = state.turn.wrapping_add(1);
        *state = State {
            turn,
            rules: Some(rules),
            has_bans,
            ..State::default()
        };
        let is_on = state.is_on();
        drop(state);
        if is_on {
            self.go_on(turn, if is_first { START } else { STEP });
        }
    }

    /// The plots nobody uses any more; `None` while none can expire.
    pub fn expired(&self) -> Option<Arc<Expired>> {
        let state = self.state();
        state.is_on().then(|| Arc::clone(&state.all))
    }

    /// Why this plot is due, if it still is. Quick if none is.
    pub fn reason(&self, view: &View, area: AreaNo, id: PlotId) -> Option<Reason> {
        let all = Arc::clone(&self.state().all);
        let reason = *all.by_plot.get(&(area, id))?;
        let place = view.area(area)?;
        let plot = place.plots.get(place.plots.at(id)?)?;
        let is_online = |owner| self.0.rights.kept.players.is_online(owner);
        let can_go = soulplots_core::expiry::can_go(place, plot, now_ms());
        (can_go && !plot.owners().any(is_online)).then_some(reason)
    }

    /// A player is here: nothing of theirs is due any more.
    pub fn came(&self, player: u128) {
        let mut state = self.state();
        if !state.is_on() {
            return;
        }
        if state.is_running {
            state.known.insert(player, Known::Online);
        }
        if state.expired.due.is_empty() {
            return;
        }
        let view = self.0.areas.get();
        let is_theirs = |due: &Due| {
            let plots = view.area(due.area).map(|area| &area.plots);
            let plot = plots.and_then(|plots| plots.get(plots.at(due.id)?));
            plot.is_some_and(|plot| plot.is_owner(player))
        };
        let before = state.expired.due.len();
        state.expired.due.retain(|due| !is_theirs(due));
        if state.expired.due.len() < before {
            state.show();
        }
    }

    fn go_on(&self, turn: u32, ticks: u64) {
        let this = self.clone();
        let step = move |_: &Ctx<'_>| {
            if let Some(ticks) = this.step(turn) {
                this.go_on(turn, ticks);
            }
            Ok(())
        };
        if let Err(error) = scheduler::run_on(Owner::Background, ticks, step) {
            // Only while the plugin ends.
            error!("plots do not expire any more until the next start: {error}");
        }
    }

    /// One step, off the tick. Answers in how many ticks the next one follows; `None`: something
    /// else holds now, and that has steps of its own.
    fn step(&self, turn: u32) -> Option<u64> {
        let (rules, has_bans, is_running) = {
            let state = self.state();
            if state.turn != turn {
                return None;
            }
            (state.rules.clone()?, state.has_bans, state.is_running)
        };
        if self.0.areas.works().is_some_and(Works::is_busy) {
            return Some(BUSY);
        }
        if is_running {
            self.ask(turn, &rules);
            return Some(STEP);
        }
        let next = {
            let mut state = self.state();
            state.going.pop_front()
        };
        if let Some(due) = next {
            self.delete(&due, &rules);
            return Some(STEP);
        }
        if has_bans {
            self.look_at_bans(turn);
        }
        let mut state = self.state();
        if state.turn != turn {
            return None;
        }
        let left = state.next_round.map_or(Duration::ZERO, |next| {
            next.saturating_duration_since(Instant::now())
        });
        if rules.is_any() && left.is_zero() {
            state.known.clear();
            state.left = rules.owners(&self.0.areas.get());
            state.is_running = true;
            return Some(STEP);
        }
        let wait = if rules.is_any() {
            left.as_secs().saturating_mul(20).max(STEP)
        } else {
            u64::MAX
        };
        Some(if has_bans { wait.min(BANS) } else { wait })
    }

    /// Asks for some owners, and judges the plots when all are known.
    fn ask(&self, turn: u32, rules: &Rules) {
        let some = {
            let mut state = self.state();
            let from = state.left.len().saturating_sub(OWNERS);
            state.left.split_off(from)
        };
        let known: Vec<_> = some
            .into_iter()
            .map(|owner| (owner, self.known(owner)))
            .collect();
        let mut state = self.state();
        if state.turn != turn {
            return;
        }
        for (owner, known) in known {
            // Who has come meanwhile is online, whatever the file said.
            state.known.entry(owner).or_insert(known);
        }
        if !state.left.is_empty() {
            return;
        }
        let mut owners = std::mem::take(&mut state.known);
        for player in self.0.rights.kept.players.all() {
            owners.insert(player, Known::Online);
        }
        state.is_running = false;
        state.next_round = Some(Instant::now() + ROUND);
        drop(state);
        let found = rules.find(&self.0.areas.get(), &owners, now_ms());
        let mut state = self.state();
        if state.turn != turn {
            return;
        }
        let goes = found.due.iter().filter(|due| !due.asks).cloned();
        state.going = goes.collect();
        let unsure = found.unsure;
        let is_news = state.told != unsure;
        state.told = unsure;
        state.expired = found;
        state.show();
        drop(state);
        if is_news && unsure > 0 {
            let what = Message::new("admin.expiry.unsure").arg(unsure.to_string());
            self.0.areas.files().say(what.tone(Tone::Quiet));
        }
    }

    /// What the server knows of an owner. Reads a file.
    fn known(&self, player: u128) -> Known {
        if self.0.rights.kept.players.is_online(player) {
            return Known::Online;
        }
        match OfflinePlayer::of(Uuid::from_u128(player)).play_times() {
            Ok(Some(times)) => Known::Gone {
                first_ms: times.first_played,
                last_ms: times.last_seen.max(times.last_login).max(times.last_played),
            },
            Ok(None) if who::name(player).is_none() => Known::Nobody,
            Ok(None) | Err(_) => Known::Unsure,
        }
    }

    /// Deletes a plot after everything was looked at once more.
    fn delete(&self, due: &Due, rules: &Rules) {
        let view = self.0.areas.get();
        let plots = view.area(due.area).map(|area| &area.plots);
        let Some(plot) = plots.and_then(|plots| plots.get(plots.at(due.id)?)) else {
            return;
        };
        let owners: Owners = plot
            .owners()
            .map(|owner| (owner, self.known(owner)))
            .collect();
        let now = now_ms();
        let players = &self.0.rights.kept.players;
        let has_backup = self.0.areas.files().settings().backup.automatic_backups;
        let deleted = self.0.areas.change(|view| {
            let is_back = owners.keys().any(|owner| players.is_online(*owner));
            let Some(plot) = rules.still(view, due, &owners, now).filter(|_| !is_back) else {
                return Ok::<_, Closed>(false);
            };
            // Busy since a moment ago: the next round finds it again.
            let work = view.delete(due.area, plot, None).map_err(|_| Closed)?;
            if has_backup {
                view.keep_backup(work);
            }
            Ok(true)
        });
        if deleted != Ok(true) {
            return;
        }
        {
            let mut state = self.state();
            let is_it = |one: &Due| (one.area, one.id) == (due.area, due.id);
            state.expired.due.retain(|one| !is_it(one));
            state.show();
        }
        let area = view.area(due.area).map(|area| area.name.to_string());
        let names = owners.keys().map(|&id| {
            let name = who::name(id);
            KnownPlayer { id, name }.shown()
        });
        let mut all = Vec::new();
        for name in names {
            if !all.is_empty() {
                all.push(Message::text(", "));
            }
            all.push(name);
        }
        let what = Message::new("admin.expiry.deleted")
            .arg(format!("{};{}", area.unwrap_or_default(), due.id))
            .arg(Message::join(all));
        self.0.areas.files().say(what);
    }

    fn look_at_bans(&self, turn: u32) {
        let banned = match OfflinePlayer::banned() {
            Ok(banned) => banned,
            Err(error) => {
                if !std::mem::replace(&mut self.state().has_no_list, true) {
                    error!("the server does not say who is banned: {error}");
                }
                return;
            }
        };
        let banned: BTreeSet<u128> = banned.iter().map(|one| one.uuid.to_u128()).collect();
        let due = of_banned(&self.0.areas.get(), &banned, now_ms());
        let mut state = self.state();
        if state.turn == turn && state.banned != due {
            state.banned = due;
            state.show();
        }
    }
}
