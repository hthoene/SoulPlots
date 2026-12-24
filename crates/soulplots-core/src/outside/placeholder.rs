//! The placeholders `%soulplots_…%`: what other plugins show of plots. They have the names and
//! meanings players' scoreboards know from the original.
//!
//! A new one is a line in one of the tables here.

use soulkit::pos::BlockPos;

use crate::flag::{Flag, Kind};
use crate::grid::PlotId;
use crate::plot::{Plot, Role};
use crate::set::Place;
use crate::settings::Settings;
use crate::view::{Area, AreaNo, View, WorldKey};

/// Who is asked about, and what only the server knows. The closures answer from what is known
/// already, without waiting.
#[derive(Clone, Copy)]
#[expect(missing_debug_implementations, reason = "it holds closures")]
pub struct Asked<'a> {
    /// All areas.
    pub view: &'a View,
    /// The settings in force.
    pub settings: &'a Settings,
    /// The player; `None` where a text is for nobody in particular.
    pub player: Option<u128>,
    /// Where the player is, if they are in the game.
    pub at: Option<(WorldKey, BlockPos)>,
    /// The rest.
    pub server: &'a dyn Around,
}

/// What a placeholder needs of the server.
pub trait Around {
    /// The name of a player.
    fn name(&self, player: u128) -> Option<String>;

    /// Whether the player of the question may build where they are.
    fn may_build(&self) -> bool;

    /// How many plots they can have; `None` without a limit.
    fn most_plots(&self) -> Option<u32>;

    /// How many plots beyond that they can still have.
    fn grants(&self) -> u32;

    /// The id of the biome they are in, if it is known.
    fn biome(&self) -> Option<String>;

    /// The name of the world they are in.
    fn world(&self) -> Option<String>;
}

/// The value at the plot a player is in; `None` where there is nothing to say.
type OfPlot = fn(&Asked<'_>, &Here<'_>) -> Option<String>;
/// The value for a player.
type OfPlayer = fn(&Asked<'_>, u128) -> Option<String>;

/// Where a player is, in a plot with or without an owner.
struct Here<'a> {
    area: &'a Area,
    /// The id of the cell, also in a merged plot.
    id: PlotId,
    plot: Option<&'a Plot>,
}

/// Those about the plot a player is in, behind `currentplot_`.
const OF_PLOT: &[(&str, &str, OfPlot)] = &[
    ("alias", "Its name", |_, here| {
        here.plot?.alias().map(str::to_owned)
    }),
    (
        "owner",
        "Its owner, the one of the lowest id if there are several",
        |asked, here| {
            let plot = here.plot?;
            Some(match plot.owners().next() {
                Some(owner) => name(asked, owner),
                None => SERVER.to_owned(),
            })
        },
    ),
    ("owners", "All of its owners", |asked, here| {
        let plot = here.plot?;
        if plot.is_of_server() {
            return Some(SERVER.to_owned());
        }
        Some(names(asked, plot.owners()))
    }),
    (
        "members",
        "How many players are added or trusted",
        |_, here| {
            let plot = here.plot?;
            Some((count(plot, Role::Added) + count(plot, Role::Trusted)).to_string())
        },
    ),
    ("members_added", "How many players are added", |_, here| {
        Some(count(here.plot?, Role::Added).to_string())
    }),
    ("members_added_list", "Who is added", |asked, here| {
        Some(list(asked, here.plot?, Role::Added))
    }),
    (
        "members_trusted",
        "How many players are trusted",
        |_, here| Some(count(here.plot?, Role::Trusted).to_string()),
    ),
    ("members_trusted_list", "Who is trusted", |asked, here| {
        Some(list(asked, here.plot?, Role::Trusted))
    }),
    (
        "members_denied",
        "How many players are denied",
        |_, here| Some(count(here.plot?, Role::Denied).to_string()),
    ),
    ("members_denied_list", "Who is denied", |asked, here| {
        Some(list(asked, here.plot?, Role::Denied))
    }),
    (
        "can_build",
        "Whether the player may build here: `true` or `false`",
        |asked, _| Some(asked.server.may_build().to_string()),
    ),
    (
        "xy",
        "Its id, such as `1;2`; of a merged plot the lowest one",
        |_, here| Some(here.base().to_string()),
    ),
    ("x", "The first number of this id", |_, here| {
        Some(here.base().x.to_string())
    }),
    ("y", "The second number of this id", |_, here| {
        Some(here.base().z.to_string())
    }),
    (
        "abs_xy",
        "The id of that part of a merged plot the player is in",
        |_, here| Some(here.id.to_string()),
    ),
    ("abs_x", "The first number of this id", |_, here| {
        Some(here.id.x.to_string())
    }),
    ("abs_y", "The second number of this id", |_, here| {
        Some(here.id.z.to_string())
    }),
    (
        "rating",
        "The average of its ratings, such as `7.5`",
        |_, here| {
            let (sum, count) = here.plot?.more()?.points();
            (count > 0).then(|| format!("{:.1}", sum / f64::from(count)))
        },
    ),
    (
        "biome",
        "The biome the player is in. It follows a moment after they have reached another one",
        |asked, _| asked.server.biome(),
    ),
    (
        "size",
        "How many plots a merged one consists of",
        |_, here| Some(here.plot.map_or(1, |plot| plot.lots().len()).to_string()),
    ),
    (
        "cluster",
        "The name of the cluster it lies in",
        |_, here| Some(here.area.cluster_of(here.id)?.name.to_string()),
    ),
    (
        "creationdate",
        "When it was claimed, as the section `timeformat` of the settings writes it",
        |asked, here| Some(asked.settings.timeformat.write(here.plot?.claimed_ms)),
    ),
];

/// Those about a player.
const OF_PLAYER: &[(&str, &str, OfPlayer)] = &[
    (
        "world_name",
        "The name of the world they are in",
        |asked, _| asked.server.world(),
    ),
    (
        "allowed_plot_count",
        "How many plots they can have, `infinite` without a limit",
        |asked, _| {
            let most = asked.server.most_plots();
            Some(most.map_or_else(|| "infinite".to_owned(), |most| most.to_string()))
        },
    ),
    (
        "total_grants",
        "How many plots beyond that they can still claim",
        |asked, _| Some(asked.server.grants().to_string()),
    ),
];

/// Those that count plots. Behind each can stand `_this`, where the player is, or `_` and an area
/// or a world.
const COUNTS: &[(&str, &str, Count)] = &[
    (
        "has_plot",
        "Whether the player has a plot: `true` or `false`",
        Count::Has,
    ),
    (
        "plot_count",
        "How many plots the player has, each part of a merged one counted",
        Count::Lots,
    ),
    (
        "base_plot_count",
        "The same with a merged plot counted once",
        Count::Plots,
    ),
    (
        "server_plot_count",
        "How many plots have an owner, each part of a merged one counted",
        Count::AllLots,
    ),
    (
        "server_base_plot_count",
        "The same with a merged plot counted once",
        Count::AllPlots,
    ),
];

/// What names and meanings there are, for the reference.
pub fn about() -> Vec<(String, &'static str)> {
    let plot = OF_PLOT.iter();
    let plot = plot.map(|(name, about, _)| (format!("{PLOT}{name}"), *about));
    let flags = [
        (
            format!("{PLOT}{FLAG}<flag>"),
            "The value of a flag that holds on the plot",
        ),
        (
            format!("{PLOT}{LOCAL_FLAG}<flag>"),
            "The value of a flag if it is set on the plot itself",
        ),
    ];
    let player = OF_PLAYER
        .iter()
        .map(|(name, about, _)| ((*name).to_owned(), *about));
    let counts = COUNTS
        .iter()
        .map(|(name, about, _)| ((*name).to_owned(), *about));
    plot.chain(flags).chain(player).chain(counts).collect()
}

const PLOT: &str = "currentplot_";
const FLAG: &str = "flag_";
const LOCAL_FLAG: &str = "localflag_";
/// Stands for the owner of a plot of the server.
const SERVER: &str = "server";

/// What is counted.
#[derive(Clone, Copy, Debug)]
enum Count {
    Has,
    Lots,
    Plots,
    AllLots,
    AllPlots,
}

/// Where something is counted.
#[derive(Clone, Copy, Debug)]
enum Where<'a> {
    Everywhere,
    /// In the area the player is in, or in all of their world.
    This,
    /// In an area, or in all of a world.
    Named(&'a str),
}

/// One of the placeholders.
#[derive(Clone, Copy, Debug)]
pub struct Placeholder<'a>(What<'a>);

#[derive(Clone, Copy, Debug)]
enum What<'a> {
    Plot(OfPlot),
    Flag { flag: Flag, is_local: bool },
    Player(OfPlayer),
    Count(Count, Where<'a>),
}

impl<'a> Placeholder<'a> {
    /// The one with this name, given without `soulplots_`.
    pub fn find(name: &'a str) -> Option<Self> {
        if let Some(rest) = name.strip_prefix(PLOT) {
            let local = rest.strip_prefix(LOCAL_FLAG);
            if let Some(flag) = local.or_else(|| rest.strip_prefix(FLAG)) {
                let flag = Flag::find(flag).or_else(|| Flag::find(&flag.replace('_', "-")))?;
                let is_local = local.is_some();
                return Some(Self(What::Flag { flag, is_local }));
            }
            let found = OF_PLOT.iter().find(|(known, ..)| *known == rest);
            return found.map(|&(.., read)| Self(What::Plot(read)));
        }
        if let Some(&(.., read)) = OF_PLAYER.iter().find(|(known, ..)| *known == name) {
            return Some(Self(What::Player(read)));
        }
        COUNTS.iter().find_map(|&(known, _, count)| {
            let rest = name.strip_prefix(known)?;
            let place = match rest.strip_prefix('_') {
                None if rest.is_empty() => Where::Everywhere,
                Some("this") => Where::This,
                Some(place) if !place.is_empty() => Where::Named(place),
                _ => return None,
            };
            Some(Self(What::Count(count, place)))
        })
    }

    /// Its value, empty where there is nothing to say: on roads, and for whoever is not in the
    /// game.
    pub fn read(self, asked: &Asked<'_>) -> String {
        let value = match self.0 {
            What::Plot(read) => asked.here().and_then(|here| read(asked, &here)),
            What::Flag { flag, is_local } => asked
                .here()
                .and_then(|here| flag_value(&here, flag, is_local)),
            What::Player(read) => asked.player.and_then(|player| read(asked, player)),
            What::Count(count, place) => counted(asked, count, place),
        };
        value.unwrap_or_default()
    }
}

impl<'a> Asked<'a> {
    fn here(&self) -> Option<Here<'a>> {
        let (world, at) = self.at?;
        self.view.world(world)?.iter().find_map(|&area| {
            let area = self.view.area(area)?;
            let (id, place) = area.plots.find(at.x, at.z)?;
            let plot = match place {
                Place::Plot(number) => Some(area.plots.get(number)?),
                Place::Unowned(_) => None,
                Place::Road | Place::Outside => return None,
            };
            Some(Here { area, id, plot })
        })
    }

    /// Whether plots of an area count.
    fn counts(&self, (number, area): (AreaNo, &Area), place: Where<'_>) -> bool {
        match place {
            Where::Everywhere => true,
            Where::Named(name) => {
                area.name.eq_ignore_ascii_case(name) || area.world.eq_ignore_ascii_case(name)
            }
            Where::This => self.at.is_some_and(|(world, at)| {
                let here = self.view.here(world, at).map(|here| here.area);
                let all = self.view.world(world).unwrap_or_default();
                here.map_or_else(|| all.contains(&number), |here| here == number)
            }),
        }
    }
}

impl Here<'_> {
    fn base(&self) -> PlotId {
        self.plot.map_or(self.id, Plot::id)
    }
}

fn counted(asked: &Asked<'_>, count: Count, place: Where<'_>) -> Option<String> {
    let areas = asked.view.areas().filter(|area| asked.counts(*area, place));
    if let Count::AllLots | Count::AllPlots = count {
        let of = |(_, area): (AreaNo, &Area)| match count {
            Count::AllLots => area.plots.lots(),
            _ => area.plots.len(),
        };
        return Some(areas.map(of).sum::<usize>().to_string());
    }
    let player = asked.player?;
    let mut own = areas.flat_map(|(_, area)| area.plots.of(player));
    Some(match count {
        Count::Has => own.next().is_some().to_string(),
        Count::Plots => own.count().to_string(),
        _ => {
            let lots = own.flat_map(|(_, plot)| plot.lots());
            lots.filter(|lot| lot.owner() == player).count().to_string()
        }
    })
}

fn flag_value(here: &Here<'_>, flag: Flag, is_local: bool) -> Option<String> {
    let own = here.plot.and_then(|plot| plot.flags.get(flag));
    let value = own.or_else(|| {
        let of_area = here.area.rules.flags.flags();
        (!is_local).then(|| of_area.get(flag)).flatten()
    });
    value.map(|value| value.to_string()).or_else(|| {
        let is_known = !is_local && flag.kind() == Kind::Switch;
        is_known.then(|| flag.is_on_by_default().to_string())
    })
}

/// How many entries a list has, `*` included.
fn count(plot: &Plot, role: Role) -> usize {
    plot.members.list(role).len() + usize::from(plot.members.everybody() == Some(role))
}

fn list(asked: &Asked<'_>, plot: &Plot, role: Role) -> String {
    let named = names(asked, plot.members.list(role));
    match (plot.members.everybody() == Some(role), named.is_empty()) {
        (false, _) => named,
        (true, true) => "*".to_owned(),
        (true, false) => format!("*, {named}"),
    }
}

fn names(asked: &Asked<'_>, players: impl Iterator<Item = u128>) -> String {
    let all: Vec<_> = players.map(|player| name(asked, player)).collect();
    all.join(", ")
}

/// The name of a player, or the UUID if the server does not know it.
fn name(asked: &Asked<'_>, player: u128) -> String {
    let name = asked.server.name(player);
    name.unwrap_or_else(|| soulkit::uuid::write(player))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag::{self, Value};
    use crate::grid::{Grid, Limits, Side};
    use crate::plot::Rating;
    use crate::set::Plots;
    use crate::view::Cluster;

    const KEY: WorldKey = WorldKey {
        index: 0,
        generation: 0,
    };

    struct Anna;

    impl Around for Anna {
        fn name(&self, player: u128) -> Option<String> {
            Some(
                ["", "Anna", "Ben"]
                    .get(usize::try_from(player).unwrap())?
                    .to_string(),
            )
        }

        fn may_build(&self) -> bool {
            true
        }

        fn most_plots(&self) -> Option<u32> {
            Some(4)
        }

        fn grants(&self) -> u32 {
            2
        }

        fn biome(&self) -> Option<String> {
            Some("minecraft:plains".to_owned())
        }

        fn world(&self) -> Option<String> {
            Some("world".to_owned())
        }
    }

    /// Two worlds with plots of ten blocks. In the first one Anna has 1;1 with 2;1 and 5;5.
    fn town() -> View {
        let grid = Grid::new(10, 4, None).unwrap();
        let mut plots = Plots::new(grid);
        for (x, z, owner) in [(1, 1, 1), (2, 1, 1), (5, 5, 1), (3, 3, 2)] {
            plots
                .insert(Plot::new(PlotId::new(x, z), owner, 0))
                .unwrap();
        }
        plots.join(PlotId::new(1, 1), Side::East).unwrap();
        let plot = plots.at(PlotId::new(1, 1)).unwrap();
        let edit = |plot: &mut Plot| {
            plot.members.put(2, Role::Added).unwrap();
            plot.members.put(9, Role::Trusted).unwrap();
            plot.members.set_everybody(Some(Role::Denied));
            assert!(plot.flags.set(flag::PVP, Value::Switch(true)));
            plot.edit_more(|more| {
                for points in [[8], [7]] {
                    let player = points[0].into();
                    let points = points.into();
                    more.ratings.push(Rating { player, points });
                }
            });
        };
        plots.change(plot, edit).unwrap();
        plots
            .change(plot, |plot| plot.set_alias(Some("castle")))
            .unwrap()
            .unwrap();
        let mut other = Plots::new(grid);
        other.insert(Plot::new(PlotId::new(1, 1), 1, 0)).unwrap();
        let mut view = View::default();
        let mut world = Area::new("world", "world", plots);
        let limits = Limits::between(PlotId::new(2, 1), PlotId::new(3, 3));
        world
            .add_cluster(Cluster::new("market", 1, limits))
            .unwrap();
        view.insert(world).unwrap();
        view.insert(Area::new("far:one", "far", other)).unwrap();
        view.load(KEY, "world");
        view
    }

    fn value(view: &View, name: &str, x: i32) -> String {
        let asked = Asked {
            view,
            settings: &Settings::default(),
            player: Some(1),
            at: Some((KEY, BlockPos::new(x, 64, 5))),
            server: &Anna,
        };
        let placeholder = Placeholder::find(name).unwrap_or_else(|| panic!("no {name}"));
        placeholder.read(&asked)
    }

    #[test]
    fn a_plot_is_described_where_the_player_is() {
        let view = town();
        for (name, expected) in [
            ("alias", "castle"),
            ("owner", "Anna"),
            ("owners", "Anna"),
            ("members", "2"),
            ("members_added", "1"),
            ("members_added_list", "Ben"),
            ("members_trusted", "1"),
            (
                "members_trusted_list",
                "00000000-0000-0000-0000-000000000009",
            ),
            ("members_denied", "1"),
            ("members_denied_list", "*"),
            ("can_build", "true"),
            ("xy", "1;1"),
            ("x", "1"),
            ("y", "1"),
            ("abs_xy", "2;1"),
            ("abs_x", "2"),
            ("abs_y", "1"),
            ("rating", "7.5"),
            ("biome", "minecraft:plains"),
            ("size", "2"),
            ("cluster", "market"),
            ("creationdate", "01/01/1970 00:00"),
            ("flag_pvp", "true"),
            ("flag_leaf_decay", "true"),
            ("localflag_pvp", "true"),
            ("localflag_leaf-decay", ""),
        ] {
            // Block 20 lies in 2;1.
            assert_eq!(
                value(&view, &format!("currentplot_{name}"), 20),
                expected,
                "{name}"
            );
        }
        // 4;1 has no owner, and block 1 is road.
        let at = |name: &str, x| value(&view, &format!("currentplot_{name}"), x);
        assert_eq!(
            [at("xy", 48), at("owner", 48), at("size", 48)],
            ["4;1", "", "1"]
        );
        assert_eq!(
            [at("xy", 0), at("can_build", 0), at("flag_pvp", 0)],
            [""; 3]
        );
    }

    #[test]
    fn plots_are_counted_everywhere_here_or_in_a_world() {
        let view = town();
        for (name, expected) in [
            ("has_plot", "true"),
            ("plot_count", "4"),
            ("plot_count_this", "3"),
            ("plot_count_far", "1"),
            ("plot_count_FAR:one", "1"),
            ("base_plot_count", "3"),
            ("base_plot_count_world", "2"),
            ("has_plot_nowhere", "false"),
            ("server_plot_count", "5"),
            ("server_base_plot_count_world", "3"),
            ("allowed_plot_count", "4"),
            ("total_grants", "2"),
            ("world_name", "world"),
        ] {
            assert_eq!(value(&view, name, 20), expected, "{name}");
        }
    }

    #[test]
    fn unknown_names_are_left_to_others() {
        for name in [
            "",
            "currentplot_",
            "currentplot_flag_none",
            "plot_counts",
            "has_plot_",
        ] {
            assert!(Placeholder::find(name).is_none(), "{name}");
        }
        assert!(
            about()
                .iter()
                .all(|(name, _)| { name.contains('<') || Placeholder::find(name).is_some() })
        );
    }
}
