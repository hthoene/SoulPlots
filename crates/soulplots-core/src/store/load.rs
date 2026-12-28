//! Reading the file into areas. If anything in it is wrong, all areas stay closed and the file
//! stays as it is: a line that cannot be read may be about any plot, and an admin who mends the
//! file must not lose what was added meanwhile.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::ErrorKind;
use std::sync::Arc;
use std::thread;

use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit::records::Rest;

use super::belongs::{self, Whose};
use super::disk::{Disk, Shape, VERSION, notice};
use super::fault::Fault;
use super::line::{BadLine, read as read_line};
use super::{COPIES, FILE, kind, record};
use crate::flag::Reading;
use crate::grid::{Grid, PlotId};
use crate::plot::Plot;
use crate::set::Plots;
use crate::view::{Area, Cluster, Rules, View, WorkNo};
use crate::work::{Ended, Work};

/// So many mistakes are named one by one.
const NAMED: usize = 10;
/// Fewer plots than these are read on one thread.
const FEW: usize = 2000;

/// An area as the settings want it.
#[derive(Clone, Debug)]
pub struct Planned {
    /// Its full name, as in [`Area`].
    pub name: Arc<str>,
    /// The name of its world.
    pub world: Arc<str>,
    /// Where its cells lie; `None` if the settings do not say it properly.
    pub grid: Option<Grid>,
    /// What holds in it.
    pub rules: Arc<Rules>,
    /// Whether all of its settings are right. If not, it stays closed.
    pub is_sound: bool,
}

/// All areas as they should be.
#[derive(Clone, Copy, Debug)]
pub struct Plan<'a> {
    /// Those in the settings.
    pub areas: &'a [Planned],
    /// Whether these are all. If not, the settings could not be read, and those the file knows
    /// besides are closed.
    pub is_whole: bool,
}

/// What the file says.
#[derive(Default)]
struct Content {
    /// With the line and the name of each.
    plots: Vec<(usize, String, Plot)>,
    works: BTreeMap<WorkNo, Work>,
    orders: BTreeMap<WorkNo, Ended>,
    payments: BTreeSet<u64>,
    /// With the area of each.
    clusters: Vec<(String, Cluster)>,
    rests: HashMap<String, Rest>,
    shapes: BTreeMap<String, String>,
    /// The worlds areas lie in.
    identities: BTreeMap<String, Whose>,
    others: BTreeMap<(String, String), Box<str>>,
    things: usize,
    lacks_end: bool,
}

/// Things by kind and name: the last line that names each, and its content.
type Newest<'a> = HashMap<(Cow<'a, str>, Cow<'a, str>), (usize, Option<&'a str>)>;

/// Where something is wrong.
struct Wrong {
    line: usize,
    /// The plot; empty for the whole line.
    key: String,
    fault: Fault,
}

/// Reads the file into the areas of a view. If it is damaged, they are closed afterwards and
/// `disk` stays without a saved view. The second answer is what to say about it.
pub(super) fn read(
    disk: &mut Disk,
    before: &View,
    plan: Plan<'_>,
    reading: &Reading<'_>,
) -> (View, Vec<Problem>) {
    let mut problems = Vec::new();
    let mut content = match content(disk, reading, &mut problems) {
        Ok(content) => content,
        Err(shapes) => {
            let view = areas(before, plan, &shapes, &mut problems);
            return (closed(view), problems);
        }
    };
    let mut view = areas(before, plan, &content.shapes, &mut problems);
    let mut others = content.others;
    let mut left: BTreeMap<String, (usize, bool)> = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut plots = content.plots;
    // The longest known first, however the file has come about.
    plots.sort_by_key(|(_, _, plot)| (plot.claimed_ms, plot.id()));
    let numbers: HashMap<_, _> = view
        .areas()
        .map(|(number, area)| (area.name.to_string(), number))
        .collect();
    let mut sets: HashMap<_, _> = view
        .areas()
        .map(|(number, area)| (number, Plots::new(*area.plots.grid())))
        .collect();
    for (line, key, plot) in plots {
        let area = area_of(&key);
        let number = numbers.get(area);
        // Without a ground plan nobody knows where they belong.
        let is_known = |area: &Area| area.is_open || content.shapes.contains_key(&*area.name);
        let is_placed = number.is_some_and(|&number| view.area(number).is_some_and(is_known));
        let set = number.filter(|_| is_placed);
        let set = set.and_then(|number| sets.get_mut(number));
        let is_within = |set: &&mut Plots| {
            let limits = set.grid().limits();
            plot.lots().iter().all(|lot| limits.has(lot.id()))
        };
        if let Some(set) = set.filter(is_within) {
            if let Err(error) = set.insert(plot) {
                let fault = Fault::Place(error);
                wrong.push(Wrong { line, key, fault });
            }
            continue;
        }
        let own = record::write(&plot).unwrap_or_default();
        let whole = match content.rests.get(&key) {
            Some(rest) => rest.add_to(&own).unwrap_or(own),
            None => own,
        };
        if is_placed || number.is_none() && !belongs::is_aside(area) {
            left.entry(area.to_owned()).or_insert((0, is_placed)).0 += 1;
        }
        others.insert((kind::PLOTS.to_owned(), key), whole.into());
    }
    if !wrong.is_empty() {
        damaged(disk, wrong, &mut problems);
        return (closed(view), problems);
    }
    for (area, (count, is_there)) in left {
        let key = if is_there {
            "store.outside"
        } else {
            "store.no-area"
        };
        let what = Message::new(key).arg(area).arg(count.to_string());
        problems.push(notice(what));
    }
    for (number, set) in sets {
        if let Some(area) = view.area_mut(number) {
            area.plots = set;
        }
    }
    for number in numbers.values() {
        if let Some(area) = view.area_mut(*number) {
            let known = content.identities.remove(&*area.name);
            known.unwrap_or_default().tell(area);
        }
    }
    for (area, whose) in content.identities {
        others.insert((kind::IDENTITIES.to_owned(), area), whose.write().into());
    }
    for (number, work) in content.works {
        // Those of areas that are not there wait like their plots.
        if let Err(work) = view.restore_work(number, work)
            && let Ok(json) = work.write()
        {
            others.insert((kind::WORKS.to_owned(), number.0.to_string()), json.into());
        }
    }
    for (number, ended) in content.orders {
        view.restore_ended(number, ended);
    }
    view.paid = Arc::new(content.payments);
    let mut clusters: HashMap<_, Vec<Cluster>> = HashMap::new();
    for (area, cluster) in content.clusters {
        if let Some(&number) = numbers.get(&*area) {
            clusters.entry(number).or_default().push(cluster);
        } else {
            let key = format!("{area};{}", cluster.name);
            others.insert((kind::CLUSTERS.to_owned(), key), cluster.write().into());
        }
    }
    for (number, mut all) in clusters {
        all.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        if let Some(area) = view.area_mut(number) {
            area.clusters = all.into();
        }
    }
    disk.rests = content.rests;
    disk.rests
        .retain(|key, _| !others.contains_key(&(kind::PLOTS.to_owned(), key.clone())));
    disk.others = others;
    disk.shapes = content.shapes;
    disk.things = content.things;
    disk.lacks_end = content.lacks_end;
    let newest = disk.copies().pop();
    let date = newest.as_deref().and_then(super::disk::copy_date);
    date.unwrap_or_default().clone_into(&mut disk.copied_on);
    disk.saved = Some(Arc::new(view.clone()));
    (view, problems)
}

/// The name of the area in that of a plot.
pub(super) fn area_of(key: &str) -> &str {
    let mut parts = key.rsplitn(3, ';');
    let (_, _) = (parts.next(), parts.next());
    parts.next().unwrap_or_default()
}

fn closed(mut view: View) -> View {
    let all: Vec<_> = view.areas().map(|(number, _)| number).collect();
    for number in all {
        if let Some(area) = view.area_mut(number) {
            area.is_open = false;
        }
    }
    view
}

/// The areas of the settings, and those only the file knows if the settings are not whole. All
/// without plots. Those that are there keep their numbers.
fn areas(
    before: &View,
    plan: Plan<'_>,
    shapes: &BTreeMap<String, String>,
    problems: &mut Vec<Problem>,
) -> View {
    let mut view = before.clone();
    let mut put = |name: &Arc<str>, world: &Arc<str>, grid, rules: Option<&Arc<Rules>>, is_open| {
        let plots = Plots::new(grid);
        if let Some((number, _)) = view.find(name) {
            if let Some(area) = view.area_mut(number) {
                area.plots = plots;
                area.is_open = is_open;
                area.replaced_by = None;
                if let Some(rules) = rules {
                    area.follow(rules);
                }
            }
            return;
        }
        let mut area = Area::new(Arc::clone(name), Arc::clone(world), plots);
        if let Some(rules) = rules {
            area.follow(rules);
        }
        area.is_open = is_open;
        // The name is free.
        let _ = view.insert(area);
    };
    let known = |name: &str| Shape::read(shapes.get(name)?)?.grid();
    for area in plan.areas {
        let known = known(&area.name);
        if let (Some(known), Some(grid)) = (&known, &area.grid)
            && (known.size(), known.road()) != (grid.size(), grid.road())
        {
            let what = Message::new("store.other-shape").arg(area.name.to_string());
            let what = [known, grid].iter().fold(what, |what, grid| {
                let [x, z] = grid.size();
                let size = if x == z {
                    x.to_string()
                } else {
                    format!("{x}x{z}")
                };
                what.arg(size).arg(grid.road().to_string())
            });
            problems.push(Problem::of(FILE, what));
        }
        let is_open = area.is_sound && area.grid.is_some();
        if let Some(grid) = area.grid.or(known).or_else(any_grid) {
            put(&area.name, &area.world, grid, Some(&area.rules), is_open);
        }
    }
    if !plan.is_whole {
        for (name, shape) in shapes {
            let is_planned = plan.areas.iter().any(|area| *area.name == **name);
            let Some(shape) = Shape::read(shape).filter(|_| !is_planned) else {
                continue;
            };
            let world = shape.world.clone().unwrap_or_else(|| name.clone());
            if let Some(grid) = shape.grid() {
                put(&name.as_str().into(), &world.into(), grid, None, false);
            }
        }
    }
    view
}

/// For a closed area of which nobody knows the ground plan. It covers the whole world, too.
pub(super) fn any_grid() -> Option<Grid> {
    Grid::new(42, 7, None).ok()
}

/// What stands in the file. If it is damaged, only the ground plans that can be read.
fn content(
    disk: &mut Disk,
    reading: &Reading<'_>,
    problems: &mut Vec<Problem>,
) -> Result<Content, BTreeMap<String, String>> {
    let unreadable = |error, problems: &mut Vec<Problem>| {
        problems.push(Problem::failed(FILE, &error));
        problems.push(closed_message());
        BTreeMap::new()
    };
    disk.seen = disk.look().map_err(|error| unreadable(error, problems))?;
    let bytes = match fs::read(disk.path()) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let copies = disk.copies();
            if let Some(newest) = copies.last() {
                let what = Message::new("store.gone").arg(format!("{COPIES}/{newest}"));
                problems.push(Problem::of(FILE, what));
                problems.push(closed_message());
                return Err(BTreeMap::new());
            }
            return Ok(Content::default());
        }
        Err(error) => return Err(unreadable(error, problems)),
    };

    let mut wrong = Vec::new();
    let mut newest: Newest<'_> = HashMap::new();
    let mut content = Content::default();
    let mut from = 0;
    let mut torn = None;
    for (at, line) in bytes.split_inclusive(|&byte| byte == b'\n').enumerate() {
        let start = from;
        from += line.len();
        let has_end = line.last() == Some(&b'\n');
        let line = if has_end {
            &line[..line.len() - 1]
        } else {
            line
        };
        match read_line(line) {
            Ok(entries) => {
                content.lacks_end = !has_end && !line.is_empty();
                for entry in entries {
                    content.things += 1;
                    newest.insert((entry.kind, entry.name), (at + 1, entry.content));
                }
            }
            // The server has stopped while it was written, so nobody was told that it is saved.
            Err(BadLine::Torn) if from == bytes.len() && (!has_end || line.contains(&0)) => {
                torn = Some((at + 1, start));
            }
            Err(bad) => wrong.push(Wrong {
                line: at + 1,
                key: String::new(),
                fault: Fault::Line(bad),
            }),
        }
    }

    let mut found = Vec::new();
    for ((kind, name), (line, json)) in newest {
        let Some(json) = json else { continue };
        let mut fail = |fault| {
            wrong.push(Wrong {
                line,
                key: name.to_string(),
                fault,
            });
        };
        match &*kind {
            kind::FORMAT if name == "version" => {
                if !json.parse().is_ok_and(|version: u32| version <= VERSION) {
                    fail(Fault::Version(json.to_owned()));
                }
            }
            kind::AREAS if Shape::read(json).is_some() => {
                content.shapes.insert(name.into_owned(), json.to_owned());
            }
            kind::IDENTITIES => match Whose::read(json) {
                Some(whose) => {
                    content.identities.insert(name.into_owned(), whose);
                }
                None => fail(Fault::Form(json.to_owned())),
            },
            kind::WORKS => match (name.parse(), Work::read(json)) {
                (Ok(number), Ok(work)) => {
                    content.works.insert(WorkNo(number), work);
                }
                (Err(_), _) => fail(Fault::Work),
                (_, Err(error)) => fail(Fault::Form(error.to_string())),
            },
            kind::ORDERS => match (name.parse(), Ended::read(json)) {
                (Ok(number), Some(ended)) => {
                    content.orders.insert(WorkNo(number), ended);
                }
                _ => fail(Fault::Work),
            },
            kind::PAYMENTS => match name.parse() {
                Ok(number) => {
                    content.payments.insert(number);
                }
                Err(_) => fail(Fault::Form(name.to_string())),
            },
            kind::CLUSTERS => match name.split_once(';') {
                Some((area, own)) => match Cluster::read(own, json) {
                    Ok(cluster) => content.clusters.push((area.to_owned(), cluster)),
                    Err(why) => fail(Fault::Form(why)),
                },
                None => fail(Fault::Cluster),
            },
            kind::PLOTS => found.push((line, name, json)),
            _ => {
                let key = (kind.into_owned(), name.into_owned());
                content.others.insert(key, json.into());
            }
        }
    }
    let read = plots(&found, reading);
    for ((line, name, _), read) in found.into_iter().zip(read) {
        let key = name.into_owned();
        match read {
            Ok((plot, rest)) => {
                if let Some(rest) = rest {
                    content.rests.insert(key.clone(), rest);
                }
                content.plots.push((line, key, plot));
            }
            Err(fault) => wrong.push(Wrong { line, key, fault }),
        }
    }
    if !wrong.is_empty() {
        damaged(disk, wrong, problems);
        return Err(content.shapes);
    }
    if let Some((line, start)) = torn {
        // As long as the end is there, nothing can be added.
        if let Err(error) = disk.cut(start, &bytes[start..]) {
            unreadable(error, problems);
            return Err(content.shapes);
        }
        content.lacks_end = false;
        disk.seen = disk.look().map_err(|error| unreadable(error, problems))?;
        let what = Message::new("store.cut").arg(format!("{FILE}.torn"));
        let mut problem = Problem::of(FILE, what);
        problem.line = Some(line);
        problems.push(problem);
    }
    Ok(content)
}

/// A plot, and what of it this version does not know.
pub(super) type Read = Result<(Plot, Option<Rest>), Fault>;

/// Reads all plots, each with its line and name. In the sandbox the system names no
/// number of threads, and there is only one.
fn plots(found: &[(usize, Cow<'_, str>, &str)], reading: &Reading<'_>) -> Vec<Read> {
    let read = |part: &[(usize, Cow<'_, str>, &str)]| -> Vec<Read> {
        let plots = part.iter();
        plots
            .map(|(_, name, json)| plot(name, json, reading))
            .collect()
    };
    let threads = if found.len() < FEW {
        1
    } else {
        thread::available_parallelism().map_or(1, |count| count.get().min(8))
    };
    if threads == 1 {
        return read(found);
    }
    thread::scope(|scope| {
        let parts = found.chunks(found.len().div_ceil(threads));
        let parts: Vec<_> = parts
            .map(|part| (part, scope.spawn(|| read(part))))
            .collect();
        let all = parts.into_iter();
        // One that panicked does so here again.
        all.flat_map(|(part, one)| one.join().unwrap_or_else(|_| read(part)))
            .collect()
    })
}

pub(super) fn plot(key: &str, json: &str, reading: &Reading<'_>) -> Read {
    let area = area_of(key);
    let id = key
        .strip_prefix(area)
        .and_then(|rest| PlotId::parse(rest.strip_prefix(';')?));
    let id = id.filter(|id| !area.is_empty() && format!("{area};{id}") == key);
    let plot = record::read(id.ok_or(Fault::Key)?, json, reading)?;
    let own = record::write(&plot).map_err(Fault::Form)?;
    // Flags and ratings are lists, and what stands there is all known.
    let rest = Rest::of(json, &own, &["flags", "ratings"]).map_err(Fault::Form)?;
    Ok((plot, rest))
}

fn closed_message() -> Problem {
    Problem::of(FILE, Message::new("store.closed"))
}

/// Says what is wrong and what an admin can do.
fn damaged(disk: &Disk, mut wrong: Vec<Wrong>, problems: &mut Vec<Problem>) {
    wrong.sort_by(|a, b| (a.line, &a.key).cmp(&(b.line, &b.key)));
    let more = wrong.len().saturating_sub(NAMED);
    problems.extend(wrong.into_iter().take(NAMED).map(|wrong| Problem {
        file: FILE.to_owned(),
        line: Some(wrong.line).filter(|&line| line > 0),
        key: wrong.key,
        what: wrong.fault.message(),
    }));
    if more > 0 {
        let what = Message::new("store.more").arg(more.to_string());
        problems.push(Problem::of(FILE, what));
    }
    problems.push(closed_message());
    if let Some(copy) = disk.copies().last() {
        let what = Message::new("store.copy").arg(format!("{COPIES}/{copy}"));
        problems.push(Problem::of(FILE, what.tone(Tone::Error)));
    }
}
