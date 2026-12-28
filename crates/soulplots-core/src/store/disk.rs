//! The file while it is in use: a line for each round of changes, a new file when most of it is
//! out of date, a copy a day.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use std::vec::IntoIter;

use soulkit::files::{self, NewFile, Problem};
use soulkit::message::{Message, Tone};
use soulkit::moment::Moment;
use soulkit::records::Rest;

use super::belongs::Whose;
use super::line::Line;
use super::{COPIES, FILE, kind, record};
use crate::grid::{Grid, Limits, PlotId};
use crate::plot::Plot;
use crate::set::PlotNo;
use crate::view::{Area, AreaNo, View, WorkNo};
use crate::work::{Ended, Work};

/// How the file is to be read. A later version that writes something this one would misread
/// raises it.
pub(super) const VERSION: u32 = 1;
/// The content of a payment: that its number is there is all.
const NOTED: &str = "true";
/// Plots written into a new file before new changes get their turn.
const PIECE: usize = 256;
/// Below so many outdated things the file is not written anew.
const FEW: usize = if cfg!(test) { 60 } else { 1000 };
/// How long to wait after a new file could not be written.
const PAUSE_MS: i64 = 600_000;
/// The same while nothing can be saved without it.
const SHORT_PAUSE_MS: i64 = 5_000;

/// See the module.
#[derive(Default)]
pub(super) struct Disk {
    pub folder: PathBuf,
    /// What the file says. `None` until it was read, and while it is damaged: then it is not
    /// touched.
    pub saved: Option<Arc<View>>,
    /// What stands in the file and nowhere in the view, by kind and name: plots of areas that are
    /// not there, and whatever a later version has written.
    pub others: BTreeMap<(String, String), Box<str>>,
    /// Fields of plots that a later version has written.
    pub rests: HashMap<String, Rest>,
    /// The ground plans in the file, by area.
    pub shapes: BTreeMap<String, String>,
    /// The file as we have left it; `None` if there is none.
    pub seen: Option<Seen>,
    /// The file ends within a line that somebody has written.
    pub lacks_end: bool,
    /// Things in the file, also those out of date.
    pub things: usize,
    /// Copies to keep; 0: none are made.
    pub copies: usize,
    /// The date of the newest copy.
    pub copied_on: String,
    /// How many seconds the clock of the server is ahead of UTC at a time; without it: not at all.
    pub offset: Option<fn(i64) -> i32>,
    /// What the next copy has to hold.
    to_copy: Option<Arc<View>>,
    pub(super) rewriting: Option<Rewriting>,
    paused_until_ms: i64,
    /// Somebody else has changed the file meanwhile, so nothing can be added to it. What `saved`
    /// holds is then only what the next file will.
    is_foreign: bool,
    /// The changed file of which there is a copy already.
    kept: Option<Seen>,
    /// What the console shall know.
    pub notes: Vec<Problem>,
}

/// Length and last change of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    len: u64,
    changed: Option<SystemTime>,
}

/// A new file on its way.
pub(super) struct Rewriting {
    file: NewFile,
    goal: Goal,
    /// What it holds.
    view: Arc<View>,
    left: IntoIter<(AreaNo, PlotNo)>,
    shapes: BTreeMap<String, String>,
    things: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Goal {
    /// It takes the place of the present one.
    Present,
    /// It becomes a copy with this name, which stays until somebody deletes it.
    Extra(String),
    /// It becomes the copy of this day.
    Copy(String),
}

/// What differs between two views.
struct Difference {
    line: Line,
    /// Plots that are no more, by name.
    gone: Vec<String>,
    shapes: BTreeMap<String, String>,
}

impl Disk {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            ..Self::default()
        }
    }

    pub fn path(&self) -> PathBuf {
        self.folder.join(FILE)
    }

    /// What calendar and clock of the server show at a time in milliseconds since 1970.
    pub fn moment(&self, ms: i64) -> Moment {
        let offset = self.offset.map_or(0, |offset| offset(ms));
        Moment::of(ms.div_euclid(1000).saturating_add(offset.into()))
    }

    pub fn look(&self) -> io::Result<Option<Seen>> {
        match fs::metadata(self.path()) {
            Ok(file) => Ok(Some(Seen {
                len: file.len(),
                changed: file.modified().ok(),
            })),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// What stands in the file; `None` if it was not read, or as long as somebody else's is in its
    /// place.
    pub fn in_file(&self) -> Option<&Arc<View>> {
        self.saved.as_ref().filter(|_| !self.is_foreign)
    }

    /// Whether the next changes are on the disk only with a new file, as somebody else has changed the
    /// present one.
    pub const fn waits_for_file(&self) -> bool {
        self.is_foreign
    }

    /// Whether there is nothing to write.
    pub fn is_saved(&self, now: &Arc<View>) -> bool {
        let is_same = |saved: &Arc<View>| {
            Arc::ptr_eq(saved, now)
                || self
                    .difference(&self.shapes, saved, now)
                    .is_ok_and(|new| new.line.count == 0)
        };
        !self.is_foreign && self.saved.as_ref().is_none_or(is_same)
    }

    /// Writes what has changed, and a piece of a new file if one is due. Answers whether there is
    /// more to do.
    pub fn save(&mut self, now: &Arc<View>, now_ms: i64) -> io::Result<bool> {
        let Some(saved) = self.saved.clone() else {
            return Ok(false);
        };
        if !Arc::ptr_eq(&saved, now) {
            self.add(&saved, now, now_ms)?;
        }
        if self.rewriting.is_none() {
            self.begin(now, now_ms)?;
        }
        let Some(rewriting) = self.rewriting.take() else {
            return Ok(false);
        };
        let goal = rewriting.goal.clone();
        let view = Arc::clone(&rewriting.view);
        match self.go_on(rewriting) {
            Ok(is_more) => Ok(is_more),
            Err(error) => {
                self.pause(&goal, view, now_ms);
                self.failed(&goal, error)
            }
        }
    }

    /// The same without waiting after a failure, for the end of the plugin.
    pub fn save_at_once(&mut self, now: &Arc<View>, now_ms: i64) -> io::Result<()> {
        self.paused_until_ms = i64::MIN;
        while self.save(now, now_ms)? {}
        Ok(())
    }

    /// Adds a line with what has changed.
    fn add(&mut self, saved: &Arc<View>, now: &Arc<View>, now_ms: i64) -> io::Result<()> {
        let new = self.difference(&self.shapes, saved, now)?;
        let count = new.line.count;
        if count > 0 && !self.is_foreign && self.look()? != self.seen {
            self.is_foreign = true;
            self.rewriting = None;
        }
        if count > 0 && !self.is_foreign {
            self.add_line(new.line)?;
            self.shapes = new.shapes;
            // As it was before the first change of the day.
            self.copy_today(saved, now_ms);
        }
        self.settle(saved, now, &new.gone)?;
        self.saved = Some(Arc::clone(now));
        Ok(())
    }

    /// Lets these plots become the copy of the day unless there is one.
    pub fn copy_today(&mut self, view: &Arc<View>, now_ms: i64) {
        let today = self.moment(now_ms).date();
        let has_plots = view.areas().any(|(_, area)| !area.plots.is_empty());
        if self.copies > 0 && self.copied_on != today && has_plots {
            self.to_copy.get_or_insert_with(|| Arc::clone(view));
            self.copied_on = today;
        }
    }

    /// Writes areas that have exchanged their plots, together with what `more` says of others that
    /// are not in the view, all of it or nothing.
    pub fn write_exchange(&mut self, now: &Arc<View>, more: Line, now_ms: i64) -> io::Result<()> {
        let Some(saved) = self.saved.clone() else {
            return Err(ErrorKind::InvalidData.into());
        };
        if self.is_foreign || self.look()? != self.seen {
            // The next attempt to save writes it anew.
            self.is_foreign = true;
            return Err(ErrorKind::ResourceBusy.into());
        }
        let mut new = self.difference(&self.shapes, &saved, now)?;
        new.line.add(more);
        if new.line.count > 0 {
            self.add_line(new.line)?;
            self.shapes = new.shapes;
        }
        // One that has been begun does not know it.
        self.rewriting = None;
        self.settle(&saved, now, &[])?;
        self.copy_today(&saved, now_ms);
        self.saved = Some(Arc::clone(now));
        Ok(())
    }

    fn add_line(&mut self, line: Line) -> io::Result<()> {
        let count = line.count;
        let Some(mut text) = line.finish() else {
            return Ok(());
        };
        if self.seen.is_none() {
            text.insert_str(0, &header());
            self.things = 1;
        }
        if self.lacks_end {
            text.insert(0, '\n');
        }
        self.append(&text)?;
        self.lacks_end = false;
        self.things += count;
        Ok(())
    }

    fn append(&mut self, text: &str) -> io::Result<()> {
        let path = self.path();
        if self.seen.is_none() {
            fs::create_dir_all(&self.folder)?;
        }
        let mut file = OpenOptions::new().append(true).create(true).open(path)?;
        let written = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_data());
        if written.is_err() {
            // Half a line in the middle would count as damage. If not even that works, the file
            // is not as we have left it, and is written anew.
            let len = self.seen.map_or(0, |seen| seen.len);
            if file.set_len(len).is_ok() {
                self.seen = self.look()?;
            }
            return written;
        }
        self.seen = self.look()?;
        Ok(())
    }

    /// Lets go what is no more, and keeps the plots of areas that are gone.
    fn settle(&mut self, saved: &View, now: &View, gone: &[String]) -> io::Result<()> {
        for name in gone {
            self.rests.remove(name);
        }
        for (number, area) in saved.areas() {
            let key = (kind::IDENTITIES.to_owned(), area.name.to_string());
            if now.area(number).is_some() {
                // Left by an earlier area with this name.
                self.others.remove(&key);
                continue;
            }
            if let Some(identity) = Whose::of(area).map(Whose::write) {
                self.others.insert(key, identity.into());
                self.rewriting = None;
            }
            for (_, plot) in area.plots.iter() {
                let name = name(area, plot.id());
                let content = self.content(&name, plot)?;
                self.rests.remove(&name);
                let key = (kind::PLOTS.to_owned(), name);
                self.others.insert(key, content.into());
                // The new file has been begun without it.
                self.rewriting = None;
            }
            for cluster in area.clusters.iter() {
                let key = format!("{};{}", area.name, cluster.name);
                let key = (kind::CLUSTERS.to_owned(), key);
                self.others.insert(key, cluster.write().into());
                self.rewriting = None;
            }
        }
        Ok(())
    }

    /// The JSON of a plot, with the fields of a later version.
    pub(super) fn content(&self, name: &str, plot: &Plot) -> io::Result<String> {
        let own = record::write(plot);
        let whole = own.and_then(|own| match self.rests.get(name) {
            Some(rest) => rest.add_to(&own),
            None => Ok(own),
        });
        whole.map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
    }

    /// What to write into a file with these ground plans and the plots of the old view.
    fn difference(
        &self,
        known: &BTreeMap<String, String>,
        old: &View,
        new: &View,
    ) -> io::Result<Difference> {
        let (mut line, mut gone) = (Line::default(), Vec::new());
        let shapes = self.shapes_with(new);
        for (area, shape) in &shapes {
            if known.get(area) != Some(shape) {
                line.put(kind::AREAS, area, Some(shape));
            }
        }
        for (number, area) in new.areas() {
            let old = old.area(number).map(|area| &area.plots);
            let changed = area.plots.changed_since(old);
            let mut ids = HashSet::new();
            for plot in changed.iter().filter_map(|(_, new)| *new) {
                ids.insert(plot.id());
                let name = name(area, plot.id());
                let content = self.content(&name, plot)?;
                line.put(kind::PLOTS, &name, Some(&content));
            }
            for plot in changed.iter().filter_map(|(old, _)| *old) {
                if !ids.contains(&plot.id()) {
                    let name = name(area, plot.id());
                    line.put(kind::PLOTS, &name, None);
                    gone.push(name);
                }
            }
        }
        for (number, area) in new.areas() {
            let whose = Whose::of(area);
            if old.area(number).map(Whose::of) != Some(whose)
                && let Some(whose) = whose
            {
                line.put(kind::IDENTITIES, &area.name, Some(&whose.write()));
            }
            let old = old.area(number).map(|area| &area.clusters);
            if old.is_some_and(|old| Arc::ptr_eq(old, &area.clusters)) {
                continue;
            }
            let old = old.map(|old| &**old).unwrap_or_default();
            for cluster in area.clusters.iter().filter(|new| !old.contains(new)) {
                let name = format!("{};{}", area.name, cluster.name);
                line.put(kind::CLUSTERS, &name, Some(&cluster.write()));
            }
            let is_there = |name: &str| area.clusters.iter().any(|new| *new.name == *name);
            for cluster in old.iter().filter(|old| !is_there(&old.name)) {
                let name = format!("{};{}", area.name, cluster.name);
                line.put(kind::CLUSTERS, &name, None);
            }
        }
        let (was, is) = (old.works(), new.works());
        if !was.is_same(is) {
            for (number, work) in is.iter() {
                let is_known = |old: &Arc<Work>| Arc::ptr_eq(old, work) || old == work;
                if !was.get(number).is_some_and(is_known) {
                    put_work(&mut line, number, work)?;
                }
            }
            for (number, _) in was.iter().filter(|(number, _)| is.get(*number).is_none()) {
                line.put(kind::WORKS, &number.0.to_string(), None);
            }
        }
        if !was.has_same_ended(is) {
            let known: HashSet<_> = was.all_ended().map(|(number, _)| number).collect();
            let mut there = HashSet::new();
            for (number, ended) in is.all_ended() {
                there.insert(number);
                if !known.contains(&number) {
                    put_ended(&mut line, number, ended)?;
                }
            }
            for number in known.difference(&there) {
                line.put(kind::ORDERS, &number.0.to_string(), None);
            }
        }
        for number in new.paid().difference(old.paid()) {
            line.put(kind::PAYMENTS, &number.to_string(), Some(NOTED));
        }
        for number in old.paid().difference(new.paid()) {
            line.put(kind::PAYMENTS, &number.to_string(), None);
        }
        Ok(Difference { line, gone, shapes })
    }

    /// The ground plans of the file with those of a view. Whether that of a closed area is right,
    /// nobody knows.
    pub(super) fn shapes_with(&self, view: &View) -> BTreeMap<String, String> {
        let mut shapes = self.shapes.clone();
        let areas = view.areas().filter(|(_, area)| area.is_open);
        shapes.extend(areas.map(|(_, area)| (area.name.to_string(), Shape::of(area).write())));
        shapes
    }

    /// Begins a new file if one is due.
    fn begin(&mut self, now: &Arc<View>, now_ms: i64) -> io::Result<()> {
        let plots = now
            .areas()
            .map(|(_, area)| area.plots.len() + area.clusters.len());
        let live = plots.sum::<usize>()
            + now.works().iter().count()
            + now.works().all_ended().count()
            + now.paid().len()
            + self.others.len()
            + self.shapes.len()
            + 1;
        let is_due = self.is_foreign || self.things > 2 * live + FEW;
        let goal = match &self.to_copy {
            _ if is_due => Goal::Present,
            Some(_) => Goal::Copy(self.moment(now_ms).date()),
            None => return Ok(()),
        };
        if now_ms < self.paused_until_ms {
            return if self.is_foreign {
                Err(ErrorKind::ResourceBusy.into())
            } else {
                Ok(())
            };
        }
        let view = match goal {
            Goal::Present => Arc::clone(now),
            Goal::Copy(_) => self.to_copy.take().unwrap_or_else(|| Arc::clone(now)),
            Goal::Extra(_) => return Ok(()),
        };
        match self.new_file(goal.clone(), Arc::clone(&view)) {
            Ok(rewriting) => {
                self.rewriting = Some(rewriting);
                Ok(())
            }
            Err(error) => {
                self.pause(&goal, view, now_ms);
                self.failed(&goal, error).map(drop)
            }
        }
    }

    pub(super) fn new_file(&self, goal: Goal, view: Arc<View>) -> io::Result<Rewriting> {
        let mut file = NewFile::beside(&self.path_of(&goal))?;
        file.write_all(header().as_bytes())?;
        let shapes = self.shapes_with(&view);
        let areas = shapes.iter().map(|(area, shape)| {
            let mut line = Line::default();
            line.put(kind::AREAS, area, Some(shape));
            line
        });
        // Not in a copy: whoever goes back to it later would have the ground changed again.
        let has_works = goal == Goal::Present;
        let others = self.others.iter();
        let others = others
            .filter(|((kind, _), _)| has_works || ![kind::WORKS, kind::ORDERS].contains(&&**kind));
        let others = others.map(|((kind, name), content)| {
            let mut line = Line::default();
            line.put(kind.clone(), name, Some(content));
            line
        });
        let clusters = view.areas().flat_map(|(_, area)| {
            let clusters = area.clusters.iter();
            clusters.map(|cluster| {
                let mut line = Line::default();
                let name = format!("{};{}", area.name, cluster.name);
                line.put(kind::CLUSTERS, &name, Some(&cluster.write()));
                line
            })
        });
        let identities = view.areas().filter_map(|(_, area)| {
            let mut line = Line::default();
            let whose = Whose::of(area)?;
            line.put(kind::IDENTITIES, &area.name, Some(&whose.write()));
            Some(line)
        });
        // In a copy as well: it has what they were for.
        let paid = view.paid().iter().map(|number| {
            let mut line = Line::default();
            line.put(kind::PAYMENTS, &number.to_string(), Some(NOTED));
            line
        });
        let mut things = 1;
        for line in areas
            .chain(others)
            .chain(identities)
            .chain(clusters)
            .chain(paid)
        {
            things += line.count;
            write(&mut file, line)?;
        }
        if has_works {
            for (number, work) in view.works().iter() {
                let mut line = Line::default();
                put_work(&mut line, number, work)?;
                things += line.count;
                write(&mut file, line)?;
            }
            for (number, ended) in view.works().all_ended() {
                let mut line = Line::default();
                put_ended(&mut line, number, ended)?;
                things += line.count;
                write(&mut file, line)?;
            }
        }
        let left: Vec<_> = view
            .areas()
            .flat_map(|(area, content)| content.plots.iter().map(move |(plot, _)| (area, plot)))
            .collect();
        Ok(Rewriting {
            file,
            goal,
            view,
            left: left.into_iter(),
            shapes,
            things,
        })
    }

    /// Writes the next piece of the new file and puts it in its place at the end. Answers whether
    /// there is more.
    pub(super) fn go_on(&mut self, mut new: Rewriting) -> io::Result<bool> {
        for (area, plot) in new.left.by_ref().take(PIECE) {
            let Some(area) = new.view.area(area) else {
                continue;
            };
            let Some(plot) = area.plots.get(plot) else {
                continue;
            };
            let name = name(area, plot.id());
            let mut line = Line::default();
            line.put(kind::PLOTS, &name, Some(&self.content(&name, plot)?));
            new.things += 1;
            write(&mut new.file, line)?;
        }
        if new.left.len() > 0 {
            self.rewriting = Some(new);
            return Ok(true);
        }
        let path = self.path_of(&new.goal);
        if new.goal != Goal::Present {
            new.file.finish()?.put(&path)?;
            if let Goal::Copy(_) = new.goal {
                self.drop_old_copies();
            }
            return Ok(false);
        }
        // What has come since it was begun stands in the old file only.
        if let Some(saved) = &self.saved {
            let more = self.difference(&new.shapes, &new.view, saved)?;
            new.things += more.line.count;
            new.shapes = more.shapes;
            write(&mut new.file, more.line)?;
        }
        let file = new.file.finish()?;
        if self.is_foreign || self.look()? != self.seen {
            self.keep_foreign(&path)?;
        }
        file.put(&path)?;
        self.shapes = new.shapes;
        self.things = new.things;
        self.seen = self.look()?;
        self.lacks_end = false;
        self.is_foreign = false;
        self.kept = None;
        Ok(false)
    }

    /// Keeps what somebody else has made of the file. The plots in memory are the newer ones.
    fn keep_foreign(&mut self, path: &Path) -> io::Result<()> {
        let found = self.look()?;
        if found.is_none() {
            self.note("store.was-gone", None);
            return Ok(());
        }
        if found == self.kept {
            return Ok(());
        }
        let mut number = 1;
        let aside = loop {
            let name = format!("{FILE}.changed-{number}");
            if !self.folder.join(&name).try_exists()? {
                break name;
            }
            number += 1;
        };
        // A copy, so that there is a whole file at every moment.
        fs::copy(path, self.folder.join(&aside))?;
        self.kept = found;
        self.note("store.was-changed", Some(aside));
        Ok(())
    }

    fn note(&mut self, key: &'static str, arg: Option<String>) {
        let what = arg.into_iter().fold(Message::new(key), Message::arg);
        self.notes.push(Problem::of(FILE, what));
    }

    fn pause(&mut self, goal: &Goal, view: Arc<View>, now_ms: i64) {
        let pause = if self.is_foreign {
            SHORT_PAUSE_MS
        } else {
            PAUSE_MS
        };
        self.paused_until_ms = now_ms.saturating_add(pause);
        if let Goal::Copy(_) = goal {
            self.to_copy = Some(view);
        }
    }

    /// A new file that could not be written matters only if nothing is saved without it.
    fn failed(&mut self, goal: &Goal, error: io::Error) -> io::Result<bool> {
        if self.is_foreign {
            return Err(error);
        }
        let path = self.path_of(goal);
        let name = path.strip_prefix(&self.folder).unwrap_or(&path);
        let name = name.to_string_lossy().replace('\\', "/");
        self.notes.push(Problem::failed(name, &error));
        Ok(false)
    }

    fn path_of(&self, goal: &Goal) -> PathBuf {
        match goal {
            Goal::Present => self.path(),
            Goal::Copy(date) => self.folder.join(COPIES).join(format!("plots-{date}.log")),
            Goal::Extra(name) => self.folder.join(COPIES).join(name),
        }
    }

    /// The names of all copies, the oldest first.
    pub fn copies(&self) -> Vec<String> {
        let entries = fs::read_dir(self.folder.join(COPIES));
        let names = entries.into_iter().flatten().filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            copy_date(&name).is_some().then_some(name)
        });
        let mut names: Vec<_> = names.collect();
        names.sort_unstable();
        names
    }

    fn drop_old_copies(&mut self) {
        let names = self.copies();
        let old = names.len().saturating_sub(self.copies);
        for name in &names[..old] {
            if let Err(error) = fs::remove_file(self.folder.join(COPIES).join(name)) {
                let problem = Problem::failed(format!("{COPIES}/{name}"), &error);
                self.notes.push(problem);
            }
        }
    }

    /// Cuts off the end of the file from this byte on, and keeps it in a file of its own.
    pub fn cut(&self, from: usize, torn: &[u8]) -> io::Result<()> {
        files::write(&self.folder.join(format!("{FILE}.torn")), torn)?;
        let file = File::options().write(true).open(self.path())?;
        file.set_len(from as u64)?;
        file.sync_all()
    }
}

/// The date in the name of a copy.
pub(super) fn copy_date(name: &str) -> Option<&str> {
    let date = name.strip_prefix("plots-")?.strip_suffix(".log")?;
    let is_date = date.len() == 10 && date.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    is_date.then_some(date)
}

/// How a plot is called in the file.
pub(super) fn name(area: &Area, id: PlotId) -> String {
    format!("{};{id}", area.name)
}

pub(super) fn put_work(line: &mut Line, number: WorkNo, work: &Work) -> io::Result<()> {
    let content = work.write();
    let content = content.map_err(|error| io::Error::new(ErrorKind::InvalidData, error))?;
    line.put(kind::WORKS, &number.0.to_string(), Some(&content));
    Ok(())
}

fn put_ended(line: &mut Line, number: WorkNo, ended: &Ended) -> io::Result<()> {
    line.put(kind::ORDERS, &number.0.to_string(), Some(&ended.write()?));
    Ok(())
}

/// The first line of a file.
fn header() -> String {
    let mut line = Line::default();
    line.put(kind::FORMAT, "version", Some(&VERSION.to_string()));
    line.finish().unwrap_or_default()
}

fn write(file: &mut NewFile, line: Line) -> io::Result<()> {
    file.write_all(line.finish().unwrap_or_default().as_bytes())
}

/// The ground plan of an area as it stands in the file.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Shape {
    /// Only if it is not the name of the area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<String>,
    pub size: u32,
    /// Along z, if that is another number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    pub road: u32,
    /// Where cell 1;1 begins, if that is not at 0, 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<[i32; 2]>,
    /// The ids at the ends, if there are ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<[[i32; 2]; 2]>,
}

impl Shape {
    pub fn of(area: &Area) -> Self {
        let grid = area.plots.grid();
        let [size, depth] = grid.size().map(i32::unsigned_abs);
        let road = grid.road().unsigned_abs();
        let limits = grid.limits();
        let whole = Grid::of_sides(grid.offset(), [size, depth], road, None);
        let is_whole = whole.is_ok_and(|whole| whole.limits() == limits);
        Self {
            world: (area.world != area.name).then(|| area.world.to_string()),
            size,
            depth: (depth != size).then_some(depth),
            road,
            offset: Some(grid.offset()).filter(|offset| *offset != [0, 0]),
            limits: (!is_whole).then(|| [limits.min, limits.max].map(|id| [id.x, id.z])),
        }
    }

    /// `None` if it is none.
    pub fn read(json: &str) -> Option<Self> {
        serde_json::from_str(json).ok()
    }

    pub fn write(&self) -> String {
        // Numbers and a text can always be written.
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn grid(&self) -> Option<Grid> {
        let limits = self.limits.map(|ends| {
            let [min, max] = ends.map(|[x, z]| PlotId::new(x, z));
            Limits { min, max }
        });
        Grid::of_sides(
            self.offset.unwrap_or_default(),
            [self.size, self.depth.unwrap_or(self.size)],
            self.road,
            limits,
        )
        .ok()
    }
}

/// What a line of the console says that is good to know and no mistake.
pub(super) fn notice(what: Message) -> Problem {
    Problem::of(FILE, what.tone(Tone::Quiet))
}
