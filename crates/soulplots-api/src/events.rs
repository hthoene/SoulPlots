//! What SoulPlots tells on its own.

use std::collections::BTreeMap;

use soulkit_api::sdk::Uuid;
use soulkit_api::sdk::calls::Data;
use soulkit_api::{Event, Lines, Unknown, Value, Wrong, record, words};

use crate::plot::{Home, Plot};

record! {
    /// Something is about to happen to a plot or a cluster, and SoulPlots permits it.
    #[non_exhaustive]
    pub struct Asked {
        /// What: `claim`, `clear`, `flag`, `trust` and so on.
        what: String,
        /// The player who wants it, or whom a plugin claims a plot for. `None` for the console and for
        /// other calls.
        player: Option<Uuid>,
        /// The id of the plugin that wants it. `None` for commands.
        by: Option<String>,
        /// The name of the area.
        area: String,
        /// The name of the world.
        world: String,
        /// The plot, the lowest id of a merged one. `None` if it is about a cluster.
        plot: Option<String>,
        /// Its owners.
        owners: Vec<Uuid>,
        /// What else there is to say, by its key: `flag` and `value`, `players`, `to`, `cluster`.
        more: BTreeMap<String, String>,
    }
}

record! {
    /// The file with the plots was written, or could not be.
    #[non_exhaustive]
    pub struct Saved {
        /// Whether the plots of all areas are on the disk, as they were a moment ago.
        saved: bool,
        /// Why not.
        text: Option<String>,
    }
}

impl Saved {
    /// The file was written, or could not be for this reason.
    pub const fn new(text: Option<String>) -> Self {
        let saved = text.is_none();
        Self { saved, text }
    }
}

/// The plots were saved, or could not be. It has fields and no other name.
pub const SAVED: Event<Saved> = Event::new(
    "soulplots:saved",
    "The file with the plots of all areas was written, or could not be. The second is told once and \
     not for each attempt.",
);

words! {
    /// What has become of a plot.
    pub enum What {
        /// Somebody has claimed it.
        Made = "made",
        /// Something about it is different.
        Changed = "changed",
        /// Nobody owns it any more; what is told of it is the last there was.
        Removed = "removed",
        /// It is a part of another one now.
        Joined = "joined",
        /// It was a part of another one.
        Parted = "parted",
        /// The whole area was read or has gone, or very many plots have changed at once. No plot is
        /// named: ask for those that matter.
        All = "all",
    }
}

record! {
    /// Plots have changed.
    #[non_exhaustive]
    pub struct PlotChanged {
        /// What has become of it.
        change: What,
        /// The name of the area.
        area: String,
        /// The name of the world.
        world: String,
        /// With `changed`: what is different, by the keys `owners`, `trusted`, `alias`, `flag.pvp` and so
        /// on.
        differs: Vec<String>,
        /// The id of the plugin that has changed it. `None` for commands and files.
        by: Option<String>,
        /// With `joined`: the plot it is a part of now. With `parted`: the one it was a part of.
        other: Option<String>,
        /// The plot, unless it is about all of them.
        plot: Option<Plot>,
    }
}

record! {
    /// Where one arrives at a cluster.
    pub struct Arrival {
        /// x, counted from the first block of the plot `from`.
        x: f64,
        /// The height in the world.
        y: f64,
        /// z, counted like x.
        z: f64,
    }
}

record! {
    /// A cluster has changed: a rectangle of plots in which only invited players claim.
    #[non_exhaustive]
    pub struct ClusterChanged {
        /// What has become of it: `made`, `changed` or `removed`, with the last there was.
        change: What,
        /// The name of the area.
        area: String,
        /// The name of the world.
        world: String,
        /// Its name.
        cluster: String,
        /// With `changed`: which of the fields below are different.
        differs: Vec<String>,
        /// Whose it is.
        owner: Uuid,
        /// The plot at its lowest end.
        from: String,
        /// The plot at its highest end.
        to: String,
        /// Who helps the owner.
        helpers: Vec<Uuid>,
        /// Who may claim in it.
        invited: Vec<Uuid>,
        /// Where one arrives, if somebody has chosen a place.
        home: Option<Arrival>,
    }
}

record! {
    /// A work on the ground of a plot is done.
    #[non_exhaustive]
    pub struct Worked {
        /// Which: `clear`, `delete`, `merge`, `paste` and so on.
        work: String,
        /// The player who wanted it.
        player: Option<Uuid>,
        /// The id of the plugin that has ordered it.
        by: Option<String>,
        /// The name of the area.
        area: String,
        /// The name of the world.
        world: String,
        /// The ids of all parts it was about.
        plots: Vec<String>,
        /// With `copy`, `move` and `swap`: the name of the other area.
        to_area: Option<String>,
        /// The ids of all parts there.
        to_plots: Vec<String>,
    }
}

words! {
    /// How a player comes from one place to another.
    pub enum Way {
        /// On foot, swimming, flying.
        Walk = "walk",
        /// On or in something.
        Ride = "ride",
        /// By a teleport or a portal.
        Teleport = "teleport",
        /// After dying.
        Respawn = "respawn",
    }
}

record! {
    /// A plot with an owner that a player leaves or enters.
    #[non_exhaustive]
    pub struct Spot {
        /// The name of the area.
        area: String,
        /// The name of the world.
        world: String,
        /// Its id, the lowest one of a merged plot.
        plot: String,
    }
}

record! {
    /// A player has come to a plot or left one.
    #[non_exhaustive]
    pub struct Crossing {
        /// Who.
        player: Uuid,
        /// How.
        way: Way,
        /// The plot they come from, if it has an owner.
        left: Option<Spot>,
        /// The plot they are on now, if it has an owner.
        entered: Option<Spot>,
    }
}

/// Something is about to happen to a plot. Whoever cancels it keeps it from happening. The plugin that
/// causes it with a call does not hear it.
pub const ASK: Event<Asked> = Event::of_lines(
    "soulplots:ask",
    "Something is about to happen to a plot. Cancelling keeps it from happening.",
    asked,
)
.and_fields("soulplots:ask-fields");

/// Plots have changed, a moment ago. The plugin that has changed them hears it as well.
pub const PLOT: Event<PlotChanged> =
    Event::of_lines("soulplots:plot", "Plots have changed.", changed)
        .and_fields("soulplots:plot-fields");

/// Clusters have changed, a moment ago. [`What::All`] of [`PLOT`] stands for those of the area as well.
pub const CLUSTER: Event<ClusterChanged> = Event::of_lines(
    "soulplots:cluster",
    "Clusters have changed.",
    cluster_changed,
)
.and_fields("soulplots:cluster-fields");

/// A work on the ground of a plot is done.
pub const GROUND: Event<Worked> = Event::of_lines(
    "soulplots:ground",
    "A work on the ground of a plot is done.",
    worked,
)
.and_fields("soulplots:ground-fields");

/// A player has come to a plot or left one.
pub const CROSSED: Event<Crossing> = Event::of_lines(
    "soulplots:crossed",
    "A player has come to a plot or left one.",
    crossing,
)
.and_fields("soulplots:crossed-fields");

/// What every question says, so not under [`Asked::more`].
const USUAL: &[&str] = &["what", "player", "by", "area", "world", "plot", "owners"];

fn asked(lines: &Lines<'_>) -> Result<Asked, Wrong> {
    let more = lines.iter().filter(|(key, _)| !USUAL.contains(key));
    Ok(Asked {
        what: lines.need("what")?,
        player: player(lines)?,
        by: lines.get("by"),
        area: lines.need("area")?,
        world: lines.need("world")?,
        plot: lines.get("plot"),
        owners: people(lines, "owners")?,
        more: more.map(|(key, value)| (key.to_owned(), value)).collect(),
    })
}

fn changed(lines: &Lines<'_>) -> Result<PlotChanged, Wrong> {
    let (area, world) = (lines.need("area")?, lines.need("world")?);
    let plot = lines.get("plot");
    let plot = plot.map(|id| told(lines, Plot::new(&*area, &*world, id)));
    Ok(PlotChanged {
        change: What::from(lines.need("change")?.as_str()),
        differs: words(lines, "differs"),
        by: lines.get("by"),
        other: lines.get("into").or_else(|| lines.get("from")),
        plot: plot.transpose()?,
        area,
        world,
    })
}

fn told(lines: &Lines<'_>, plot: Plot) -> Result<Plot, Wrong> {
    let number = |key: &str| {
        let number = lines.get(key).map(|text| text.parse::<i64>());
        let number = number.transpose();
        number.map_err(|_| Wrong::new("it is no whole number").within(key))
    };
    let home = home(lines)?.map(|[x, y, z]| Home {
        x,
        y,
        z,
        yaw: 0.0,
        pitch: 0.0,
    });
    let flags = lines.behind("flag.");
    Ok(Plot {
        plots: words(lines, "plots"),
        owned: true,
        owners: people(lines, "owners")?,
        trusted: people(lines, "trusted")?,
        added: people(lines, "added")?,
        denied: people(lines, "denied")?,
        claimed: number("claimed")?,
        alias: lines.get("alias"),
        home,
        ratings: number("ratings")?.map_or(0, |count| u32::try_from(count).unwrap_or(0)),
        flags: flags
            .map(|(flag, value)| (flag.to_owned(), value))
            .collect(),
        ..plot
    })
}

/// The numbers of the line `home`, which can be missing or empty.
fn home(lines: &Lines<'_>) -> Result<Option<[f64; 3]>, Wrong> {
    let Some(text) = lines.get("home").filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    let numbers: Result<Vec<f64>, _> = text.split(',').map(str::parse).collect();
    match numbers.as_deref() {
        Ok(&[x, y, z]) => Ok(Some([x, y, z])),
        _ => Err(Wrong::new("it is no place x,y,z").within("home")),
    }
}

fn cluster_changed(lines: &Lines<'_>) -> Result<ClusterChanged, Wrong> {
    let owner = people(lines, "owner")?.into_iter().next();
    Ok(ClusterChanged {
        change: What::from(lines.need("change")?.as_str()),
        area: lines.need("area")?,
        world: lines.need("world")?,
        cluster: lines.need("cluster")?,
        differs: words(lines, "differs"),
        owner: owner.ok_or_else(|| Wrong::new("it is missing").within("owner"))?,
        from: lines.need("from")?,
        to: lines.need("to")?,
        helpers: people(lines, "helpers")?,
        invited: people(lines, "invited")?,
        home: home(lines)?.map(|[x, y, z]| Arrival { x, y, z }),
    })
}

fn worked(lines: &Lines<'_>) -> Result<Worked, Wrong> {
    Ok(Worked {
        work: lines.need("work")?,
        player: player(lines)?,
        by: lines.get("by"),
        area: lines.need("area")?,
        world: lines.need("world")?,
        plots: words(lines, "plots"),
        to_area: lines.get("to-area"),
        to_plots: words(lines, "to-plots"),
    })
}

fn crossing(lines: &Lines<'_>) -> Result<Crossing, Wrong> {
    let spot = |key: &str| {
        let plot = lines.get(key);
        let spot = plot.map(|plot| {
            Ok::<_, Wrong>(Spot {
                area: lines.need(&format!("{key}-area"))?,
                world: lines.need(&format!("{key}-world"))?,
                plot,
            })
        });
        spot.transpose()
    };
    let who = player(lines)?;
    Ok(Crossing {
        player: who.ok_or_else(|| Wrong::new("it is missing").within("player"))?,
        way: Way::from(lines.need("way")?.as_str()),
        left: spot("left")?,
        entered: spot("entered")?,
    })
}

fn player(lines: &Lines<'_>) -> Result<Option<Uuid>, Wrong> {
    Ok(people(lines, "player")?.into_iter().next())
}

/// Everybody a line names, with commas between them.
fn people<T: Value>(lines: &Lines<'_>, key: &str) -> Result<Vec<T>, Wrong> {
    let all = lines.get(key).unwrap_or_default();
    let each = all.split(',').filter(|one| !one.is_empty());
    let read = |one: &str| T::read(&Data::from(one), Unknown::Skipped);
    let people: Result<_, _> = each.map(read).collect();
    people.map_err(|wrong| wrong.within(key))
}

fn words(lines: &Lines<'_>, key: &str) -> Vec<String> {
    let all = lines.get(key).unwrap_or_default();
    all.split_whitespace().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plot::Who;

    const ID: &str = "00000000-0000-0000-0000-000000000001";

    fn lines(text: &str) -> Lines<'_> {
        Lines::new(text.as_bytes()).unwrap()
    }

    #[test]
    fn events_are_read_from_their_lines() {
        let place = "area=plots\nworld=plots\nplot=1;2\n";
        let text =
            format!("what=flag\nplayer=\n{place}owners={ID}\nflag=pvp\nvalue=true\nby=my-shop\n");
        let ask = asked(&lines(&text)).unwrap();
        assert!(ask.player.is_none() && ask.owners.len() == 1);
        assert_eq!(ask.by.as_deref(), Some("my-shop"));
        assert_eq!((ask.more.len(), &*ask.more["value"]), (2, "true"));

        let text = format!(
            "change=changed\n{place}differs=alias flag.greeting\nplots=1;2 1;3\nowners={ID}\n\
             trusted=*,{ID}\nadded=\ndenied=\nclaimed=1700000000000\nalias=Inn\nhome=1.5,64,-2\n\
             ratings=3\nflag.greeting=Hi\\nyou\nby=my-shop\n"
        );
        let told = changed(&lines(&text)).unwrap();
        assert_eq!((told.change, told.differs.len()), (What::Changed, 2));
        assert_eq!(told.by.as_deref(), Some("my-shop"));
        let plot = told.plot.unwrap();
        assert!(plot.owned && plot.is_owner(Uuid::from_u128(1)));
        assert_eq!(plot.plots, ["1;2", "1;3"]);
        assert_eq!(plot.trusted[0], Who::Everybody);
        assert_eq!(plot.claimed, Some(1_700_000_000_000));
        assert_eq!((plot.home.unwrap().z, plot.ratings), (-2.0, 3));
        assert_eq!(plot.flags["greeting"], "Hi\nyou");

        let all = changed(&lines("change=all\narea=plots\nworld=plots\n")).unwrap();
        assert!(all.plot.is_none() && all.change == What::All);

        let text = format!("player={ID}\nway=walk\nentered=1;2\nentered-area=a\nentered-world=b\n");
        let step = crossing(&lines(&text)).unwrap();
        assert!(step.left.is_none() && step.way == Way::Walk);
        assert_eq!(step.entered.unwrap().plot, "1;2");

        let text = format!(
            "change=changed\narea=a\nworld=b\ncluster=town\ndiffers=invited home\nowner={ID}\nfrom=0;0\n\
             to=2;3\nhelpers=\ninvited={ID}\nhome=1.5,64,-2\n"
        );
        let told = cluster_changed(&lines(&text)).unwrap();
        assert_eq!((told.change, told.differs.len()), (What::Changed, 2));
        assert_eq!((told.to.as_str(), told.invited.len()), ("2;3", 1));
        assert_eq!(told.home.unwrap().z, -2.0);
        let text = text.replace("home=1.5,64,-2", "home=");
        assert!(cluster_changed(&lines(&text)).unwrap().home.is_none());

        let wrong = worked(&lines(
            "work=clear\nplayer=Kim\narea=a\nworld=b\nplots=1;2\n",
        ));
        assert_eq!(wrong.unwrap_err().field(), "player");
    }
}
