//! Which world the plots of an area belong to. An area has the name of its world, and a new world
//! can have the name of an old one: then it keeps the plots or, if it is to start empty, everything
//! of the old one is put aside, and its own comes back if it was put aside before.
//!
//! What is put aside stays in the file as that of an area nobody has, called
//! `plotworld@20261225-201500-<uuid>`: plots, clusters and works, with its identity. All of an
//! exchange stands in one line. Backups and the ground of single plots lie in files of their own;
//! those that a crash has left on the way find back by [`tidy`].

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use soulkit::records::Rest;
use soulkit::{files, uuid};
use soulkit_protect::Follow;

use super::disk::{Disk, name, put_work};
use super::line::Line;
use super::{FILE, Store, kind, load};
use crate::backup::folder_name;
use crate::flag::Reading;
use crate::original::Originals;
use crate::set::Plots;
use crate::view::{Area, AreaNo, Cluster, View, WorkNo};
use crate::work::Work;

/// What has happened to an area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exchanged {
    /// Its full name.
    pub area: Arc<str>,
    /// What the plots of another world are called now.
    pub aside: Option<String>,
    /// What those of its world were called.
    pub back: Option<String>,
}

type Others = BTreeMap<(String, String), Box<str>>;

/// What an area gets.
struct Next {
    area: AreaNo,
    /// What it has goes aside as that of this world. `None`: it has nothing.
    leaves: Option<u128>,
    /// The name under which its new plots were put aside.
    back: Option<String>,
    /// Those stay there, too.
    is_copy: bool,
    /// The world it belongs to from now on. `None`: that one was deleted.
    world: Option<u128>,
}

impl Store {
    /// Gives the areas that wait for it the plots of the world with this identity, which is loaded
    /// under their name now, and opens them. Touches files.
    pub fn exchange(
        &self,
        follow: &impl Follow<View>,
        world: u128,
        reading: &Reading<'_>,
    ) -> io::Result<Vec<Exchanged>> {
        let mut disk = self.ready(reading.now_ms)?;
        let view = self.get();
        let waiting = view
            .areas()
            .filter(|(_, area)| area.replaced_by == Some(world));
        let all: Vec<_> = waiting
            .map(|(number, area)| Next {
                area: number,
                leaves: Some(area.identity.unwrap_or(world)),
                back: newest(&disk.others, &area.name, Some(world)),
                is_copy: false,
                world: Some(world),
            })
            .collect();
        self.swap(&mut disk, follow, &all, reading)
    }

    /// The world `gone` was deleted on purpose, or the world `next` was put in its place: what is
    /// still its own in the areas of this world goes aside, also if another world has kept it by the
    /// name meanwhile, and `next` gets what was put aside for it, perhaps under the `former` name of
    /// its world. Nothing happens if that is so already. Touches files.
    pub fn part(
        &self,
        follow: &impl Follow<View>,
        world: &str,
        gone: u128,
        next: Option<(u128, &str)>,
        reading: &Reading<'_>,
    ) -> io::Result<Vec<Exchanged>> {
        let mut disk = self.ready(reading.now_ms)?;
        let view = self.get();
        let own = view.areas().filter(|(_, area)| {
            area.is_in(world) && (area.identity == Some(gone) || area.before == Some(gone))
        });
        let all: Vec<_> = own
            .map(|(number, area)| {
                let holds = area.identity.filter(|holds| *holds != gone);
                let back = next.and_then(|(next, former)| {
                    let former = area.name_in(former);
                    let others = &disk.others;
                    newest(others, &area.name, Some(next))
                        .or_else(|| newest(others, &former, Some(next)))
                });
                Next {
                    area: number,
                    leaves: Some(gone),
                    back,
                    is_copy: false,
                    world: area
                        .replaced_by
                        .or(holds)
                        .or_else(|| next.map(|(next, _)| next)),
                }
            })
            .collect();
        self.swap(&mut disk, follow, &all, reading)
    }

    /// Gives the areas of a world that have no plots those the areas of the `former` one had when it
    /// was put aside with the identity `whose`. A copy leaves them there as well. Touches files.
    pub fn bring_back(
        &self,
        follow: &impl Follow<View>,
        world: &str,
        (former, whose): (&str, u128),
        is_copy: bool,
        reading: &Reading<'_>,
    ) -> io::Result<Vec<Exchanged>> {
        let mut disk = self.ready(reading.now_ms)?;
        let view = self.get();
        let free = view
            .areas()
            .filter(|(_, area)| area.is_in(world) && area.is_open && !area.has_any());
        let all: Vec<_> = free
            .filter_map(|(number, area)| {
                let back = newest(&disk.others, &area.name_in(former), Some(whose))?;
                Some(Next {
                    area: number,
                    leaves: None,
                    back: Some(back),
                    is_copy,
                    world: area.identity.or((!is_copy).then_some(whose)),
                })
            })
            .collect();
        self.swap(&mut disk, follow, &all, reading)
    }

    /// Gives an area, and those of its world that were put aside together with it, what was put
    /// aside last, whichever world that was of. What they have now is put aside in turn. Without
    /// anything there nothing changes. Touches files.
    pub fn take_back(
        &self,
        follow: &impl Follow<View>,
        area: AreaNo,
        reading: &Reading<'_>,
    ) -> io::Result<Vec<Exchanged>> {
        let mut disk = self.ready(reading.now_ms)?;
        let view = self.get();
        let known = view.area(area).filter(|area| area.is_open);
        let Some((area, world)) = known.and_then(|area| Some((area, area.identity?))) else {
            return Ok(Vec::new());
        };
        let beside = view
            .areas()
            .filter(|(_, other)| other.is_open && other.world == area.world);
        let mut all: Vec<_> = beside
            .filter_map(|(number, area)| Some((number, newest(&disk.others, &area.name, None)?)))
            .collect();
        let last = all.iter().map(|(_, name)| time_of(name).to_owned()).max();
        all.retain(|(_, name)| Some(time_of(name)) == last.as_deref());
        let all: Vec<_> = all
            .into_iter()
            .map(|(area, name)| Next {
                area,
                leaves: Some(world),
                back: Some(name),
                is_copy: false,
                world: Some(world),
            })
            .collect();
        self.swap(&mut disk, follow, &all, reading)
    }

    /// The disk with everything written.
    fn ready(&self, now_ms: i64) -> io::Result<std::sync::MutexGuard<'_, Disk>> {
        let mut disk = self.disk();
        if disk.saved.is_none() {
            let what = format!("{FILE} is damaged");
            return Err(io::Error::new(ErrorKind::InvalidData, what));
        }
        let now = self.get();
        // The copy of the day must not hold plots twice, as those of both worlds.
        disk.copy_today(&now, now_ms);
        let saved = disk.save_at_once(&now, now_ms);
        self.note(&disk, saved.as_ref().err());
        saved.map(|()| disk)
    }

    fn swap(
        &self,
        disk: &mut Disk,
        follow: &impl Follow<View>,
        all: &[Next],
        reading: &Reading<'_>,
    ) -> io::Result<Vec<Exchanged>> {
        if all.is_empty() {
            return Ok(Vec::new());
        }
        let done = self.state.change(follow, |now| {
            let before = (disk.others.clone(), disk.rests.clone());
            let swapped = Swap::new(disk, now.clone(), reading).all(all);
            if swapped.is_err() {
                (disk.others, disk.rests) = before;
            }
            swapped
        });
        self.note(disk, done.as_ref().err());
        done
    }

    /// Brings files back to their areas that a crash has left between two names. At the start,
    /// after [`Store::load`]. Touches files.
    pub fn tidy_exchanged(&self) -> io::Result<()> {
        let disk = self.disk();
        if disk.saved.is_none() {
            return Ok(());
        }
        let view = self.get();
        let mut areas = view.areas();
        areas.try_for_each(|(_, area)| tidy(&disk, &area.name))
    }
}

/// Areas on their way to other plots.
struct Swap<'a> {
    disk: &'a mut Disk,
    view: View,
    reading: &'a Reading<'a>,
    /// What stands in the file under other names than the view says.
    line: Line,
    /// Files that go back once the line is written.
    back: Vec<(String, Arc<str>)>,
}

impl<'a> Swap<'a> {
    fn new(disk: &'a mut Disk, view: View, reading: &'a Reading<'a>) -> Self {
        Self {
            disk,
            view,
            reading,
            line: Line::default(),
            back: Vec::new(),
        }
    }

    fn all(mut self, all: &[Next]) -> io::Result<(View, Vec<Exchanged>)> {
        let time = self.free_time(all);
        let mut done = Vec::new();
        for next in all {
            let Some(area) = self.view.area(next.area) else {
                continue;
            };
            let area = Arc::clone(&area.name);
            tidy(self.disk, &area)?;
            let aside = match next.leaves {
                Some(whose) => self.put_aside(next.area, &area, &time, whose)?,
                None => None,
            };
            if let Some(back) = &next.back {
                self.bring(next.area, &area, back, next.is_copy)?;
            }
            let Some(own) = self.view.area_mut(next.area) else {
                continue;
            };
            own.identity = next.world;
            own.is_gone = next.world.is_none() && next.leaves.is_some();
            own.before = None;
            own.is_told = false;
            own.is_open |= own.replaced_by.take().is_some();
            // Whether there is ground for it nobody has looked yet.
            own.is_unsure |= own.is_single();
            done.push(Exchanged {
                area,
                aside,
                back: next.back.clone(),
            });
        }
        self.restore_works();
        self.disk
            .write_exchange(&Arc::new(self.view.clone()), self.line, self.reading.now_ms)?;
        for (aside, area) in self.back {
            // What fails now is found again at the next start.
            let _ = move_files(&self.disk.folder, &aside, &area);
        }
        Ok((self.view, done))
    }

    /// A time nothing of these areas was put aside at.
    fn free_time(&self, all: &[Next]) -> String {
        let mut now = UNIX_EPOCH + Duration::from_millis(self.reading.now_ms.max(0).unsigned_abs());
        loop {
            let time = files::time_name(now);
            let mut areas = all.iter().filter_map(|next| self.view.area(next.area));
            if !areas.any(|area| of_area(&self.disk.others, &area.name).any(|n| time_of(n) == time))
            {
                return time;
            }
            now += Duration::from_secs(1);
        }
    }

    fn put(&mut self, kind: &'static str, name: String, content: String) {
        self.line.put(kind, &name, Some(&content));
        let key = (kind.to_owned(), name);
        self.disk.others.insert(key, content.into());
    }

    fn take(&mut self, kind: &'static str, name: &str) -> Option<Box<str>> {
        let content = self
            .disk
            .others
            .remove(&(kind.to_owned(), name.to_owned()))?;
        self.line.put(kind, name, None);
        Some(content)
    }

    fn fetch(&mut self, kind: &'static str, name: &str, is_copy: bool) -> Box<str> {
        let content = if is_copy {
            let key = (kind.to_owned(), name.to_owned());
            self.disk.others.get(&key).cloned()
        } else {
            self.take(kind, name)
        };
        content.unwrap_or_default()
    }

    /// Everything an area has gets another name. `None`: it has nothing.
    fn put_aside(
        &mut self,
        number: AreaNo,
        area: &Arc<str>,
        time: &str,
        world: u128,
    ) -> io::Result<Option<String>> {
        let Some(old) = self.view.area(number).cloned() else {
            return Ok(None);
        };
        let aside = format!("{area}@{time}-{}", uuid::write(world));
        let is_here = |work: &Work| work.places().any(|place| place.area == *area);
        let works = self.view.works().iter().filter(|(_, work)| is_here(work));
        let works: Vec<_> = works.map(|(work, _)| work).collect();
        if old.plots.is_empty()
            && old.clusters.is_empty()
            && works.is_empty()
            && !has_files(&self.disk.folder, area)?
        {
            return Ok(None);
        }
        move_files(&self.disk.folder, area, &aside)?;
        self.put(kind::IDENTITIES, aside.clone(), Whose::is(world).write());
        for (_, plot) in old.plots.iter() {
            let key = name(&old, plot.id());
            let content = self.disk.content(&key, plot)?;
            self.disk.rests.remove(&key);
            self.put(kind::PLOTS, format!("{aside};{}", plot.id()), content);
        }
        for cluster in old.clusters.iter() {
            let key = format!("{aside};{}", cluster.name);
            self.put(kind::CLUSTERS, key, cluster.write());
        }
        for work in works {
            if let Some(left) = self.view.leave_work(work) {
                self.keep_work(work, &left)?;
            }
        }
        self.rename_works(area, &aside)?;
        if let Some(own) = self.view.area_mut(number) {
            own.plots = Plots::new(*old.plots.grid());
            own.clusters = Arc::default();
        }
        Ok(Some(aside))
    }

    /// What was put aside belongs to the area again, which has nothing.
    fn bring(
        &mut self,
        number: AreaNo,
        area: &Arc<str>,
        aside: &str,
        is_copy: bool,
    ) -> io::Result<()> {
        if !is_copy {
            self.take(kind::IDENTITIES, aside);
        }
        let start = format!("{aside};");
        let of_kind = |others: &Others, kind: &str| -> Vec<String> {
            let names = others.keys().filter(|(other, _)| other == kind);
            let names = names.filter(|(_, name)| name.starts_with(&start));
            names.map(|(_, name)| name.clone()).collect()
        };
        let mut plots = Vec::new();
        for key in of_kind(&self.disk.others, kind::PLOTS) {
            let content = self.fetch(kind::PLOTS, &key, is_copy);
            let read = load::plot(&key, &content, self.reading);
            let (plot, rest) = read.map_err(|fault| {
                let what = format!("{key}: {}", fault.message().render(&|_| None));
                io::Error::new(ErrorKind::InvalidData, what)
            })?;
            plots.push((plot, rest, content));
        }
        plots.sort_by_key(|(plot, ..)| (plot.claimed_ms, plot.id()));
        let mut clusters = Vec::new();
        for key in of_kind(&self.disk.others, kind::CLUSTERS) {
            let content = self.fetch(kind::CLUSTERS, &key, is_copy);
            let own = key.strip_prefix(&start).unwrap_or_default();
            let cluster = Cluster::read(own, &content);
            clusters.push(cluster.map_err(|why| io::Error::new(ErrorKind::InvalidData, why))?);
        }
        clusters.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        let mut rests: HashMap<String, Rest> = HashMap::new();
        let mut outside = Vec::new();
        if let Some(own) = self.view.area_mut(number) {
            let grid = *own.plots.grid();
            let limits = grid.limits();
            for (plot, rest, content) in plots {
                let key = name(own, plot.id());
                let is_within = plot.lots().iter().all(|lot| limits.has(lot.id()));
                // As when the file is read: they come back when the area is large enough.
                if !is_within || own.plots.insert(plot).is_err() {
                    outside.push((key, content));
                } else if let Some(rest) = rest {
                    rests.insert(key, rest);
                }
            }
            own.clusters = clusters.into();
        }
        for (key, content) in outside {
            self.put(kind::PLOTS, key, content.into());
        }
        self.disk.rests.extend(rests);
        if is_copy {
            // Its backups and works stay with the other one.
            return Originals::of(&self.disk.folder).copy(aside, area);
        }
        self.rename_works(aside, area)?;
        self.back.push((aside.to_owned(), Arc::clone(area)));
        Ok(())
    }

    fn keep_work(&mut self, number: WorkNo, work: &Work) -> io::Result<()> {
        put_work(&mut self.line, number, work)?;
        let key = (kind::WORKS.to_owned(), number.0.to_string());
        let content = work
            .write()
            .map_err(|error| io::Error::new(ErrorKind::InvalidData, error))?;
        self.disk.others.insert(key, content.into());
        Ok(())
    }

    /// The works in the file that wait for an area.
    fn waiting(&self) -> Vec<(WorkNo, Work)> {
        let works = self.disk.others.iter();
        let works = works.filter(|((kind, _), _)| kind == kind::WORKS);
        works
            .filter_map(|((_, number), json)| {
                Some((WorkNo(number.parse().ok()?), Work::read(json).ok()?))
            })
            .collect()
    }

    /// Those that wait for one name wait for another now.
    fn rename_works(&mut self, from: &str, to: &str) -> io::Result<()> {
        for (number, mut work) in self.waiting() {
            if work.rename_area(from, to) {
                self.keep_work(number, &work)?;
            }
        }
        Ok(())
    }

    /// Puts back the works whose areas are all there.
    fn restore_works(&mut self) {
        for (number, work) in self.waiting() {
            if self.view.return_work(number, work) {
                let key = (kind::WORKS.to_owned(), number.0.to_string());
                self.disk.others.remove(&key);
            }
        }
    }
}

/// Whether something was put aside under this name.
pub(super) fn is_aside(name: &str) -> bool {
    parts(name).is_some()
}

/// The name of the area, the time, and the identity of the world.
fn parts(name: &str) -> Option<(&str, &str, u128)> {
    const TIME: usize = "20260101-000000".len();
    let (area, rest) = name.rsplit_once('@')?;
    let (time, world) = rest.split_at_checked(TIME)?;
    Some((area, time, uuid::read(world.strip_prefix('-')?)?))
}

fn time_of(name: &str) -> &str {
    parts(name).map_or("", |(_, time, _)| time)
}

/// The names under which something of an area was put aside.
fn of_area<'a>(others: &'a Others, area: &'a str) -> impl Iterator<Item = &'a str> {
    let names = others.keys().filter(|(kind, _)| kind == kind::IDENTITIES);
    let names = names.map(|(_, name)| &**name);
    names.filter(move |name| parts(name).is_some_and(|(own, ..)| own.eq_ignore_ascii_case(area)))
}

/// What was put aside last, of one world or of any.
fn newest(others: &Others, area: &str, world: Option<u128>) -> Option<String> {
    let all = of_area(others, area).filter(|name| {
        let own = parts(name).map(|(_, _, world)| world);
        world.is_none() || own == world
    });
    all.max_by_key(|name| time_of(name)).map(str::to_owned)
}

/// Whose the plots of an area are, as it stands in the file: the UUID of the world, then ` told` if
/// [`Area::is_told`] and ` was <uuid>` for [`Area::before`]; `gone` if [`Area::is_gone`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Whose {
    world: Option<u128>,
    before: Option<u128>,
    is_told: bool,
    is_gone: bool,
}

impl Whose {
    fn is(world: u128) -> Self {
        Self {
            world: Some(world),
            ..Self::default()
        }
    }

    /// `None`: nobody knows.
    pub(super) fn of(area: &Area) -> Option<Self> {
        let whose = Self {
            world: area.identity,
            before: area.before,
            is_told: area.is_told,
            is_gone: area.is_gone,
        };
        (area.identity.is_some() || area.is_gone).then_some(whose)
    }

    pub(super) const fn tell(self, area: &mut Area) {
        area.identity = self.world;
        area.before = self.before;
        area.is_told = self.is_told;
        area.is_gone = self.is_gone;
    }

    pub(super) fn write(self) -> String {
        let Some(world) = self.world else {
            return "\"gone\"".to_owned();
        };
        let told = if self.is_told { " told" } else { "" };
        let before = self
            .before
            .map(|world| format!(" was {}", uuid::write(world)));
        format!(
            "\"{}{told}{}\"",
            uuid::write(world),
            before.unwrap_or_default()
        )
    }

    pub(super) fn read(json: &str) -> Option<Self> {
        let text = json.strip_prefix('"')?.strip_suffix('"')?;
        if text == "gone" {
            return Some(Self {
                is_gone: true,
                ..Self::default()
            });
        }
        let (text, before) = match text.split_once(" was ") {
            Some((text, before)) => (text, Some(uuid::read(before)?)),
            None => (text, None),
        };
        let world = text.strip_suffix(" told");
        Some(Self {
            before,
            is_told: world.is_some(),
            ..Self::is(uuid::read(world.unwrap_or(text))?)
        })
    }
}

/// Where the backups of an area lie, and the ground of a single plot from before.
fn places(folder: &Path, area: &str) -> [PathBuf; 2] {
    [
        folder.join(crate::backup::FOLDER).join(folder_name(area)),
        Originals::of(folder).path(area),
    ]
}

fn has_files(folder: &Path, area: &str) -> io::Result<bool> {
    let [backups, ground] = places(folder, area);
    Ok(backups.try_exists()? || ground.try_exists()?)
}

/// Files of one name get another. What is there already stays.
fn move_files(folder: &Path, from: &str, to: &str) -> io::Result<()> {
    for (from, to) in places(folder, from).into_iter().zip(places(folder, to)) {
        if from.try_exists()? && !to.try_exists()? {
            fs::rename(from, to)?;
        }
    }
    Ok(())
}

/// Files under a name the file with the plots does not know were on their way when the server
/// stopped, to it or from it. They belong to the area.
fn tidy(disk: &Disk, area: &str) -> io::Result<()> {
    let known: Vec<_> = of_area(&disk.others, area)
        .map(|name| places(&disk.folder, name))
        .collect();
    for (at, own) in places(&disk.folder, area).into_iter().enumerate() {
        let start = places(&disk.folder, &format!("{area}@"));
        let ending = ".ground";
        let start = start[at].file_name().map(|name| name.to_string_lossy());
        let start = start.unwrap_or_default();
        let start = start.strip_suffix(ending).unwrap_or(&start).to_owned();
        let entries = match own.parent().map(fs::read_dir) {
            Some(Ok(entries)) => entries,
            Some(Err(error)) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => continue,
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let is_known = known.iter().any(|places| places[at] == entry.path());
            if name.to_string_lossy().starts_with(&start) && !is_known && !own.try_exists()? {
                fs::rename(entry.path(), &own)?;
            }
        }
    }
    Ok(())
}
