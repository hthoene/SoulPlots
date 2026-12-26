//! What an admin asks for besides: a copy that stays, a file to read, and whether the file on the
//! disk says the same as the memory. Changes wait to be written meanwhile, but nobody else does.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind, Write as _};
use std::sync::Arc;

use soulkit::files::{NewFile, Problem};
use soulkit::message::Message;

use super::disk::{Disk, Goal, name};
use super::fault::Fault;
use super::line::read as read_line;
use super::{COPIES, EXPORTS, FILE, Store, kind, load};
use crate::flag::Reading;
use crate::view::View;

/// So many differences are named one by one.
const NAMED: usize = 10;

/// What came of comparing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checked {
    /// The plots that are the same in the file and in memory.
    pub plots: usize,
    /// The copies that can be read from end to end.
    pub copies: usize,
    /// What differs or cannot be read, the first ones only.
    pub wrong: Vec<Problem>,
    /// How many more there are.
    pub more: usize,
}

impl Checked {
    fn add(&mut self, file: &str, line: Option<usize>, key: &str, what: Message) {
        if self.wrong.len() == NAMED {
            self.more += 1;
            return;
        }
        self.wrong.push(Problem {
            file: file.to_owned(),
            line,
            key: key.to_owned(),
            what,
        });
    }
}

impl Store {
    /// Writes a copy of the plots as they are now, which stays until somebody deletes it. Answers
    /// its name in the plugin's folder.
    pub fn back_up(&self, now_ms: i64) -> io::Result<String> {
        self.if_read()?;
        let mut disk = self.disk();
        // One that is being written goes on afterwards.
        let other = disk.rewriting.take();
        let result = disk.back_up(&self.get(), now_ms);
        disk.rewriting = other;
        result
    }

    /// Writes everything into one JSON file, a line for each plot. Answers its name in the plugin's
    /// folder.
    pub fn export(&self, now_ms: i64) -> io::Result<String> {
        self.if_read()?;
        let disk = self.disk();
        disk.export(&self.get(), now_ms)
    }

    /// Writes what is not on the disk yet, and compares the file with the memory.
    pub fn check(&self, reading: &Reading<'_>) -> io::Result<Checked> {
        self.if_read()?;
        let mut disk = self.disk();
        let now = self.get();
        let is_more = disk.save(&now, reading.now_ms);
        self.note(&disk, is_more.as_ref().err());
        let checked = is_more.and_then(|_| disk.check(&now, reading));
        self.tell(disk);
        checked
    }

    fn if_read(&self) -> io::Result<()> {
        if self.is_read() {
            Ok(())
        } else {
            Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("{FILE} is damaged"),
            ))
        }
    }
}

impl Disk {
    /// A name nobody has used, made from the time.
    fn free_name(&self, folder: &str, ending: &str, now_ms: i64) -> io::Result<String> {
        let at = self.moment(now_ms);
        let (hour, minute, second) = (at.hour, at.minute, at.second);
        let moment = format!("{}-{hour:02}{minute:02}{second:02}", at.date());
        let mut number = 1;
        loop {
            let name = match number {
                1 => format!("plots-{moment}.{ending}"),
                _ => format!("plots-{moment}-{number}.{ending}"),
            };
            if !self.folder.join(folder).join(&name).try_exists()? {
                return Ok(name);
            }
            number += 1;
        }
    }

    fn back_up(&mut self, now: &Arc<View>, now_ms: i64) -> io::Result<String> {
        let name = self.free_name(COPIES, "log", now_ms)?;
        let mut next = Some(self.new_file(Goal::Extra(name.clone()), Arc::clone(now))?);
        while let Some(piece) = next.take() {
            if self.go_on(piece)? {
                next = self.rewriting.take();
            }
        }
        Ok(format!("{COPIES}/{name}"))
    }

    fn export(&self, now: &View, now_ms: i64) -> io::Result<String> {
        let target = format!("{EXPORTS}/{}", self.free_name(EXPORTS, "json", now_ms)?);
        let mut file = NewFile::beside(&self.folder.join(&target))?;
        file.write_all(b"{")?;
        let kinds = [kind::AREAS, kind::CLUSTERS, kind::PLOTS];
        let own = |other: &str| kinds.contains(&other);
        let others = self.others.keys().map(|(kind, _)| kind.as_str());
        let more: HashSet<_> = others.filter(|other| !own(other)).collect();
        for (at, kind) in kinds.into_iter().chain(more).enumerate() {
            let before = if at == 0 { "" } else { "," };
            write!(file, "{before}\n{}: {{", quoted(kind))?;
            let mut count = 0;
            let mut put = |name: &str, content: &str| {
                let comma = if count == 0 { "" } else { "," };
                count += 1;
                write!(file, "{comma}\n{}: {content}", quoted(name))
            };
            let others = self.others.iter();
            for ((_, name), content) in others.filter(|((other, _), _)| other == kind) {
                put(name, content)?;
            }
            match kind {
                kind::AREAS => {
                    let shapes = self.shapes_with(now);
                    shapes
                        .iter()
                        .try_for_each(|(area, shape)| put(area, shape))?;
                }
                kind::CLUSTERS => {
                    for (_, area) in now.areas() {
                        for cluster in area.clusters.iter() {
                            let name = format!("{};{}", area.name, cluster.name);
                            put(&name, &cluster.write())?;
                        }
                    }
                }
                kind::PLOTS => {
                    for (_, area) in now.areas() {
                        for (_, plot) in area.plots.iter() {
                            let name = name(area, plot.id());
                            put(&name, &self.content(&name, plot)?)?;
                        }
                    }
                }
                _ => {}
            }
            file.write_all(b"\n}")?;
        }
        file.write_all(b"\n}\n")?;
        file.finish()?.put(&self.folder.join(&target))?;
        Ok(target)
    }

    fn check(&self, now: &View, reading: &Reading<'_>) -> io::Result<Checked> {
        let mut checked = Checked::default();
        let bytes = match fs::read(self.path()) {
            // Nothing was ever changed.
            Err(error) if error.kind() == ErrorKind::NotFound && self.seen.is_none() => Vec::new(),
            read => read?,
        };
        let mut found = HashMap::new();
        for (at, line) in lines(&bytes) {
            match read_line(line) {
                Ok(entries) => {
                    for entry in entries
                        .into_iter()
                        .filter(|entry| entry.kind == kind::PLOTS)
                    {
                        found.insert(entry.name, (at, entry.content));
                    }
                }
                Err(bad) => checked.add(FILE, Some(at), "", Fault::Line(bad).message()),
            }
        }
        for (_, area) in now.areas() {
            for (_, plot) in area.plots.iter() {
                let name = name(area, plot.id());
                let Some((line, Some(json))) = found.remove(&*name) else {
                    checked.add(FILE, None, &name, Message::new("store.missing"));
                    continue;
                };
                match load::plot(&name, json, reading) {
                    Ok((read, _)) if read == *plot => checked.plots += 1,
                    Ok(_) => checked.add(FILE, Some(line), &name, Message::new("store.differs")),
                    Err(fault) => checked.add(FILE, Some(line), &name, fault.message()),
                }
            }
        }
        let is_kept = |name: &Cow<'_, str>| {
            let key = (kind::PLOTS.to_owned(), name.to_string());
            self.others.contains_key(&key)
        };
        let surplus = found
            .into_iter()
            .filter(|(name, entry)| entry.1.is_some() && !is_kept(name));
        let mut surplus: Vec<_> = surplus.map(|(name, (line, _))| (line, name)).collect();
        surplus.sort_unstable();
        for (line, name) in surplus {
            checked.add(FILE, Some(line), &name, Message::new("store.surplus"));
        }
        self.check_copies(&mut checked)?;
        Ok(checked)
    }

    fn check_copies(&self, checked: &mut Checked) -> io::Result<()> {
        let files = match fs::read_dir(self.folder.join(COPIES)) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            files => files?,
        };
        for file in files {
            let file = file?;
            let name = file.file_name().to_string_lossy().into_owned();
            if file.path().extension().is_none_or(|ending| ending != "log") {
                continue;
            }
            let bytes = fs::read(file.path())?;
            let mut lines = lines(&bytes);
            let bad = lines.find_map(|(at, line)| Some((at, read_line(line).err()?)));
            match bad {
                None => checked.copies += 1,
                Some((at, bad)) => {
                    let name = format!("{COPIES}/{name}");
                    checked.add(&name, Some(at), "", Fault::Line(bad).message());
                }
            }
        }
        Ok(())
    }
}

/// The lines of a file with their numbers.
fn lines(bytes: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    (1..).zip(bytes.split(|&byte| byte == b'\n'))
}

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}
