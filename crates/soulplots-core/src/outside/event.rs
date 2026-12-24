//! The data of SoulPlots' own events: lines of `key=value`. Where a value can have several lines,
//! `\n` stands for the end of one, and `\\` for `\`.

use std::collections::BTreeSet;
use std::fmt::{Display, Write as _};
use std::sync::Arc;

use soulkit::uuid;

use super::Authors;
use crate::flag::ForeignFlags;
use crate::grid::PlotId;
use crate::plot::{Plot, Role};
use crate::set::Place;
use crate::view::{Area, Cluster, Here, View};
use crate::work::Work;

/// Something is about to happen to a plot. Whoever cancels it keeps it from happening.
pub const ASK: &str = "soulplots:ask";
/// Plots have changed.
pub const PLOT: &str = "soulplots:plot";
/// Clusters have changed.
pub const CLUSTER: &str = "soulplots:cluster";
/// The ground of a plot is done.
pub const GROUND: &str = "soulplots:ground";
/// A player has come to a plot or left one.
pub const CROSSED: &str = "soulplots:crossed";

/// The lines of one event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines(String);

impl Lines {
    fn of(key: &str, value: impl Display) -> Self {
        Self(String::new()).with(key, value)
    }

    /// The same with one more line.
    #[must_use]
    pub fn with(mut self, key: &str, value: impl Display) -> Self {
        let value = value.to_string();
        let value = value.replace('\\', "\\\\").replace('\r', "");
        let value = value.replace('\n', "\\n");
        // Writing into a text does not fail.
        let _ = writeln!(self.0, "{key}={value}");
        self
    }

    /// The data as it is sent.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for Lines {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// `what` is about to happen to a plot, whoever owns it. `by` is the player who wants it, `None`
/// for the console. What else there is to say stands behind it.
pub fn ask(what: &str, by: Option<u128>, area: &Area, id: PlotId) -> Lines {
    let plot = area.plots.at(id).and_then(|plot| area.plots.get(plot));
    let owners = plot.map_or_else(String::new, |plot| players(plot.owners()));
    Lines::of("what", what)
        .with("player", player(by))
        .with("area", &area.name)
        .with("world", &area.world)
        .with("plot", plot.map_or(id, Plot::id))
        .with("owners", owners)
}

/// The same about a cluster as it will be, or as it was before it goes.
pub fn ask_cluster(what: &str, by: Option<u128>, area: &Area, cluster: &Cluster) -> Lines {
    let lines = Lines::of("what", what)
        .with("player", player(by))
        .with("area", &area.name)
        .with("world", &area.world)
        .with("cluster", &cluster.name);
    let ends = cluster_data(cluster).into_iter().take(ENDS);
    ends.fold(lines, |lines, (key, value)| lines.with(key, value))
}

/// The UUID of a player; nothing for the console.
pub fn player(player: Option<u128>) -> String {
    player.map_or_else(String::new, uuid::write)
}

/// The UUIDs of players, separated by commas.
pub fn players(players: impl IntoIterator<Item = u128>) -> String {
    let all: Vec<_> = players.into_iter().map(uuid::write).collect();
    all.join(",")
}

/// What is different in the plots of all areas, one text for each plot. An area with more than
/// `most` of them gets a single one that stands for all, as does one that has just been read. `by`
/// names the plugins that have changed them. As
/// quick as [`Plots::changed_since`](crate::set::Plots::changed_since), and a look at each area if
/// nothing has changed.
pub fn changes(old: &View, new: &View, most: usize, by: &Authors) -> Vec<Lines> {
    let mut told = Vec::new();
    for (number, area) in new.areas() {
        match old.area(number) {
            Some(before) if before.is_open && area.is_open => {
                if !area.plots.is_same(&before.plots) {
                    let by = |id| by.of(number, id);
                    told.extend(within([before, area], most, new.foreign(), by));
                }
            }
            before if area.is_open || before.is_some_and(|before| before.is_open) => {
                told.push(all(area));
            }
            _ => {}
        }
    }
    let is_gone = |number| new.area(number).is_none();
    let gone = old.areas().filter(|(number, _)| is_gone(*number));
    told.extend(gone.map(|(_, area)| all(area)));
    told
}

/// What is different in the clusters, one text for each. An area that has just been read, or has
/// gone, is told by [`changes`].
pub fn cluster_changes(old: &View, new: &View) -> Vec<Lines> {
    let mut told = Vec::new();
    for (number, area) in new.areas() {
        let Some(before) = old.area(number).filter(|old| old.is_open && area.is_open) else {
            continue;
        };
        if Arc::ptr_eq(&before.clusters, &area.clusters) {
            continue;
        }
        let begin = |change: &str, cluster: &Cluster| {
            Lines::of("change", change)
                .with("area", &area.name)
                .with("world", &area.world)
                .with("cluster", &cluster.name)
        };
        let whole = |lines: Lines, cluster: &Cluster| {
            let data = cluster_data(cluster).into_iter();
            data.fold(lines, |lines, (key, value)| lines.with(key, value))
        };
        let named = |all: &[Cluster], name: &str| all.iter().position(|one| *one.name == *name);
        for cluster in area.clusters.iter() {
            let was = named(&before.clusters, &cluster.name).map(|at| &before.clusters[at]);
            match was {
                None => told.push(whole(begin("made", cluster), cluster)),
                Some(was) if was != cluster => {
                    let (was, now) = (cluster_data(was), cluster_data(cluster));
                    let differs = was.iter().zip(&now).filter(|(was, now)| was != now);
                    let differs: Vec<_> = differs.map(|(_, (key, _))| *key).collect();
                    let lines = begin("changed", cluster).with("differs", differs.join(" "));
                    told.push(whole(lines, cluster));
                }
                Some(_) => {}
            }
        }
        for cluster in before.clusters.iter() {
            if named(&area.clusters, &cluster.name).is_none() {
                told.push(whole(begin("removed", cluster), cluster));
            }
        }
    }
    told
}

/// How many entries of [`cluster_data`] say whose it is and where it lies.
const ENDS: usize = 3;

/// Everything others are told of a cluster, always the same keys.
fn cluster_data(cluster: &Cluster) -> [(&'static str, String); 6] {
    let home = cluster.home.map(|home| {
        let [x, y, z] = home.at;
        format!("{x},{y},{z}")
    });
    [
        ("owner", uuid::write(cluster.owner)),
        ("from", cluster.limits.min.to_string()),
        ("to", cluster.limits.max.to_string()),
        ("helpers", players(cluster.helpers.iter().copied())),
        ("invited", players(cluster.invited.iter().copied())),
        ("home", home.unwrap_or_default()),
    ]
}

/// Everything about the plots of an area can be different.
fn all(area: &Area) -> Lines {
    Lines::of("change", "all")
        .with("area", &area.name)
        .with("world", &area.world)
}

fn within<'a>(
    [old, new]: [&Area; 2],
    most: usize,
    flags: &ForeignFlags,
    by: impl Fn(PlotId) -> Option<&'a str>,
) -> Vec<Lines> {
    let changed = new.plots.changed_since(Some(&old.plots));
    if changed.len() > most {
        return vec![all(new)];
    }
    let changed = changed.into_iter();
    changed
        .filter_map(|(was, is)| {
            let lines = one(old, new, was, is, flags)?;
            let by = is.or(was).and_then(|plot| by(plot.id()));
            Some(match by {
                Some(plugin) => lines.with("by", plugin),
                None => lines,
            })
        })
        .collect()
}

/// `None` if nothing anybody is told about has changed.
fn one(
    old: &Area,
    new: &Area,
    was: Option<&Plot>,
    is: Option<&Plot>,
    flags: &ForeignFlags,
) -> Option<Lines> {
    // The plot of another state that had or has the first id of this one.
    let other = |area: &Area, plot: &Plot| {
        let number = area.plots.at(plot.id())?;
        area.plots.get(number).map(Plot::id)
    };
    let begin = |change: &str, plot: &Plot| {
        Lines::of("change", change)
            .with("area", &new.name)
            .with("world", &new.world)
            .with("plot", plot.id())
    };
    let (lines, plot) = match (was, is) {
        (Some(was), Some(is)) => {
            let differs = differences(was, is, flags);
            if differs.is_empty() {
                return None;
            }
            (begin("changed", is).with("differs", differs.join(" ")), is)
        }
        (None, Some(is)) => match other(old, is) {
            Some(from) => (begin("parted", is).with("from", from), is),
            None => (begin("made", is), is),
        },
        (Some(was), None) => match other(new, was) {
            Some(into) => (begin("joined", was).with("into", into), was),
            None => (begin("removed", was), was),
        },
        (None, None) => return None,
    };
    let lines = data(plot, flags)
        .into_iter()
        .fold(lines, |lines, (key, value)| lines.with(&key, value));
    Some(lines)
}

/// The keys of what others are told of a plot that is different between two states of it.
pub fn differences(was: &Plot, is: &Plot, flags: &ForeignFlags) -> Vec<String> {
    let (was, now) = (data(was, flags), data(is, flags));
    let gone = was.iter().filter(|one| !now.contains(one));
    let new = now.iter().filter(|one| !was.contains(one));
    let differs: BTreeSet<_> = gone.chain(new).map(|one| one.0.clone()).collect();
    differs.into_iter().collect()
}

/// Everything others are told of a plot. What is not set is left out, except for its people.
fn data(plot: &Plot, foreign: &ForeignFlags) -> Vec<(String, String)> {
    let ids: Vec<_> = plot.lots().iter().map(|lot| lot.id().to_string()).collect();
    let mut data = vec![
        ("plots".to_owned(), ids.join(" ")),
        ("owners".to_owned(), players(plot.owners())),
    ];
    for (key, role) in [
        ("trusted", Role::Trusted),
        ("added", Role::Added),
        ("denied", Role::Denied),
    ] {
        let everybody = plot.members.everybody() == Some(role);
        let named = plot.members.list(role).map(uuid::write);
        let all: Vec<_> = everybody
            .then(|| "*".to_owned())
            .into_iter()
            .chain(named)
            .collect();
        data.push((key.to_owned(), all.join(",")));
    }
    data.push(("claimed".to_owned(), plot.claimed_ms.to_string()));
    if let Some(alias) = plot.alias() {
        data.push(("alias".to_owned(), alias.to_owned()));
    }
    if let Some(home) = plot.home() {
        let [x, y, z] = home.at;
        data.push(("home".to_owned(), format!("{x},{y},{z}")));
    }
    let ratings = plot.more().map_or(0, |more| more.ratings.len());
    if ratings > 0 {
        data.push(("ratings".to_owned(), ratings.to_string()));
    }
    let flags = flags(plot, foreign);
    data.extend(flags.map(|(flag, value)| (format!("flag.{flag}"), value)));
    data
}

/// The flags set on a plot itself that others are told about, with their values.
pub fn flags(plot: &Plot, foreign: &ForeignFlags) -> impl Iterator<Item = (String, String)> {
    let own = plot.flags.iter();
    let own = own.map(|(flag, value)| (flag.name().to_owned(), value.to_string()));
    own.chain(plot.foreign().iter().filter_map(|one| {
        let flag = foreign.find(&one.name).filter(|flag| !flag.is_hidden)?;
        Some((flag.name.to_string(), flag.shown(&one.text)?.into_owned()))
    }))
}

/// The ground is as this work wanted it.
pub fn ground_done(work: &Work, view: &View) -> Lines {
    let mut lines = Lines::of("work", work.order.name()).with("player", player(work.by));
    for (place, to) in work.places().zip(["", "to-"]) {
        let ids: Vec<_> = place.lots.iter().map(|(id, _)| id.to_string()).collect();
        let world = view.find(&place.area).map(|(_, area)| &*area.world);
        lines = lines
            .with(&format!("{to}area"), &place.area)
            .with(&format!("{to}world"), world.unwrap_or_default())
            .with(&format!("{to}plots"), ids.join(" "));
    }
    match &work.ordered {
        Some(order) => lines.with("by", &order.plugin),
        None => lines,
    }
}

/// A player has come from one place to another; `None` if that is about no plot with an owner.
pub fn crossing(view: &View, by: u128, way: &str, [from, to]: [Option<Here>; 2]) -> Option<Lines> {
    let plot = |here: Option<Here>| {
        let here = here?;
        let Place::Plot(number) = here.place else {
            return None;
        };
        let area = view.area(here.area)?;
        Some((area, area.plots.get(number)?.id()))
    };
    let (left, entered) = (plot(from), plot(to));
    if from == to || (left.is_none() && entered.is_none()) {
        return None;
    }
    let mut lines = Lines::of("player", uuid::write(by)).with("way", way);
    for (key, plot) in [("left", left), ("entered", entered)] {
        if let Some((area, id)) = plot {
            lines = lines
                .with(key, id)
                .with(&format!("{key}-area"), &area.name)
                .with(&format!("{key}-world"), &area.world);
        }
    }
    Some(lines)
}

#[cfg(test)]
mod tests {
    use soulkit::pos::BlockPos;

    use super::*;
    use crate::flag::{self, Foreign, Kind, Reading, Value};
    use crate::grid::{Grid, Limits, Side};
    use crate::set::Plots;
    use crate::view::WorldKey;

    const KEY: WorldKey = WorldKey {
        index: 0,
        generation: 0,
    };

    /// Plots of ten blocks without roads: 0;0 and 1;0 are of player 1.
    fn town() -> View {
        let mut plots = Plots::new(Grid::new(10, 0, None).unwrap());
        for x in 0..2 {
            plots.insert(Plot::new(PlotId::new(x, 0), 1, 5)).unwrap();
        }
        let mut view = View::default();
        view.insert(Area::new("town", "world", plots)).unwrap();
        view.load(KEY, "world");
        view
    }

    fn told(old: &View, edit: impl FnOnce(&mut Area)) -> (View, Vec<String>) {
        let mut new = old.clone();
        let (number, _) = new.find("town").unwrap();
        edit(new.area_mut(number).unwrap());
        let told = changes(old, &new, 3, &Authors::default());
        (
            new,
            told.iter().map(|one| one.as_str().to_owned()).collect(),
        )
    }

    #[test]
    fn a_change_is_told_with_all_data_and_what_differs() {
        let (_, first) = told(&town(), |area| {
            let plot = area.plots.at(PlotId::new(0, 0)).unwrap();
            let edit = |plot: &mut Plot| {
                plot.members.put(2, Role::Trusted).unwrap();
                plot.members.set_everybody(Some(Role::Denied));
                let text = Value::parse(flag::GREETING.kind(), "Hi \\o/", &Reading::default());
                assert!(plot.flags.set(flag::GREETING, text.unwrap()));
            };
            area.plots.change(plot, edit).unwrap();
        });
        assert_eq!(
            first,
            ["change=changed\narea=town\nworld=world\nplot=0;0\n\
              differs=denied flag.greeting trusted\nplots=0;0\n\
              owners=00000000-0000-0000-0000-000000000001\n\
              trusted=00000000-0000-0000-0000-000000000002\nadded=\ndenied=*\nclaimed=5\n\
              flag.greeting=Hi \\\\o/\n"]
        );
    }

    #[test]
    fn a_change_of_a_plugin_names_it_whatever_is_told_with_it() {
        let old = town();
        let (number, _) = old.find("town").unwrap();
        let mut authors = Authors::default();
        let name = |view: &mut View, x, alias| {
            let area = view.area_mut(number).unwrap();
            let plot = area.plots.at(PlotId::new(x, 0)).unwrap();
            let edit = |plot: &mut Plot| plot.set_alias(Some(alias)).unwrap();
            area.plots.change(plot, edit).unwrap();
        };
        let by_plugin = |authors: &mut Authors, before: &View, x, alias| {
            let mut now = before.clone();
            name(&mut now, x, alias);
            authors.note(&"shop".into(), before, &mut now);
            now
        };
        // This one was refused in the end.
        by_plugin(&mut authors, &old, 1, "never");
        let mut first = by_plugin(&mut authors, &old, 0, "inn");
        // Somebody types, and only then others are told.
        name(&mut first, 1, "bar");
        // The next one comes while they are.
        let second = by_plugin(&mut authors, &first, 1, "pub");
        let mut told = |old: &View, new: &View| {
            let by = authors.take(new);
            let told = changes(old, new, 3, &by);
            let by = told.iter().map(|one| one.as_str().contains("\nby=shop\n"));
            by.collect::<Vec<_>>()
        };
        assert_eq!(told(&old, &first), [true, false]);
        assert_eq!(told(&first, &second), [true]);
        assert_eq!(authors, Authors::default());
    }

    #[test]
    fn hidden_flags_of_other_plugins_are_not_told() {
        let mut old = town();
        let flag = |name: &str, is_hidden| Foreign {
            name: name.into(),
            kind: Kind::Whole,
            default: None,
            help: "".into(),
            is_hidden,
        };
        old.foreign_mut()
            .add("shop", [flag("tax", false), flag("data", true)]);
        let set = |all: &'static [(&str, &str)]| {
            told(&old, |area| {
                let plot = area.plots.at(PlotId::new(0, 0)).unwrap();
                let edit = |plot: &mut Plot| {
                    plot.edit_more(|more| {
                        for (name, text) in all {
                            more.set_foreign(name, Some(text)).unwrap();
                        }
                    });
                };
                area.plots.change(plot, edit).unwrap();
            })
            .1
        };
        assert_eq!(set(&[("data", "1"), ("gone", "2")]), [""; 0]);
        let told = set(&[("data", "1"), ("tax", " 07")]);
        assert!(told[0].contains("\ndiffers=flag.tax\n"));
        assert!(told[0].ends_with("\nflag.tax=7\n") && !told[0].contains("data"));
    }

    #[test]
    fn joined_and_parted_plots_say_where_they_went() {
        let old = town();
        let heads = |told: &[String]| -> Vec<String> {
            let head = |text: &String| {
                let mut lines = text.lines();
                let is_said = |line: &&str| {
                    ["change=", "plot=", "into=", "from=", "differs="]
                        .iter()
                        .any(|key| line.starts_with(key))
                };
                lines.by_ref().filter(is_said).collect::<Vec<_>>().join(" ")
            };
            told.iter().map(head).collect()
        };
        let (joined, said) = told(&old, |area| {
            area.plots.join(PlotId::new(0, 0), Side::East).unwrap();
        });
        assert_eq!(
            heads(&said),
            [
                "change=changed plot=0;0 differs=plots",
                "change=joined plot=1;0 into=0;0"
            ]
        );
        let (_, said) = told(&joined, |area| {
            let plot = area.plots.at(PlotId::new(0, 0)).unwrap();
            area.plots.unlink(plot).unwrap();
        });
        assert_eq!(
            heads(&said),
            [
                "change=changed plot=0;0 differs=plots",
                "change=parted plot=1;0 from=0;0"
            ]
        );
        let (_, said) = told(&old, |area| {
            let plot = area.plots.at(PlotId::new(1, 0)).unwrap();
            area.plots.remove(plot).unwrap();
            area.plots
                .insert(Plot::new(PlotId::new(5, 5), 1, 0))
                .unwrap();
        });
        assert_eq!(
            heads(&said),
            ["change=removed plot=1;0", "change=made plot=5;5"]
        );
    }

    #[test]
    fn one_text_stands_for_many() {
        let old = town();
        let (_, said) = told(&old, |area| {
            for x in 10..14 {
                area.plots
                    .insert(Plot::new(PlotId::new(x, 0), 1, 0))
                    .unwrap();
            }
        });
        let all = "change=all\narea=town\nworld=world\n";
        assert_eq!(said, [all]);
        let (closed, said) = told(&old, |area| area.is_open = false);
        assert_eq!(said, [all]);
        let (_, said) = told(&closed, |area| area.is_open = true);
        assert_eq!(said, [all]);
        // Nobody hears of what only the area's rules say.
        let (_, said) = told(&old, |area| area.rules = std::sync::Arc::default());
        assert_eq!(said, [""; 0]);
    }

    #[test]
    fn clusters_are_told_when_they_change() {
        let changed = |old: &View, edit: &dyn Fn(&mut Area)| {
            let mut new = old.clone();
            let (number, _) = new.find("town").unwrap();
            edit(new.area_mut(number).unwrap());
            let told = cluster_changes(old, &new);
            (new, told)
        };
        let limits = Limits::between(PlotId::new(0, 0), PlotId::new(3, 2));
        let (made, told) = changed(&town(), &|area| {
            area.add_cluster(Cluster::new("market", 1, limits)).unwrap();
        });
        let one = "00000000-0000-0000-0000-000000000001";
        let rest = format!("owner={one}\nfrom=0;0\nto=3;2\nhelpers=\n");
        assert_eq!(
            told[0].as_str(),
            format!("change=made\narea=town\nworld=world\ncluster=market\n{rest}invited=\nhome=\n")
        );
        let (invited, told) = changed(&made, &|area| {
            let mut cluster = area.cluster("market").unwrap().clone();
            cluster.invite(1).unwrap();
            cluster.invite(2).unwrap();
            assert!(area.set_cluster(&cluster));
        });
        assert_eq!(told.len(), 1);
        let text = told[0].as_str();
        assert!(text.contains("change=changed\n") && text.contains("differs=invited\n"));
        let (_, told) = changed(&invited, &|area| area.remove_cluster("market"));
        assert!(told[0].as_str().starts_with("change=removed\n"));
        assert_eq!(changed(&invited, &|_| ()).1, []);
    }

    #[test]
    fn a_step_names_the_plots_on_both_sides() {
        let view = town();
        let here = |x| view.here(KEY, BlockPos::new(x, 64, 0));
        // 1;1 begins at block 0, so 0;0 lies before it.
        let here_of = |id: PlotId| {
            let (_, area) = view.find("town").unwrap();
            let [x, z] = area.plots.grid().plot(id).min;
            view.here(KEY, BlockPos::new(x, 64, z))
        };
        let (one, two) = (here_of(PlotId::new(0, 0)), here_of(PlotId::new(1, 0)));
        let step = |from, to| {
            crossing(&view, 1, "walk", [from, to]).map(|lines| lines.as_str().to_owned())
        };
        assert_eq!(step(one, one), None);
        assert_eq!(step(here(500), None), None);
        assert_eq!(
            step(one, two).unwrap(),
            "player=00000000-0000-0000-0000-000000000001\nway=walk\nleft=0;0\nleft-area=town\n\
             left-world=world\nentered=1;0\nentered-area=town\nentered-world=world\n"
        );
        assert!(!step(one, None).unwrap().contains("entered"));
    }

    #[test]
    fn a_question_says_who_wants_what() {
        let view = town();
        let (_, area) = view.find("town").unwrap();
        let lines = ask("claim", None, area, PlotId::new(4, 4));
        assert_eq!(
            lines.with("cause", "a\nb").as_str(),
            "what=claim\nplayer=\narea=town\nworld=world\nplot=4;4\nowners=\ncause=a\\nb\n"
        );
    }
}
