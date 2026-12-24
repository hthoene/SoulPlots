//! Turns the tables of the original into plots.
//!
//! **Two of its tables have each other's names.** `plot_helpers` holds the trusted players, and
//! `plot_trusted` those who are only added. [`MEMBERS`] is the one place that knows.

use std::collections::BTreeMap;
use std::io::{Read, Seek};

use soulkit::message::Message;
use soulkit::uuid;

use super::sqlite::Database;
use super::{Cell, Losses};
use crate::flag;
use crate::flag::{Flag, ForeignFlags, Reading, Unread, Value};
use crate::grid::{Grid, Limits, PlotId, Side, Sides};
use crate::plot::{Comment, Home, Inbox, Lot, MAX_COMMENTS, MAX_MEMBERS, More, Plot, Rating, Role};
use crate::profile::{Personal, Profile};
use crate::set::ChangeError;
use crate::view::{AreaNo, Cluster, View};

/// Which table holds whom, the strongest role last.
const MEMBERS: [(&str, Role); 3] = [
    ("plot_trusted", Role::Added),
    ("plot_helpers", Role::Trusted),
    ("plot_denied", Role::Denied),
];
/// Stands for everybody in these tables.
const EVERYBODY: u128 = 0x0000_0001_0001_0003_0003_0000_0000_0007;
/// The sides a plot is joined at, by their bits.
const SIDES: [(i64, Side); 4] = [
    (8, Side::North),
    (4, Side::East),
    (2, Side::South),
    (1, Side::West),
];
/// What players turn on or off, and what the entry says about ours: whether it is on.
const SWITCHES: [(&str, Personal, bool); 6] = [
    ("chat", Personal::Chat, true),
    ("chatspy", Personal::ChatSpy, true),
    ("disabletime", Personal::Time, false),
    ("disabletitles", Personal::Titles, false),
    ("ignoreExpireTask", Personal::ClearConfirmation, false),
    ("worldedit", Personal::WorldEdit, true),
];

/// Values that mean the same as no value.
const NOTHING: [(Flag, &str); 2] = [(flag::TIME, "-1"), (flag::WEATHER, "off")];

/// What else there is in the file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// What is kept of players.
    pub players: BTreeMap<u128, Profile>,
    /// How many clusters were put in.
    pub clusters: usize,
    /// What does not come over.
    pub lost: Losses,
}

/// A plot as the tables have it.
struct Old {
    /// Its number in the tables, which ascends.
    number: i64,
    area: AreaNo,
    plot: Plot,
    joins: Sides,
    alias: Option<String>,
    /// Values this version cannot read.
    unread: Vec<Unread>,
}

/// All of them, while one table after the other is read.
struct Tables<'a, R> {
    database: &'a mut Database<R>,
    /// Stands in front of the names of all tables.
    prefix: &'a str,
    view: &'a View,
    plots: Vec<Old>,
    found: Found,
}

/// Reads the plots of all areas there are, and puts them in where no other plot is. `categories` is
/// how many things a rating of the original was about, 0 if it was one number.
pub fn read<R: Read + Seek>(
    database: &mut Database<R>,
    prefix: &str,
    view: &mut View,
    categories: usize,
    reading: &Reading<'_>,
) -> Result<Found, Message> {
    if !database.has(&format!("{prefix}plot")) {
        return Err(Message::new("import.database.no-plots").arg(prefix));
    }
    let mut tables = Tables {
        database,
        prefix,
        view,
        plots: Vec::new(),
        found: Found::default(),
    };
    tables.plots()?;
    tables.settings()?;
    tables.members()?;
    tables.flags(reading)?;
    tables.ratings(categories)?;
    tables.comments()?;
    tables.players()?;
    let clusters = tables.clusters()?;
    let Tables {
        plots, mut found, ..
    } = tables;
    join(view, plots, &mut found.lost);
    for (area, cluster) in clusters {
        let Some(area) = view.area_mut(area) else {
            continue;
        };
        if area.clusters.iter().all(|own| own.name != cluster.name) {
            let all = area.clusters.iter().cloned();
            area.clusters = all.chain([cluster]).collect();
            found.clusters += 1;
        }
    }
    Ok(found)
}

impl<R: Read + Seek> Tables<'_, R> {
    fn plots(&mut self) -> Result<(), Message> {
        let table = format!("{}plot", self.prefix);
        let columns = [
            "id",
            "world",
            "plot_id_x",
            "plot_id_z",
            "owner",
            "timestamp",
        ];
        let (view, plots, lost) = (self.view, &mut self.plots, &mut self.found.lost);
        self.database
            .read(&table, columns, |[number, area, x, z, owner, claimed]| {
                let whole = |cell: Cell<'_>| cell.whole().and_then(|x| i32::try_from(x).ok());
                let name = area.text().unwrap_or_default().replacen(';', ":", 1);
                let (Some(number), Some(x), Some(z)) = (number.whole(), whole(x), whole(z)) else {
                    lost.say(&name, Message::new("import.plot.unreadable"));
                    return;
                };
                let id = PlotId::new(x, z);
                let Some((area, _)) = view.find(&name) else {
                    lost.at(&name, id, Message::new("import.plot.no-area"));
                    return;
                };
                let Some(owner) = owner.text().and_then(uuid::read) else {
                    lost.at(&name, id, Message::new("import.plot.no-owner"));
                    return;
                };
                plots.push(Old {
                    number,
                    area,
                    plot: Plot::new(id, owner, moment(claimed).unwrap_or_default()),
                    joins: Sides::NONE,
                    alias: None,
                    unread: Vec::new(),
                });
            })?;
        // Two with one id: the one that is there longer.
        self.plots
            .sort_by_key(|old| (old.area, old.plot.id(), old.number));
        self.plots.dedup_by(|later, first| {
            let is_same = later.area == first.area && later.plot.id() == first.plot.id();
            if is_same {
                let what = Message::new("import.plot.twice");
                lost.at(name(view, first.area), first.plot.id(), what);
            }
            is_same
        });
        self.plots.sort_by_key(|old| old.number);
        Ok(())
    }

    /// Goes through a table with a column that names the plot.
    fn each<const N: usize>(
        &mut self,
        table: &str,
        plot: &str,
        columns: [&str; N],
        mut edit: impl FnMut(&mut Old, [Cell<'_>; N]) -> Option<Message>,
    ) -> Result<(), Message> {
        let table = format!("{}{table}", self.prefix);
        let (view, plots, lost) = (self.view, &mut self.plots, &mut self.found.lost);
        // Both are read at once, so that a row is gone through only one time.
        let mut numbers = Vec::new();
        self.database
            .read(&table, [plot], |[plot]| numbers.push(plot.whole()))?;
        let mut numbers = numbers.into_iter();
        self.database.read(&table, columns, |cells| {
            let number = numbers.next().flatten();
            let at = number.and_then(|number| {
                let at = plots.binary_search_by_key(&number, |old| old.number);
                at.ok()
            });
            // Rows of plots that are gone mean nothing in the original either.
            let Some(old) = at.map(|at| &mut plots[at]) else {
                return;
            };
            if let Some(what) = edit(old, cells) {
                lost.at(name(view, old.area), old.plot.id(), what);
            }
        })
    }

    fn settings(&mut self) -> Result<(), Message> {
        let columns = ["alias", "position", "merged"];
        self.each(
            "plot_settings",
            "plot_plot_id",
            columns,
            |old, [alias, position, merged]| {
                let alias = alias.text().filter(|alias| !alias.is_empty());
                old.alias = alias.map(str::to_owned);
                let merged = merged.whole().unwrap_or_default();
                let sides = SIDES.iter().filter(|(bit, _)| merged & bit != 0);
                old.joins = sides.fold(Sides::NONE, |all, (_, side)| all.with(*side));
                let position = position.text().unwrap_or_default().trim();
                if position.is_empty() || position.eq_ignore_ascii_case("default") {
                    return None;
                }
                let home = home(position);
                if home.is_some() {
                    old.plot.edit_more(|more| more.home = home);
                    return None;
                }
                Some(Message::new("import.plot.home").arg(position))
            },
        )
    }

    fn members(&mut self) -> Result<(), Message> {
        for (table, role) in MEMBERS {
            self.each(table, "plot_plot_id", ["user_uuid"], |old, [player]| {
                let Some(player) = player.text().and_then(uuid::read) else {
                    return Some(Message::new("import.plot.member"));
                };
                let owner = old.plot.lots()[0].owner();
                let members = &mut old.plot.members;
                if player == EVERYBODY {
                    members.set_everybody(Some(role));
                    return None;
                }
                // The original counts an owner as an owner, whatever its lists say.
                if owner == player {
                    return None;
                }
                let before = members.named(player);
                if members.put(player, role).is_err() {
                    return Some(Message::new("member.too-long").arg(MAX_MEMBERS.to_string()));
                }
                (before == Some(Role::Trusted) && role == Role::Denied)
                    .then(|| Message::new("import.plot.denied").arg(uuid::write(player)))
            })?;
        }
        Ok(())
    }

    fn flags(&mut self, reading: &Reading<'_>) -> Result<(), Message> {
        let columns = ["flag", "value"];
        self.each("plot_flags", "plot_id", columns, |old, [name, value]| {
            let name = name.text().filter(|name| !name.is_empty())?;
            let number = value.whole().map(|number| number.to_string());
            let text = value.text().or(number.as_deref()).unwrap_or_default();
            let Some(flag) = Flag::find(name) else {
                old.plot
                    .edit_more(|more| more.keep_foreign(name, Some(text)));
                return Some(Message::new("import.plot.flag").arg(name));
            };
            if NOTHING
                .iter()
                .any(|(own, usual)| *own == flag && usual.eq_ignore_ascii_case(text))
            {
                return None;
            }
            let mut read = Value::parse(flag.kind(), text, reading);
            // The original counts seconds here, and milliseconds everywhere else.
            if let (flag::DONE, Ok(Value::Moment(at))) = (flag, &mut read) {
                *at = at.saturating_mul(1000);
            }
            if read.is_ok_and(|value| old.plot.flags.set(flag, value)) {
                return None;
            }
            old.unread.push(Unread {
                name: name.into(),
                text: text.into(),
            });
            Some(Message::new("import.plot.flag-value").arg(name).arg(text))
        })?;
        for old in &mut self.plots {
            old.plot.flags.set_unread(std::mem::take(&mut old.unread));
        }
        Ok(())
    }

    fn ratings(&mut self, categories: usize) -> Result<(), Message> {
        let columns = ["player", "rating"];
        self.each(
            "plot_rating",
            "plot_plot_id",
            columns,
            |old, [player, rating]| {
                let player = player.text().and_then(uuid::read);
                let points = rating.whole().and_then(|rating| points(rating, categories));
                let (Some(player), Some(points)) = (player, points) else {
                    let rating = rating.whole().unwrap_or_default();
                    return Some(Message::new("import.plot.rating").arg(rating));
                };
                old.plot.edit_more(|more| {
                    more.ratings.retain(|rating| rating.player != player);
                    more.ratings.push(Rating { player, points });
                });
                None
            },
        )
    }

    fn comments(&mut self) -> Result<(), Message> {
        let table = format!("{}plot_comments", self.prefix);
        let columns = [
            "world",
            "hashcode",
            "inbox",
            "sender",
            "timestamp",
            "comment",
        ];
        let (view, plots, lost) = (self.view, &mut self.plots, &mut self.found.lost);
        let places = plots.iter().enumerate();
        let places: BTreeMap<_, _> = places
            .map(|(at, old)| ((old.area, old.plot.id()), at))
            .collect();
        let read = |[area, code, inbox, name, at, text]: [Cell<'_>; 6]| {
            let area = area.text()?.replacen(';', ":", 1);
            let id = plot_of(code.whole()?)?;
            let (number, _) = view.find(&area)?;
            let old = plots.get_mut(*places.get(&(number, id))?)?;
            let inbox = inbox.text()?;
            let to = [
                ("owner", Inbox::Owner),
                ("public", Inbox::Public),
                ("report", Inbox::Report),
            ];
            let to = to.iter().find(|(name, _)| inbox.eq_ignore_ascii_case(name));
            let Some((_, inbox)) = to else {
                let what = Message::new("import.plot.inbox").arg(inbox);
                lost.at(&area, id, what);
                return None;
            };
            let comment = Comment {
                inbox: *inbox,
                player: None,
                name: name.text().unwrap_or_default().into(),
                at_ms: at.whole().unwrap_or_default().saturating_mul(1000),
                text: text.text()?.into(),
            };
            old.plot
                .edit_more(|more| more.comment(comment, MAX_COMMENTS));
            Some(())
        };
        let mut read = read;
        // One about a plot nobody owns any more is not shown in the original either.
        self.database.read(&table, columns, |cells| {
            let _ = read(cells);
        })
    }

    fn players(&mut self) -> Result<(), Message> {
        let table = format!("{}player_meta", self.prefix);
        let found = &mut self.found;
        self.database
            .read(&table, ["uuid", "key", "value"], |[player, key, value]| {
                let player = player.text().and_then(uuid::read);
                let (Some(player), Some(key), Cell::Bytes(value)) = (player, key.text(), value)
                else {
                    return;
                };
                if key == "grantedPlots" {
                    let grants = value.first_chunk().map(|four| u32::from_be_bytes(*four));
                    if let Some(grants @ 1..=0x7FFF_FFFF) = grants {
                        found.players.entry(player).or_default().grants = grants;
                    }
                    return;
                }
                let name = key.strip_prefix("attrib_").unwrap_or(key);
                let switch = SWITCHES.iter().find(|(own, ..)| *own == name);
                if let Some((_, switch, is_on)) = switch {
                    let is_on = (value.first() == Some(&1)) == *is_on;
                    if is_on != switch.is_on_by_itself() {
                        found.players.entry(player).or_default().toggle(*switch);
                    }
                } else {
                    let what = Message::new("import.player-key").arg(key);
                    found.lost.say("", what);
                }
            })
    }

    fn clusters(&mut self) -> Result<Vec<(AreaNo, Cluster)>, Message> {
        let table = |name: &str| format!("{}cluster{name}", self.prefix);
        let (view, lost) = (self.view, &mut self.found.lost);
        let mut found: BTreeMap<i64, (AreaNo, Cluster)> = BTreeMap::new();
        let columns = [
            "id", "world", "owner", "pos1_x", "pos1_z", "pos2_x", "pos2_z",
        ];
        self.database.read(
            &table(""),
            columns,
            |[number, area, owner, ax, az, bx, bz]| {
                let name = area.text().unwrap_or_default().replacen(';', ":", 1);
                let ends = [ax, az, bx, bz].map(Cell::whole);
                let ends = ends.map(|end| end.and_then(|end| i32::try_from(end).ok()));
                let owner = owner.text().and_then(uuid::read);
                let (Some(number), Some(owner), [Some(ax), Some(az), Some(bx), Some(bz)]) =
                    (number.whole(), owner, ends)
                else {
                    lost.say(&name, Message::new("import.cluster.unreadable"));
                    return;
                };
                let Some((area, _)) = view.find(&name) else {
                    lost.say(&name, Message::new("import.cluster.no-area"));
                    return;
                };
                let limits = Limits::between(PlotId::new(ax, az), PlotId::new(bx, bz));
                let cluster = Cluster::new(&number.to_string(), owner, limits);
                found.insert(number, (area, cluster));
            },
        )?;
        let columns = ["cluster_id", "alias", "position"];
        self.database
            .read(&table("_settings"), columns, |[number, alias, position]| {
                let Some((area, cluster)) = number.whole().and_then(|at| found.get_mut(&at)) else {
                    return;
                };
                if let Some(alias) = alias.text().filter(|alias| !alias.is_empty()) {
                    cluster.name = alias.into();
                }
                let position = position.text().unwrap_or_default().trim();
                let is_set = !position.is_empty() && !position.eq_ignore_ascii_case("default");
                let grid = view.area(*area).map(|area| area.plots.grid());
                if let Some(grid) = grid.filter(|_| is_set) {
                    let home = home(position).filter(|home| cluster.has_inside(home, grid));
                    if home.is_none() {
                        let what = Message::new("import.cluster.home").arg(&*cluster.name);
                        lost.say(name(view, *area), what.arg(position));
                    }
                    cluster.home = home;
                }
            })?;
        for (which, is_helper) in [("_helpers", true), ("_invited", false)] {
            let columns = ["cluster_id", "user_uuid"];
            self.database
                .read(&table(which), columns, |[number, player]| {
                    let Some((area, cluster)) = number.whole().and_then(|at| found.get_mut(&at))
                    else {
                        return;
                    };
                    let player = player.text().and_then(uuid::read);
                    // Nobody has the number 0, and there is no list for everybody.
                    let Some(player) = player.filter(|player| ![0, EVERYBODY].contains(player))
                    else {
                        let what = Message::new("import.cluster.member").arg(&*cluster.name);
                        lost.say(name(view, *area), what);
                        return;
                    };
                    let list = if is_helper {
                        &mut cluster.helpers
                    } else {
                        &mut cluster.invited
                    };
                    if !list.contains(&player) {
                        list.push(player);
                    }
                })?;
        }
        Ok(found.into_values().collect())
    }
}

fn name(view: &View, area: AreaNo) -> &str {
    view.area(area).map_or("", |area| &area.name)
}

/// Milliseconds since 1970, from a number or from a date as `SQLite` writes it by itself.
fn moment(cell: Cell<'_>) -> Option<i64> {
    if let Some(number) = cell.whole() {
        return Some(number);
    }
    let mut numbers = cell.text()?.split(['-', ' ', ':', 'T', '.']);
    let mut next = || numbers.next().and_then(|part| part.parse::<i64>().ok());
    let (year, month, day) = (next()?, next()?, next()?);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let time = [next(), next(), next()].map(Option::unwrap_or_default);
    // Years begin in March, so that the day more of a leap year is their last one.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day;
    let hours = (days - 719_469) * 24 + time[0].clamp(0, 23);
    Some(((hours * 60 + time[1].clamp(0, 59)) * 60 + time[2].clamp(0, 59)) * 1000)
}

/// `x,y,z`, perhaps with where one looks.
fn home(text: &str) -> Option<Home> {
    let numbers = text.split(',').map(|part| part.trim().parse::<f64>().ok());
    let numbers = numbers.collect::<Option<Vec<_>>>()?;
    if !numbers.iter().all(|number| number.abs() < 1e9) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, reason = "an angle")]
    let angle = |at: usize| numbers.get(at).copied().unwrap_or_default() as f32;
    let at = *numbers.first_chunk()?;
    (matches!(numbers.len(), 3 | 5)).then(|| Home {
        at,
        yaw: angle(3),
        pitch: angle(4),
    })
}

/// The plot a comment is about: x in the upper half of the number, z in the lower one.
#[allow(clippy::cast_possible_truncation, reason = "the lower half is meant")]
fn plot_of(code: i64) -> Option<PlotId> {
    let code = i32::try_from(code).ok()?;
    Some(PlotId::new(code >> 16, (code as i16).into()))
}

/// The points of a rating: one number, or for each category a digit, which is one more. The first
/// category is the last digit.
fn points(rating: i64, categories: usize) -> Option<Box<[u8]>> {
    if categories == 0 {
        let points = u8::try_from(rating).ok()?;
        return (1..=10).contains(&points).then(|| [points].into());
    }
    let text = rating.to_string();
    let digits = text.bytes().rev().map(|digit| digit.checked_sub(b'1'));
    let points = digits.collect::<Option<Box<[u8]>>>()?;
    (points.len() == categories && points.iter().all(|points| *points <= 8)).then_some(points)
}

/// Puts plots that belong together into one, and all of them into their areas.
fn join(view: &mut View, plots: Vec<Old>, lost: &mut Losses) {
    let mut plots = plots;
    plots.sort_by_key(|old| (old.area, old.plot.id()));
    let mut left = plots.into_iter().peekable();
    while let Some(first) = left.next() {
        let number = first.area;
        let mut own = vec![first];
        while let Some(next) = left.next_if(|next| next.area == number) {
            own.push(next);
        }
        let area = name(view, number).to_owned();
        let shapes = shapes(&mut own, &area, lost);
        let mut own: Vec<_> = own.into_iter().map(Some).collect();
        let Some(target) = view.area_mut(number) else {
            continue;
        };
        for shape in shapes {
            let parts = shape.iter().filter_map(|&at| own[at].take()).collect();
            let grid = *target.plots.grid();
            let (plot, alias) = merged(parts, &grid, &area, lost);
            let id = plot.id();
            let mut named = plot.clone();
            if named.set_alias(alias.as_deref()).is_err() {
                let alias = alias.as_deref().unwrap_or_default();
                lost.at(&area, id, Message::new("import.plot.name").arg(alias));
            }
            let mut result = target.plots.insert(named);
            if let Err(ChangeError::NameTaken(_)) = result {
                let alias = alias.as_deref().unwrap_or_default();
                lost.at(&area, id, Message::new("import.plot.same-name").arg(alias));
                result = target.plots.insert(plot);
            }
            match result {
                Ok(_) => {}
                Err(ChangeError::Taken(_)) => {
                    lost.at(&area, id, Message::new("import.plot.taken"));
                }
                Err(_) => lost.at(&area, id, Message::new("import.plot.outside")),
            }
        }
    }
}

/// Which of the sorted plots of an area are one, each with its base plot first. Their joins are true
/// on both sides afterwards.
fn shapes(plots: &mut [Old], area: &str, lost: &mut Losses) -> Vec<Vec<usize>> {
    let find = |id: PlotId| plots.binary_search_by_key(&id, |old| old.plot.id()).ok();
    let owner = |at: usize| plots[at].plot.lots()[0].owner();
    // Where each one belongs, by way of others.
    let mut heads: Vec<usize> = (0..plots.len()).collect();
    let (mut sure, mut open) = (Vec::new(), Vec::new());
    for (at, old) in plots.iter().enumerate() {
        for side in old.joins.iter() {
            let id = old.plot.id();
            let Some(other) = find(id.next(side)) else {
                lost.at(area, id, Message::new("import.plot.join-nothing"));
                continue;
            };
            let is_known = plots[other].joins.has(side.opposite());
            if is_known || owner(at) == owner(other) {
                sure.push((at, side, other));
                let (one, two) = (head(&mut heads, at), head(&mut heads, other));
                heads[one.max(two)] = one.min(two);
            } else {
                open.push((at, side, other));
            }
        }
    }
    let mut joins = vec![Sides::NONE; plots.len()];
    for (at, side, other) in sure {
        joins[at] = joins[at].with(side);
        joins[other] = joins[other].with(side.opposite());
    }
    for (at, side, other) in open {
        if head(&mut heads, at) == head(&mut heads, other) {
            joins[at] = joins[at].with(side);
            joins[other] = joins[other].with(side.opposite());
        } else {
            lost.at(area, plots[at].plot.id(), Message::new("import.plot.join"));
        }
    }
    for (old, joins) in plots.iter_mut().zip(joins) {
        old.joins = joins;
    }
    let mut shapes: Vec<Vec<usize>> = vec![Vec::new(); plots.len()];
    for at in 0..plots.len() {
        // The head is the lowest one, so it comes first.
        shapes[head(&mut heads, at)].push(at);
    }
    shapes.retain(|shape| !shape.is_empty());
    shapes
}

fn head(heads: &mut [usize], mut at: usize) -> usize {
    while heads[at] != at {
        heads[at] = heads[heads[at]];
        at = heads[at];
    }
    at
}

/// One plot of these, and its name. Members, flags and age are those of the first one.
fn merged(
    mut parts: Vec<Old>,
    grid: &Grid,
    area: &str,
    lost: &mut Losses,
) -> (Plot, Option<String>) {
    let others = parts.split_off(1);
    let Some(base) = parts.pop() else {
        unreachable!("a shape has a first plot")
    };
    if others.is_empty() {
        return (base.plot, base.alias);
    }
    let lots = std::iter::once(&base).chain(&others);
    let lots = lots.map(|old| Lot::new(old.plot.id(), old.plot.lots()[0].owner(), old.joins));
    // Not possible: the joins are true on both sides and lead to each of them.
    let Ok(mut plot) = Plot::merged(lots.collect(), base.plot.claimed_ms) else {
        lost.at(area, base.plot.id(), Message::new("import.plot.join"));
        return (base.plot, base.alias);
    };
    plot.members = base.plot.members.clone();
    plot.flags = base.plot.flags.clone();
    let mut alias = base.alias;
    if let Some(more) = base.plot.more() {
        plot.edit_more(|own| own.clone_from(more));
    }
    let start = grid.plot(plot.id()).min;
    // Nobody has described any while plots come in.
    let foreign = ForeignFlags::default();
    for old in others {
        if old.plot.members != plot.members {
            lost.at(
                area,
                old.plot.id(),
                Message::new("import.plot.members-differ"),
            );
        }
        if old.plot.flags != plot.flags || old.plot.foreign() != plot.foreign() {
            lost.at(
                area,
                old.plot.id(),
                Message::new("import.plot.flags-differ"),
            );
        }
        alias = alias.or(old.alias);
        if let Some(more) = old.plot.more() {
            let from = grid.plot(old.plot.id()).min;
            let home = more.home.map(|home| home.moved(from, start));
            plot.edit_more(|own: &mut More| own.join(more, home, &foreign));
        }
    }
    (plot, alias)
}
