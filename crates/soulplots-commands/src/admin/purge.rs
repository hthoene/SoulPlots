//! `/plot purge`: gives up all plots that fulfil some conditions at once.

use std::collections::{BTreeMap, HashSet};

use soulkit::arguments;
use soulkit::command::confirm::Question;
use soulkit::command::kind::Kind;
use soulkit::command::run::Answer;
use soulkit::command::{Caller, Failure, Fault, Many, Offers, Outcome};
use soulkit::message::Message;
use soulplots_core::grid::{PlotId, Sides};
use soulplots_core::plot::{Plot, Role};
use soulplots_core::set::Place;
use soulplots_core::view::{Area, AreaNo, Here, View};

use crate::access::Spot;
use crate::arrive::Trip;
use crate::kind::OneArea;
use crate::member::out;
use crate::{Asker, Command, PLOT, SoulPlots, begin, look};

/// How many plots are named before somebody is sure.
const NAMED: usize = 10;

/// What a plot has to be.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Condition {
    /// In this world.
    World(String),
    Area(AreaNo),
    /// This id is in it.
    Id(PlotId),
    /// All of it belongs to them.
    Owner(String),
    /// They stand in one of its lists of members.
    Shared(String),
    /// Nobody knows the names of its owners.
    Unknown(bool),
    /// No condition: whether the ground is cleared as well.
    Clear(bool),
}

const KEYS: [(&str, &str); 7] = [
    ("world", "admin.purge.world"),
    ("area", "admin.purge.area"),
    ("id", "admin.purge.id"),
    ("owner", "admin.purge.owner"),
    ("shared", "admin.purge.shared"),
    ("unknown", "admin.purge.unknown"),
    ("clear", "admin.purge.clear"),
];

impl Condition {
    const fn key(&self) -> &'static str {
        let at = match self {
            Self::World(_) => 0,
            Self::Area(_) => 1,
            Self::Id(_) => 2,
            Self::Owner(_) => 3,
            Self::Shared(_) => 4,
            Self::Unknown(_) => 5,
            Self::Clear(_) => 6,
        };
        KEYS[at].0
    }

    /// Whether it leaves out any plot.
    const fn chooses(&self) -> bool {
        !matches!(self, Self::Clear(_) | Self::Unknown(false))
    }
}

/// The type of a [`Condition`]: `owner:Kim`.
#[derive(Debug)]
struct OneCondition;

impl Kind<SoulPlots> for OneCondition {
    type Value = Condition;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulPlots>) -> Result<Condition, Fault> {
        let (key, value) = text.split_once(':').unwrap_or((text, ""));
        let start = text.len() - value.len();
        let wrong = |what| Fault::new(start..text.len(), what);
        let switch = || match value.to_ascii_lowercase().as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(wrong(Message::new("admin.purge.not-switch"))),
        };
        let key = key.to_ascii_lowercase();
        if !KEYS.iter().any(|(own, _)| *own == key) {
            return Err(Fault::new(0..key.len(), unknown_key()));
        }
        if value.is_empty() {
            return Err(Fault::all(text, Message::new("admin.purge.no-value").arg(look::value(key))));
        }
        Ok(match key.as_str() {
            "world" => {
                let mut areas = caller.own().view.areas();
                let area = areas.find(|(_, area)| area.world.eq_ignore_ascii_case(value));
                let no_world = || Message::new("admin.purge.no-world").arg(look::value(value));
                Condition::World(area.ok_or_else(|| wrong(no_world()))?.1.world.to_string())
            }
            "area" => {
                let area = Kind::<SoulPlots>::parse(&OneArea, value, caller);
                Condition::Area(area.map_err(|fault| wrong(fault.what))?)
            }
            "id" => {
                let id = PlotId::parse(value);
                Condition::Id(id.ok_or_else(|| wrong(Message::new("access.not-plot")))?)
            }
            "owner" => Condition::Owner(value.to_owned()),
            "shared" => Condition::Shared(value.to_owned()),
            "unknown" => Condition::Unknown(switch()?),
            _ => Condition::Clear(switch()?),
        })
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let Some((key, _)) = offers.typed.split_once(':') else {
            for (key, _) in KEYS {
                offers.add(&format!("{key}:"));
            }
            return;
        };
        let key = key.to_ascii_lowercase();
        let areas = || caller.own().view.areas();
        let values: Vec<String> = match key.as_str() {
            "world" => areas().map(|(_, area)| area.world.to_string()).collect(),
            "area" => areas().map(|(_, area)| area.name.to_string()).collect(),
            "owner" | "shared" => {
                let players = caller.players().into_iter();
                players.map(|player| player.name).collect()
            }
            "unknown" | "clear" => vec!["true".to_owned(), "false".to_owned()],
            _ => Vec::new(),
        };
        for value in values {
            offers.add(&format!("{key}:{value}"));
        }
    }

    fn explain(&self) -> Message {
        let keys = KEYS.iter().map(|(key, about)| {
            look::writes(Message::text(*key), format!("/plot purge {key}:"), Message::new(*about))
        });
        Message::new("admin.kind.condition").arg(Message::listed(keys))
    }
}

fn unknown_key() -> Message {
    let keys = KEYS.iter().map(|(key, _)| Message::text(*key));
    Message::new("admin.purge.no-key").arg(Message::listed(keys))
}

arguments! {
    struct Input for SoulPlots {
        conditions: Vec<Condition> = Many(OneCondition),
    }
}

pub const COMMAND: Command = Command::new(&["purge"], "soulplots.admin", |given, call| {
    let conditions = Input::read(given)?.conditions;
    let mut keys = HashSet::new();
    if let Some(twice) = conditions.iter().find(|one| !keys.insert(one.key())) {
        return Err(Message::new("admin.purge.twice").arg(look::value(twice.key())).into());
    }
    if !conditions.iter().any(Condition::chooses) {
        return Err(Message::new("admin.purge.no-condition").into());
    }
    let agreement = call.agreement();
    // Names may have to be asked for, and each plot is looked at.
    Ok(Outcome::later(move |caller| {
        let meant = Meant::new(&conditions, caller)?;
        let view = &caller.own().view;
        let found = meant.find(view, caller);
        if found.plots.is_empty() {
            let none = std::iter::once(Message::new("admin.purge.none"));
            return Err(sentences(none.chain(found.left())).into());
        }
        // Everybody is asked, whatever they are asked otherwise: this is about many plots of others.
        let lots: Vec<_> = found.plots.iter().map(|one| (one.spot.area, &one.lots)).collect();
        let seconds = caller.own().settings.confirmation.confirmation_timeout_seconds;
        let question = Question::new(found.question(meant.clears, view), (meant.clears, lots));
        agreement.confirm(question.seconds(seconds))?;
        purge(&found.plots, meant.clears, caller)
    }))
})
.within(&PLOT)
.takes(Input::PARAMS)
.text("admin.purge");

/// The conditions with the players they name.
struct Meant {
    world: Option<String>,
    area: Option<AreaNo>,
    id: Option<PlotId>,
    owner: Option<u128>,
    shared: Option<u128>,
    is_unknown: bool,
    clears: bool,
}

/// All ids of a plot with their owners, and where they are joined.
type Lots = Vec<(PlotId, u128, Sides)>;

/// A plot that is given up.
struct One {
    spot: Spot,
    lots: Lots,
}

/// What fulfils the conditions.
#[derive(Default)]
struct Found {
    plots: Vec<One>,
    /// Merged plots of which only a part does.
    partly: usize,
    /// Plots with a work on them.
    busy: usize,
    /// Areas nobody can change now.
    closed: usize,
}

impl Meant {
    fn new(conditions: &[Condition], caller: Asker<'_>) -> Result<Self, Failure> {
        let mut meant = Self {
            world: None,
            area: None,
            id: None,
            owner: None,
            shared: None,
            is_unknown: false,
            clears: false,
        };
        let player = |name: &str| {
            let unknown = || Message::new("common.unknown-players").arg(name.to_owned());
            let id = soulkit::uuid::read(name);
            id.map_or_else(
                || caller.find_player(name).map(|player| player.id).map_err(|_| unknown()),
                Ok,
            )
        };
        for condition in conditions {
            match condition {
                Condition::World(world) => meant.world = Some(world.clone()),
                Condition::Area(area) => meant.area = Some(*area),
                Condition::Id(id) => meant.id = Some(*id),
                Condition::Owner(name) => meant.owner = Some(player(name)?),
                Condition::Shared(name) => meant.shared = Some(player(name)?),
                Condition::Unknown(is_on) => meant.is_unknown = *is_on,
                Condition::Clear(is_on) => meant.clears = *is_on,
            }
        }
        Ok(meant)
    }

    fn find(&self, view: &View, caller: Asker<'_>) -> Found {
        let mut names: BTreeMap<u128, bool> = BTreeMap::new();
        let mut is_unknown = |owner: u128| {
            *names
                .entry(owner)
                .or_insert_with(|| caller.player_name(owner).is_none())
        };
        let mut found = Found::default();
        for (number, area) in view.areas() {
            let is_other = self.world.as_ref().is_some_and(|world| **world != *area.world);
            if is_other || self.area.is_some_and(|area| area != number) {
                continue;
            }
            if !area.is_open {
                found.closed += 1;
                continue;
            }
            let start = found.plots.len();
            for (_, plot) in area.plots.iter() {
                if !self.has_place(plot) {
                    continue;
                }
                if self.owner.is_some() || self.is_unknown {
                    let owners: Vec<_> = plot.owners().collect();
                    let is_meant = |owner: &u128| {
                        self.owner.is_none_or(|meant| meant == *owner)
                            && (!self.is_unknown || is_unknown(*owner))
                    };
                    let count = owners.iter().copied().filter(is_meant).count();
                    // Nobody loses a plot because somebody else is meant.
                    if count < owners.len() || owners.is_empty() {
                        found.partly += usize::from(count > 0);
                        continue;
                    }
                }
                if plot.lots().iter().any(|lot| area.locks.by(lot.id()).is_some()) {
                    found.busy += 1;
                    continue;
                }
                let id = plot.id();
                found.plots.push(One {
                    spot: Spot { area: number, id },
                    lots: lots(plot),
                });
            }
            // In this order the change is quickest, and what goes first is no surprise.
            found.plots[start..].sort_unstable_by_key(|one| one.spot.id);
        }
        found
    }

    /// Whether id and members fit.
    fn has_place(&self, plot: &Plot) -> bool {
        let is_member = |player| {
            let mut roles = [Role::Added, Role::Trusted].into_iter();
            roles.any(|role| plot.members.list(role).any(|member| member == player))
        };
        self.id.is_none_or(|id| plot.lot(id).is_some()) && self.shared.is_none_or(is_member)
    }
}

fn lots(plot: &Plot) -> Lots {
    let lots = plot.lots().iter();
    lots.map(|lot| (lot.id(), lot.owner(), lot.joins()))
        .collect()
}

impl Found {
    fn question(&self, clears: bool, view: &View) -> Message {
        let what = if clears {
            "admin.purge.sure-clear"
        } else {
            "admin.purge.sure"
        };
        let count = self.plots.len();
        let named = self.plots.iter().take(NAMED);
        let named = Message::listed(named.map(|one| Message::text(look::typed(view, one.spot))));
        let mut lines = vec![Message::new(what).arg(look::value(count)).arg(named)];
        if count > NAMED {
            lines.push(Message::new("admin.purge.more").arg(look::value(count - NAMED)));
        }
        lines.extend(self.left());
        sentences(lines)
    }

    /// What stays although it could have been meant.
    fn left(&self) -> impl Iterator<Item = Message> {
        let left = [
            ("admin.purge.partly", self.partly),
            ("admin.purge.busy", self.busy),
            ("admin.purge.closed", self.closed),
        ];
        let left = left.into_iter().filter(|(_, count)| *count > 0);
        left.map(|(key, count)| Message::new(key).arg(look::value(count)))
    }
}

fn sentences(all: impl IntoIterator<Item = Message>) -> Message {
    let mut parts = Vec::new();
    for sentence in all {
        if !parts.is_empty() {
            parts.push(Message::text(" "));
        }
        parts.push(sentence);
    }
    Message::join(parts)
}

/// Gives all of them up in one change, so a crash leaves either all of the works or none.
fn purge(plots: &[One], clears: bool, caller: Asker<'_>) -> Answer<SoulPlots> {
    let trips = if clears && caller.own().settings.teleport.on_delete {
        guests(plots, caller)?
    } else {
        Vec::new()
    };
    let by = begin::who(caller);
    let has_backup = caller.own().settings.backup.automatic_backups;
    caller.own().change(|view| {
        for one in plots {
            let Spot { area, id } = one.spot;
            let changed = || Message::new("access.changed");
            let place = view.area(area).ok_or_else(changed)?;
            let number = place.plots.at(id).ok_or_else(changed)?;
            let plot = place.plots.get(number).ok_or_else(changed)?;
            if lots(plot) != one.lots {
                return Err(changed());
            }
            let begun = if clears {
                view.delete(area, number, by)
            } else {
                view.release(area, number, by)
            };
            let work = begun.map_err(|why| begin::refused(&why, view, one.spot))?;
            if has_backup {
                view.keep_backup(work);
            }
        }
        Ok(())
    })?;
    let key = if clears {
        "admin.purge.begun"
    } else {
        "admin.purge.done"
    };
    let line = Message::new(key).arg(look::value(plots.len()));
    Ok(begin::answer(line, trips))
}

/// Everybody who stands in one of them goes to the road.
fn guests(plots: &[One], caller: Asker<'_>) -> Result<Vec<Trip>, Message> {
    let seen = caller.own();
    let spots: HashSet<_> = plots.iter().map(|one| (one.spot.area, one.spot.id)).collect();
    let spot = |player| {
        let (world, at) = seen.server.position(player)?;
        let here = seen.view.here(world, at)?;
        let Here { area, place: Place::Plot(plot) } = here else {
            return None;
        };
        let place: &Area = seen.view.area(area)?;
        let id = place.plots.get(plot)?.id();
        spots.contains(&(area, id)).then_some(Spot { area, id })
    };
    let players = caller.players().into_iter();
    let players = players.filter_map(|player| Some((player.id, spot(player.id)?)));
    let trip = |(player, spot)| {
        let line = Message::new("ground.brought-out").arg(begin::name(caller, spot));
        out::bring_out(caller, spot, player, line)
    };
    players.map(trip).collect()
}

#[cfg(test)]
mod tests {
    use soulplots_core::flag::{self, Value};
    use soulplots_core::grid::Side;
    use soulplots_core::work::Order;

    use super::*;
    use crate::testing::{ANNA, BEN, CLEO, Town, confirmed, lines, trips};

    /// Anna has 1;1 and 2;1, Ben 3;1, Cleo 1;2, and a merged one belongs to Anna and Ben.
    fn town() -> Town {
        let town = Town::new();
        for (x, z, owner) in [(2, 1, ANNA), (1, 1, ANNA), (3, 1, BEN), (1, 2, CLEO)] {
            town.plot(x, z, owner);
        }
        town.plot(5, 5, ANNA);
        town.plot(6, 5, BEN);
        town.edit(|area| {
            area.plots.join(PlotId::new(5, 5), Side::East).unwrap();
        });
        town
    }

    fn left(town: &Town) -> Vec<String> {
        let view = town.view();
        let plots = &view.area(town.area()).unwrap().plots;
        let mut left: Vec<_> = plots.iter().map(|(_, plot)| plot.id()).collect();
        left.sort_unstable();
        left.iter().map(PlotId::to_string).collect()
    }

    #[test]
    fn all_conditions_have_to_hold() {
        for (typed, gone) in [
            ("owner:00000000-0000-0000-0000-000000000001", vec!["1;1", "2;1"]),
            ("owner:BEN id:3;1", vec!["3;1"]),
            ("world:WORLD id:6;5", vec!["5;5"]),
            ("area:world shared:Cleo", vec!["3;1"]),
            ("area:world", vec!["1;1", "1;2", "2;1", "3;1", "5;5"]),
        ] {
            let town = town();
            town.change(3, 1, |plot| {
                plot.members.put(CLEO, Role::Added).unwrap();
            });
            let before = left(&town);
            let told = confirmed(&format!("/plot purge {typed}"), &town.console());
            assert_eq!(left(&town).len(), before.len() - gone.len(), "{typed}: {told:?}");
            assert!(gone.iter().all(|id| !left(&town).contains(&(*id).to_owned())));
        }
    }

    #[test]
    fn even_those_who_are_never_asked_are_asked() {
        let town = town();
        let mut anna = town.anna();
        let asked = lines("/plot purge owner:Anna clear:true", &anna);
        assert_eq!(
            asked[0],
            "Really delete 2 plots for good, with everything on them: 1;1, 2;1? 1 merged plots \
             belong to others as well and stay."
        );
        assert_eq!(left(&town).len(), 5);
        // What the answer was about has changed.
        town.change(2, 1, |plot| plot.set_owner(BEN));
        anna.own = town.anna().own;
        let answer = lines("/plot confirm", &anna);
        assert!(answer[0].starts_with("Something has changed"), "{answer:?}");
        assert_eq!(left(&town).len(), 5);

        town.stand(BEN, 1, 1);
        town.settings(|settings| settings.teleport.on_delete = true);
        let anna = town.anna();
        lines("/plot purge owner:Anna clear:true", &anna);
        let trips = trips("/plot confirm", &anna);
        assert_eq!(trips.iter().map(|trip| trip.player).collect::<Vec<_>>(), [ANNA, BEN]);
        assert_eq!(town.done(), [Order::Delete]);
    }

    #[test]
    fn without_clear_what_is_built_stays() {
        let town = town();
        let told = confirmed("/plot purge world:world", &town.console());
        assert_eq!(
            told[0],
            "Really give up 5 plots: 1;1, 1;2, 2;1, 3;1, 5;5? What is built on them stays."
        );
        assert_eq!(told.last().unwrap(), "5 plots have no owner any more.");
        assert_eq!(town.done(), vec![Order::Release; 5]);
    }

    #[test]
    fn what_is_wrong_is_said_and_nothing_goes() {
        let town = town();
        for (typed, answer) in [
            ("", "Please"),
            ("clear:true", "Please say which plots"),
            ("unknown:false clear:true", "Please say which plots"),
            ("owner:Ben owner:Cleo", "The condition owner stands there twice."),
            ("own:Ben", "There is no such condition."),
            ("world:nowhere", "No area lies in a world called nowhere."),
            ("owner:Nobody", "No player is called Nobody."),
            ("unknown:maybe", "Please"),
            ("owner:Ben world:", "Behind world:"),
            ("id:9;9", "There are no such plots."),
        ] {
            let told = lines(&format!("/plot purge {typed}"), &town.console());
            assert!(told[0].starts_with(answer), "{typed}: {told:?}");
        }
        assert_eq!(left(&town).len(), 5);
        let ordinary = town.ordinary(5);
        let told = lines("/plot purge owner:Anna", &ordinary);
        assert_eq!(told, ["Unknown command."]);
    }

    #[test]
    fn plots_with_work_stay_and_server_plots_have_no_owner() {
        let town = town();
        town.change(1, 1, |plot| {
            assert!(plot.flags.set(flag::SERVER_PLOT, Value::Switch(true)));
        });
        lines("/plot 2;1 clear", &town.anna());
        let told = lines("/plot purge owner:Anna", &town.anna());
        assert!(told[0].starts_with("There are no such plots."), "{told:?}");
        assert!(told[0].contains("1 plots stay because work is running"), "{told:?}");
    }
}
