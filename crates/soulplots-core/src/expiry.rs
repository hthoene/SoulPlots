//! Which plots expire. Whoever is in doubt keeps their plot: an owner of whom the server does not
//! know when they were there last never counts as away.
//!
//! The plugin asks the server for the owners in small steps, off the tick, and then everything is
//! judged at once with [`Rules::find`]. Right before a plot is deleted, its owners are asked for
//! again and [`Rules::still`] judges it once more.
//!
//! Where a rule spares plots with much work in them, [`Rules::find`] first names the plots that have to be
//! measured, and is asked again when they are.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::analysis::Values;
use crate::flag::{self, Value};
use crate::grid::PlotId;
use crate::plot::Plot;
use crate::set::PlotNo;
use crate::settings::{Expiry, Settings};
use crate::view::{Area, AreaNo, View};

const DAY_MS: i64 = 86_400_000;

/// What the server knows of an owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    /// Is in the game.
    Online,
    /// Was there; times in milliseconds since 1970, 0 if the server does not know one.
    Gone {
        /// When they came for the first time.
        first_ms: i64,
        /// When they were seen last.
        last_ms: i64,
    },
    /// There is no data of them and not even a name.
    Nobody,
    /// Their data is lost or cannot be read.
    Unsure,
}

/// What is known of all owners who matter. Whoever is missing here is not away.
pub type Owners = HashMap<u128, Known>;

/// Why a plot is given back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// All of its owners have been away long enough.
    Away,
    /// All of them are banned.
    Banned,
}

/// A plot that nobody uses any more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    /// Its area.
    pub area: AreaNo,
    /// Its base id.
    pub id: PlotId,
    /// Why.
    pub reason: Reason,
    /// Whether staff decide about it. If not, it goes by itself.
    pub asks: bool,
}

/// What a look at all plots has found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The plots that are due, area by area, the oldest first.
    pub due: Vec<Due>,
    /// How many would be if the server knew when their owners were there last.
    pub unsure: usize,
    /// Plots that are due if there is little enough work in them, which nobody has measured yet.
    pub unmeasured: Vec<(AreaNo, PlotId)>,
}

/// What was measured of a plot; `None` if nothing was yet.
pub type Measures<'a> = &'a dyn Fn(AreaNo, PlotId) -> Option<Values>;

/// When plots expire, as the settings say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules {
    tasks: Vec<Expiry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Away {
    Yes,
    No,
    Unsure,
}

impl Rules {
    /// What holds with these settings.
    pub fn of(settings: &Settings) -> Self {
        let components = &settings.enabled_components;
        let mut tasks = Vec::new();
        if components.plot_expiry {
            let own = settings.auto_clear.iter();
            tasks.extend(own.map(|(_, task)| task.clone()));
            if tasks.is_empty() {
                tasks.push(settings.auto_clear_defaults.clone());
            }
        }
        Self { tasks }
    }

    /// Whether any plot can expire.
    pub const fn is_any(&self) -> bool {
        !self.tasks.is_empty()
    }

    /// Whether any of them asks how much work is in a plot.
    pub fn measure(&self) -> bool {
        self.tasks.iter().any(|task| task.threshold >= 0)
    }

    /// The owners the server has to be asked for, each once.
    pub fn owners(&self, view: &View) -> Vec<u128> {
        let areas = view.loaded().filter(|(_, area)| {
            let mut tasks = self.tasks.iter();
            area.is_open && tasks.any(|task| holds_in(task, area))
        });
        let plots = areas.flat_map(|(_, area)| area.plots.iter());
        let plots = plots.filter(|(_, plot)| !plot.is_of_server());
        let mut owners: Vec<_> = plots.flat_map(|(_, plot)| plot.owners()).collect();
        owners.sort_unstable();
        owners.dedup();
        owners
    }

    /// Looks through all plots in loaded worlds.
    pub fn find(&self, view: &View, owners: &Owners, measures: Measures<'_>, now_ms: i64) -> Found {
        let mut found = Found::default();
        for (number, area) in view.loaded().filter(|(_, area)| area.is_open) {
            let plots = area.plots.iter().map(|(_, plot)| plot);
            let mut plots: Vec<_> = plots.filter(|plot| can_go(area, plot, now_ms)).collect();
            plots.sort_unstable_by_key(|plot| (plot.claimed_ms, plot.id()));
            // Whether staff decide, by the place in the list.
            let mut due: BTreeMap<usize, bool> = BTreeMap::new();
            let mut unsure = HashSet::new();
            let mut unmeasured = BTreeSet::new();
            for task in self.tasks.iter().filter(|task| holds_in(task, area)) {
                let mut most = area.plots.len().saturating_sub(required(task));
                for (at, plot) in plots.iter().enumerate() {
                    match all_away(task, plot, owners, now_ms) {
                        Away::Yes if most > 0 => match spares(task, number, plot, measures) {
                            Some(true) => {}
                            Some(false) => {
                                most -= 1;
                                *due.entry(at).or_insert(true) &= task.confirmation;
                            }
                            None => drop(unmeasured.insert(plot.id())),
                        },
                        Away::Unsure => drop(unsure.insert(at)),
                        Away::Yes | Away::No => {}
                    }
                }
            }
            found.unsure += unsure.iter().filter(|at| !due.contains_key(at)).count();
            let unmeasured = unmeasured.into_iter().map(|id| (number, id));
            found.unmeasured.extend(unmeasured);
            found.due.extend(due.into_iter().map(|(at, asks)| Due {
                area: number,
                id: plots[at].id(),
                reason: Reason::Away,
                asks,
            }));
        }
        found
    }

    /// The plot if it is due by itself, without anybody being asked, with what is known now.
    pub fn still(
        &self,
        view: &View,
        due: &Due,
        owners: &Owners,
        measures: Measures<'_>,
        now_ms: i64,
    ) -> Option<PlotNo> {
        let area = view.area(due.area).filter(|area| area.is_open)?;
        let number = area.plots.at(due.id)?;
        let plot = area.plots.get(number)?;
        let mut tasks = self.tasks.iter();
        let is_due = tasks.any(|task| {
            !task.confirmation
                && holds_in(task, area)
                && area.plots.len() > required(task)
                && all_away(task, plot, owners, now_ms) == Away::Yes
                && spares(task, due.area, plot, measures) == Some(false)
        });
        (plot.id() == due.id && can_go(area, plot, now_ms) && is_due).then_some(number)
    }
}

/// Whether a plot stays because of the work in it; `None` if nobody has measured that.
fn spares(task: &Expiry, area: AreaNo, plot: &Plot, measures: Measures<'_>) -> Option<bool> {
    if task.threshold < 0 {
        return Some(false);
    }
    let complexity = measures(area, plot.id())?.complexity(&task.calibration);
    Some(complexity >= task.threshold.into())
}

/// How many plots an area can have without any of them expiring.
fn required(task: &Expiry) -> usize {
    usize::try_from(task.required_plots).unwrap_or(0)
}

fn holds_in(task: &Expiry, area: &Area) -> bool {
    let mut worlds = task.worlds.iter();
    worlds.any(|world| {
        world == "*"
            || world.eq_ignore_ascii_case(&area.world)
            || world.eq_ignore_ascii_case(&area.name)
    })
}

/// Whether nothing at the plot itself speaks against giving it back, whoever owns it.
pub fn can_go(area: &Area, plot: &Plot, now_ms: i64) -> bool {
    let is_kept = match area.rules.flags.value(&plot.flags, flag::KEEP) {
        Some(Value::Forever) => true,
        Some(Value::Moment(until)) => *until > now_ms,
        _ => false,
    };
    let is_locked = || {
        plot.lots()
            .iter()
            .any(|lot| area.locks.by(lot.id()).is_some())
    };
    !plot.is_of_server() && !is_kept && !is_locked()
}

/// The plots that belong to banned players alone. Staff decide about each.
pub fn of_banned(view: &View, banned: &BTreeSet<u128>, now_ms: i64) -> Vec<Due> {
    let mut found = Vec::new();
    for (number, area) in view.loaded().filter(|(_, area)| area.is_open) {
        let plots = banned.iter().flat_map(|player| area.plots.of(*player));
        let plots = plots.map(|(_, plot)| plot).filter(|plot| {
            plot.owners().all(|owner| banned.contains(&owner)) && can_go(area, plot, now_ms)
        });
        let mut ids: Vec<_> = plots.map(Plot::id).collect();
        ids.sort_unstable();
        ids.dedup();
        found.extend(ids.into_iter().map(|id| Due {
            area: number,
            id,
            reason: Reason::Banned,
            asks: true,
        }));
    }
    found
}

/// One owner who is there keeps the plot, and so does one of whom that is not known.
fn all_away(task: &Expiry, plot: &Plot, owners: &Owners, now_ms: i64) -> Away {
    let mut all = Away::No;
    for owner in plot.owners() {
        let known = owners.get(&owner);
        match known.map_or(Away::No, |known| away(task, *known, now_ms)) {
            Away::No => return Away::No,
            Away::Unsure => all = Away::Unsure,
            Away::Yes if all == Away::No => all = Away::Yes,
            Away::Yes => {}
        }
    }
    all
}

fn away(task: &Expiry, known: Known, now_ms: i64) -> Away {
    let is_past = |since: i64, days: i64| now_ms.saturating_sub(since) >= days * DAY_MS;
    match known {
        Known::Online => Away::No,
        Known::Nobody if task.delete_if_owner_is_unknown => Away::Yes,
        Known::Nobody | Known::Unsure => Away::Unsure,
        Known::Gone { last_ms, .. } if last_ms <= 0 => Away::Unsure,
        Known::Gone { last_ms, .. } if !is_past(last_ms, task.days.into()) => Away::No,
        Known::Gone { first_ms, .. } => match task.skip_account_age_days {
            ..0 => Away::Yes,
            _ if first_ms <= 0 => Away::Unsure,
            days if is_past(first_ms, days.into()) => Away::No,
            _ => Away::Yes,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{Grid, Side};
    use crate::set::Plots;
    use crate::view::WorldKey;

    const NOW: i64 = 1000 * DAY_MS;
    const KEY: WorldKey = WorldKey {
        index: 0,
        generation: 0,
    };

    /// Nothing is measured.
    const NONE: Measures<'_> = &|_, _| None;

    /// The world `w`, in which each of these has the plot with the same number.
    fn world(owners: impl IntoIterator<Item = u128>) -> (View, AreaNo) {
        let mut plots = Plots::new(Grid::new(10, 4, None).unwrap());
        for owner in owners {
            let x = i32::try_from(owner).unwrap();
            // The later ones are older.
            let plot = Plot::new(PlotId::new(x, 0), owner, 100 - i64::from(x));
            plots.insert(plot).unwrap();
        }
        let mut view = View::default();
        let area = view.insert(Area::new("w", "w", plots)).unwrap();
        view.load(KEY, "w");
        (view, area)
    }

    fn seen(days: i64) -> Known {
        Known::Gone {
            first_ms: NOW - 500 * DAY_MS,
            last_ms: NOW - days * DAY_MS,
        }
    }

    fn owners(all: impl IntoIterator<Item = (u128, Known)>) -> Owners {
        all.into_iter().collect()
    }

    fn rules(change: impl FnOnce(&mut Expiry)) -> Rules {
        let mut task = Expiry::default();
        change(&mut task);
        Rules { tasks: vec![task] }
    }

    fn ids(found: &Found) -> Vec<i32> {
        found.due.iter().map(|due| due.id.x).collect()
    }

    fn change(view: &mut View, x: i32, change: impl FnOnce(&mut Plot)) {
        let area = view.find("w").unwrap().0;
        let plots = &mut view.area_mut(area).unwrap().plots;
        let plot = plots.at(PlotId::new(x, 0)).unwrap();
        plots.change(plot, change).unwrap();
    }

    #[test]
    fn only_owners_who_are_surely_away_lose_their_plot() {
        let (view, _) = world(1..=8);
        let all = owners([
            (1, Known::Online),
            (2, seen(0)),
            (3, seen(89)),
            (4, seen(90)),
            (5, Known::Unsure),
            (6, Known::Nobody),
            (7, seen(1000)),
            // Nobody was asked for 8.
        ]);
        let found = rules(|_| {}).find(&view, &all, NONE, NOW);
        // 7 was seen last at the moment 0, which means that nobody knows.
        assert_eq!((ids(&found), found.unsure), (vec![4], 3));
        assert!(found.due[0].asks);
        let found =
            rules(|task| task.delete_if_owner_is_unknown = true).find(&view, &all, NONE, NOW);
        assert_eq!((ids(&found), found.unsure), (vec![6, 4], 2));
        // A clock that was ahead once.
        let found = rules(|_| {}).find(&view, &owners([(1, seen(-400))]), NONE, NOW);
        assert_eq!(found, Found::default());
    }

    #[test]
    fn everybody_who_owns_a_part_has_to_be_away() {
        let (mut view, area) = world(1..=2);
        let plots = &mut view.area_mut(area).unwrap().plots;
        plots.join(PlotId::new(1, 0), Side::East).unwrap();
        let rules = rules(|_| {});
        for (other, due, unsure) in [
            (Known::Online, 0, 0),
            (seen(3), 0, 0),
            (Known::Unsure, 0, 1),
            (seen(100), 1, 0),
        ] {
            let found = rules.find(&view, &owners([(1, seen(100)), (2, other)]), NONE, NOW);
            assert_eq!((found.due.len(), found.unsure), (due, unsure), "{other:?}");
        }
        assert_eq!(rules.owners(&view), [1, 2]);
    }

    #[test]
    fn plots_that_are_kept_stay() {
        let (mut view, area) = world(1..=5);
        let set = |value| move |plot: &mut Plot| assert!(plot.flags.set(flag::KEEP, value));
        change(&mut view, 1, set(Value::Forever));
        change(&mut view, 2, set(Value::Moment(NOW + 1)));
        change(&mut view, 3, set(Value::Moment(NOW)));
        change(&mut view, 4, |plot| {
            assert!(plot.flags.set(flag::SERVER_PLOT, Value::Switch(true)));
        });
        let place = view.area_mut(area).unwrap();
        let work = crate::view::WorkNo(1);
        place.locks.lock([PlotId::new(5, 0)], work).unwrap();
        let all = owners((1..=5).map(|owner| (owner, seen(200))));
        let rules = rules(|_| {});
        assert_eq!(ids(&rules.find(&view, &all, NONE, NOW)), [3]);
        view.area_mut(area).unwrap().is_open = false;
        assert_eq!(ids(&rules.find(&view, &all, NONE, NOW)), [0; 0]);
        view.area_mut(area).unwrap().is_open = true;
        view.unload(KEY.index);
        assert_eq!(ids(&rules.find(&view, &all, NONE, NOW)), [0; 0]);
        assert_eq!(rules.owners(&view), [0; 0]);
    }

    #[test]
    fn a_task_can_name_worlds_numbers_and_ages() {
        let (view, _) = world(1..=5);
        let all = owners((1..=5).map(|owner| (owner, seen(200))));
        let find = |change: fn(&mut Expiry)| ids(&rules(change).find(&view, &all, NONE, NOW));
        assert_eq!(find(|task| task.worlds = vec!["other".to_owned()]), [0; 0]);
        assert_eq!(find(|task| task.worlds = vec!["W".to_owned()]).len(), 5);
        assert_eq!(find(|task| task.required_plots = 3), [5, 4]);
        assert_eq!(find(|task| task.required_plots = 9), [0; 0]);
        assert_eq!(find(|task| task.skip_account_age_days = 500), [0; 0]);
        assert_eq!(find(|task| task.skip_account_age_days = 501).len(), 5);
        let nobody_knows = Known::Gone {
            first_ms: 0,
            last_ms: DAY_MS,
        };
        let rules = rules(|task| task.skip_account_age_days = 9999);
        let found = rules.find(&view, &owners([(1, nobody_knows)]), NONE, NOW);
        assert_eq!((ids(&found), found.unsure), (vec![], 1));
    }

    #[test]
    fn plots_with_much_work_in_them_stay() {
        let (view, area) = world(1..=4);
        let all = owners((1..=4).map(|owner| (owner, seen(200))));
        // Each has a hundred changes more than the one before.
        let measured = |_, id: PlotId| {
            let mut values = Values::default();
            values.spreads[0] = i64::from(id.x) * 100;
            (id.x != 4).then_some(values)
        };
        let rules = |confirmation| {
            rules(move |task| (task.threshold, task.confirmation) = (200, confirmation))
        };
        let found = rules(false).find(&view, &all, &measured, NOW);
        assert_eq!(
            (ids(&found), &*found.unmeasured),
            (vec![1], &[(area, PlotId::new(4, 0))][..])
        );
        let due = &found.due[0];
        let still = |measures| rules(false).still(&view, due, &all, measures, NOW);
        assert!(still(&measured).is_some());
        assert_eq!(still(NONE), None);
        assert_eq!(still(&|_, _| measured(area, PlotId::new(2, 0))), None);
        assert!(rules(true).measure() && !Rules::default().measure());
        // A second rule that asks nothing takes them all.
        let mut both = rules(true);
        both.tasks.push(Expiry::default());
        assert_eq!(ids(&both.find(&view, &all, &measured, NOW)), [4, 3, 2, 1]);
    }

    #[test]
    fn plots_of_banned_players_wait_for_staff() {
        let (mut view, area) = world(1..=4);
        let plots = &mut view.area_mut(area).unwrap().plots;
        plots.join(PlotId::new(3, 0), Side::East).unwrap();
        let ids = |banned: &[u128]| {
            let due = of_banned(&view, &banned.iter().copied().collect(), NOW);
            assert!(
                due.iter()
                    .all(|due| due.asks && due.reason == Reason::Banned)
            );
            due.iter().map(|due| due.id.x).collect::<Vec<_>>()
        };
        assert_eq!(ids(&[2, 3, 9]), [2]);
        assert_eq!(ids(&[1, 3, 4]), [1, 3]);
        assert_eq!(ids(&[]), [0; 0]);
    }

    #[test]
    fn what_has_changed_in_the_last_moment_counts() {
        let (mut view, _) = world(1..=2);
        let away = || owners([(1, seen(100)), (2, seen(100))]);
        let own = |confirmation| rules(move |task| task.confirmation = confirmation);
        let rules = own(false);
        let found = rules.find(&view, &away(), NONE, NOW);
        let due = &found.due[1];
        assert!(!due.asks && due.id.x == 1);
        assert!(rules.still(&view, due, &away(), NONE, NOW).is_some());
        assert_eq!(own(true).still(&view, due, &away(), NONE, NOW), None);
        let mut back = away();
        back.insert(1, Known::Online);
        assert_eq!(rules.still(&view, due, &back, NONE, NOW), None);
        assert_eq!(rules.still(&view, due, &Owners::default(), NONE, NOW), None);
        change(&mut view, 1, |plot| plot.set_owner(7));
        assert_eq!(rules.still(&view, due, &away(), NONE, NOW), None);
    }

    #[test]
    fn without_tasks_of_their_own_the_defaults_hold() {
        let read = |text: &str| {
            use soulkit::config::Section as _;
            Rules::of(&Settings::parse("config.toml", text).0)
        };
        assert!(!read("").is_any());
        let on = "enabled-components.plot-expiry = true\n[auto-clear-defaults]\ndays = 30\n";
        assert_eq!(read(on), rules(|task| task.days = 30));
        let own = read(&format!("{on}[auto-clear.a]\nrequired-plots = 5"));
        let expected = |task: &mut Expiry| (task.days, task.required_plots) = (30, 5);
        assert_eq!(own, rules(expected));
    }
}
