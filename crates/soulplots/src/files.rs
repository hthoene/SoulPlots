//! The files of the plugin while it runs: settings, areas and plots.

use std::fmt;
use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use souledit_core::common::state::StateId;
use souledit_core::upgrade::{UpgradeRoom, Upgraders};
use souledit_world::{Tables, Tagging, Upgrader, read_tables};
use soulkit::command::Sender;
use soulkit::config::Current;
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit_protect::{Follow, State};
use soulkit_server::api::Tell;
use soulkit_server::grants::Grant;
use soulkit_server::sdk::{Ctx, Result, error, scheduler};
use soulkit_server::{PlayerData, Soon, Texts, Wait, clock, grants};
use soulplots_api as api;
use soulplots_commands::{Renewed, Saved};
use soulplots_core::flag::{Foreign, NoFlag, Reading, StateTable};
use soulplots_core::import::{self, Staged};
use soulplots_core::original::Originals;
use soulplots_core::profile::Profile;
use soulplots_core::settings::{self, AreaSettings, Areas, Edit, Presets, Settings, Stored};
use soulplots_core::store::{Checked, Closed, Exchanged, Plan, Planned, Store, Written};
use soulplots_core::view::{AreaNo, View};
use soulplots_core::work::states_with_data;

/// What has changed is on the disk half a second later.
const WAIT: Wait = Wait {
    quiet: Duration::from_millis(500),
    most: Duration::from_millis(500),
};

/// What an import could not take over.
const REPORT: &str = "import-report.txt";

/// The names of flags that are new, and why others cannot be used.
pub type Described = (Vec<Arc<str>>, Vec<(Arc<str>, NoFlag)>);

/// See the module. Copies share it.
#[derive(Clone)]
pub struct Files {
    shared: Arc<Shared>,
    saving: Soon,
}

impl fmt::Debug for Files {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Files")
            .field("folder", &self.shared.folder)
            .finish_non_exhaustive()
    }
}

/// Why areas have not changed.
#[derive(Debug)]
pub enum NotChanged<E> {
    /// Whoever wanted to change them has thought better of it.
    Refused(E),
    /// Values are not allowed. The keys begin with the area.
    Wrong(Vec<Problem>),
    /// The file cannot be read or written.
    File(Box<Problem>),
}

struct Shared {
    folder: PathBuf,
    /// `config.toml`.
    config: Arc<Current<Settings>>,
    /// What is wrong with that as it was read last.
    wrong: Mutex<Vec<Problem>>,
    /// What of it is in force.
    settings: State<Settings>,
    areas: State<Areas>,
    /// What players can choose for the parts of a plot.
    presets: State<Presets>,
    store: Store,
    /// What follows when the changes up to now are on the disk.
    waiting: Mutex<Vec<Saved>>,
    /// Read when the first area needs them, else in the background. Their tags are those of the
    /// data packs as they were loaded last.
    tables: State<Option<Tables>>,
    /// One reads them at a time.
    reading_tables: Mutex<()>,
    /// Bounds the memory for upgrades of schematics.
    upgrades: Arc<UpgradeRoom>,
    /// Where texts go, as soon as there is something that knows them.
    texts: OnceLock<Arc<Texts>>,
    /// One reads files at a time.
    reading: Mutex<()>,
    /// Whether the plots of an import have come in since the start.
    is_import_in: AtomicBool,
    /// Tells other plugins when plots are on the disk.
    news: Tell<api::Saved>,
}

impl Files {
    /// The files of this folder; `plots` is where the plots are going to be. The second answer is what
    /// is wrong with them. Touches files.
    pub fn open(
        folder: PathBuf,
        plots: Arc<State<View>>,
        news: Tell<api::Saved>,
    ) -> (Self, Vec<Problem>) {
        let (config, problems) = Current::open(folder.join(settings::FILE));
        let mut wrong = problems.clone();
        wrong.retain(|problem| !problem.is_notice());
        let (settings, mut problems) =
            settings::without_doubt((Settings::clone(&config.get()), problems));
        let mut areas = Areas::load(&folder, &settings.area_defaults, &problems);
        problems.extend(areas.pin(&folder));
        problems.extend_from_slice(areas.problems());
        let (presets, more) = Presets::load(&folder);
        problems.extend(more);
        let shared = Arc::new_cyclic(|this: &std::sync::Weak<Shared>| {
            let this = this.clone();
            let report = move |problem| {
                if let Some(this) = this.upgrade() {
                    this.log(&[problem]);
                }
            };
            Shared {
                store: Store::new(plots, folder.clone(), report),
                folder,
                config: Arc::new(config),
                wrong: Mutex::new(wrong),
                settings: State::new(settings),
                areas: State::new(areas),
                presets: State::new(presets),
                waiting: Mutex::default(),
                tables: State::new(None),
                reading_tables: Mutex::default(),
                upgrades: Arc::default(),
                texts: OnceLock::new(),
                reading: Mutex::default(),
                is_import_in: AtomicBool::new(false),
                news,
            }
        });
        shared.store.count_days_by(clock::offset);
        let saved = Arc::clone(&shared);
        let saving = Soon::pieces("plots.log", WAIT, move || saved.save());
        (Self { shared, saving }, problems)
    }

    /// The settings go to these texts: colours, and what stands in front of answers.
    pub fn speak_with(&self, texts: &Arc<Texts>) {
        self.shared.texts.get_or_init(|| Arc::clone(texts));
        self.shared.use_looks();
    }

    /// Tells the console what does not work without a grant, if it is missing.
    pub fn tell_missing(&self, grant: &Grant) {
        if let Some(texts) = self.shared.texts.get() {
            grants::tell_missing(texts, [grant]);
        }
    }

    /// A folder from the settings, which can lie in that of the plugin.
    pub fn folder(&self, path: &str) -> PathBuf {
        self.shared.folder.join(path)
    }

    /// The settings in force.
    pub fn settings(&self) -> Arc<Settings> {
        self.shared.settings.get()
    }

    /// A message for whoever a page is answered; nothing before the plugin is loaded.
    pub fn for_panel(&self, message: &Message) -> String {
        let texts = self.shared.texts.get();
        texts.map_or_else(String::new, |texts| texts.for_panel(message))
    }

    /// `config.toml`, for a panel. After a change of it [`Self::follow_config`] has to follow.
    pub fn config(&self) -> &Arc<Current<Settings>> {
        &self.shared.config
    }

    /// The areas as `worlds.toml` has them just now. Touches files.
    pub fn stored_areas(&self) -> io::Result<Areas> {
        let settings = self.settings();
        let stored = Stored::read(&self.shared.folder, &settings.area_defaults)?;
        Ok(stored.into_areas())
    }

    /// The settings of the areas in force.
    pub fn areas(&self) -> Arc<Areas> {
        self.shared.areas.get()
    }

    /// What players can choose for the parts of a plot.
    pub fn presets(&self) -> Arc<Presets> {
        self.shared.presets.get()
    }

    /// The folder of the plugin.
    pub fn home(&self) -> &Path {
        &self.shared.folder
    }

    /// The plots as they are now.
    pub fn plots(&self) -> Arc<View> {
        self.shared.store.get()
    }

    /// Blocks and biomes of the server.
    pub fn tables(&self) -> Result<Tables> {
        if let Some(tables) = self.known_tables() {
            return Ok(tables);
        }
        let _one = lock(&self.shared.reading_tables);
        if let Some(tables) = self.known_tables() {
            return Ok(tables);
        }
        let tables = read_tables()?;
        set(&self.shared.tables, Some(tables.clone()));
        Ok(tables)
    }

    /// Reads the tags again after data packs were reloaded, and gives all lists of blocks what they
    /// have now. An area that was closed only for want of a tag opens; the answer is whether one
    /// did. Takes some ten milliseconds, so not on a thread that ticks.
    pub fn read_tags(&self, follow: &impl Follow<View>) -> Result<bool> {
        let _one = self.reading();
        let shared = &self.shared;
        let (old, new) = {
            let _one = lock(&shared.reading_tables);
            let Some(old) = self.known_tables() else {
                // Whoever reads them first gets the new tags.
                return Ok(false);
            };
            let mut tagging = Tagging::again(&old)?;
            while tagging.go_on()? {}
            let new = tagging.finish()?;
            set(&shared.tables, Some(new.clone()));
            (old.states, new.states)
        };
        let view = shared.store.get();
        let is_closed = |name: &str| view.find(name).is_some_and(|(_, area)| !area.is_open);
        let (plan, _) = self.plan(&self.settings(), &self.areas());
        let mut opens = false;
        for area in &plan {
            if area.is_sound && is_closed(&area.name) {
                shared.store.put(follow, area);
                opens = true;
            }
        }
        self.renew_lists(follow, &new);
        let view = shared.store.get();
        let known = view.missing_tags(&old);
        let gone = view.missing_tags(&new);
        shared.log_tags(gone.difference(&known));
        Ok(opens)
    }

    /// Who upgrades schematics of older versions of the game: the thread that loads them.
    pub fn upgraders(&self) -> Upgraders {
        let megabytes = self.settings().schematics.upgrade_megabytes;
        let bytes = usize::try_from(megabytes).unwrap_or(usize::MAX);
        let room = Arc::clone(&self.shared.upgrades);
        room.limit(bytes.saturating_mul(1 << 20));
        Upgraders {
            by: Arc::new(Upgrader(None)),
            workers: 1,
            room,
        }
    }

    /// Gives the lists of blocks in flags what their tags have in this table.
    fn renew_lists(&self, follow: &impl Follow<View>, states: &StateTable) {
        let store = &self.shared.store;
        let stale = store.get().stale_lists(states);
        // The lists say the same as before, so there is nothing to save. It touches no closed area,
        // so nothing can be refused.
        let _: std::result::Result<(), Closed> = store.change(follow, |view| {
            view.renew_lists(stale, states);
            Ok(())
        });
    }

    /// The same if they are read; never waits.
    pub fn known_tables(&self) -> Option<Tables> {
        Option::clone(&self.shared.tables.read())
    }

    /// Whether a block has contents or data of its own; `None` before the tables are read. For each
    /// block a player places, so the server is not asked.
    pub fn has_data(&self, state: u32) -> Option<bool> {
        let tables = self.shared.tables.read();
        let state = StateId::new(state)?;
        let tables = Option::as_ref(&tables)?;
        Some(states_with_data(&tables.states).contains(state))
    }

    /// Reads the blocks of the server in the background if no area has needed them yet: too long
    /// for a command, and WASM plugins are stopped for it. Belongs into `enable`.
    pub fn read_blocks(&self) -> Result<()> {
        if self.known_tables().is_none() {
            let files = self.clone();
            scheduler::run_async(move || {
                if let Err(e) = files.tables() {
                    error!("the blocks of the server cannot be read: {e}");
                }
            })?;
        }
        Ok(())
    }

    /// The blocks of the server; `None` while they are not read. Never waits.
    pub fn states(&self) -> Option<Arc<StateTable>> {
        Some(self.known_tables()?.states)
    }

    /// Reads the plots. Belongs into `enable`; until then all areas are closed.
    pub fn enable(&self, follow: &impl Follow<View>) {
        let _one = self.reading();
        let shared = &self.shared;
        let settings = self.settings();
        shared.store.keep_copies(copies(&settings));
        let areas = self.areas();
        let (plan, mut problems) = self.plan(&settings, &areas);
        problems.extend(areas.unknown_flags(shared.store.get().foreign()));
        problems.extend(self.load(follow, &plan, areas.is_whole()));
        if shared.store.is_read() {
            problems.extend(self.bring_import(follow, &plan));
        }
        let view = shared.store.get();
        if shared.store.is_read() && view.areas().next().is_some() {
            let plots: usize = view.areas().map(|(_, area)| area.plots.len()).sum();
            let what = Message::new("store.loaded").arg(plots.to_string());
            let what = what.arg(view.areas().count().to_string());
            problems.push(Problem::of("plots.log", what.tone(Tone::Quiet)));
        }
        shared.log(&problems);
        if let Some(states) = self.states() {
            shared.log_tags(&view.missing_tags(&states));
        }
    }

    /// What writes the plots.
    pub const fn saving(&self) -> &Soon {
        &self.saving
    }

    /// Whether nothing waits to be written.
    pub fn is_saved(&self) -> bool {
        self.shared.store.is_saved()
    }

    /// Whether the plots are there. Other plugins can ask before that.
    pub fn is_read(&self) -> bool {
        self.shared.store.is_read()
    }

    /// See [`Store::written`].
    pub fn written(&self) -> Written {
        self.shared.store.written()
    }

    /// See [`Store::export`].
    pub fn export(&self) -> io::Result<String> {
        self.shared.store.export(now_ms())
    }

    /// See [`Store::back_up`].
    pub fn back_up(&self) -> io::Result<String> {
        self.shared.store.back_up(now_ms())
    }

    /// See [`Store::check`].
    pub fn check(&self) -> io::Result<Checked> {
        let tables = self.tables().ok();
        let reading = Reading {
            now_ms: now_ms(),
            states: tables.as_ref().map(|tables| &*tables.states),
            ..Reading::default()
        };
        self.shared.writes(|store| store.check(&reading))
    }

    /// See [`Store::exchange`]. The console says what was put aside and what is back.
    pub fn exchange(&self, follow: &impl Follow<View>, world: u128) -> bool {
        let done = self.swap(|store, reading| store.exchange(follow, world, reading));
        let problems: Vec<_> = match &done {
            Ok(done) => done.iter().flat_map(exchanged).collect(),
            Err(error) => {
                let what = Message::new("store.not-exchanged").arg(error.to_string());
                vec![Problem::of("plots.log", what)]
            }
        };
        self.shared.log(&problems);
        done.is_ok()
    }

    /// Says that a world is another one than before and that its areas keep their plots.
    pub fn tell_kept(&self, world: &str, areas: &[Arc<str>]) {
        let what = Message::new("store.keeps-plots").arg(areas.join(", "));
        self.shared
            .log(&[Problem::of(world, what.tone(Tone::Quiet))]);
    }

    /// See [`Store::take_back`].
    pub fn take_back(
        &self,
        follow: &impl Follow<View>,
        area: AreaNo,
    ) -> io::Result<Vec<Exchanged>> {
        self.swap(|store, reading| store.take_back(follow, area, reading))
    }

    /// See [`Store::part`]. The console says what has gone and come.
    pub fn part(
        &self,
        follow: &impl Follow<View>,
        world: &str,
        gone: u128,
        next: Option<(u128, &str)>,
    ) -> io::Result<Vec<Exchanged>> {
        let done = self.swap(|store, reading| store.part(follow, world, gone, next, reading))?;
        self.tell_followed(&done, "store.world-back");
        Ok(done)
    }

    /// See [`Store::bring_back`].
    pub fn bring_back(
        &self,
        follow: &impl Follow<View>,
        world: &str,
        former: (&str, u128),
        is_copy: bool,
    ) -> io::Result<Vec<Exchanged>> {
        let done =
            self.swap(|store, reading| store.bring_back(follow, world, former, is_copy, reading))?;
        let back = if is_copy {
            "store.copied"
        } else {
            "store.world-back"
        };
        self.tell_followed(&done, back);
        Ok(done)
    }

    fn tell_followed(&self, done: &[Exchanged], back: &'static str) {
        let mut problems = Vec::new();
        for one in done {
            let said = [("store.gone-with-world", &one.aside), (back, &one.back)];
            let said = said.into_iter().filter_map(|(text, name)| {
                let what = Message::new(text).arg(name.clone()?);
                Some(Problem::of(&*one.area, what.tone(Tone::Quiet)))
            });
            problems.extend(said);
        }
        self.shared.log(&problems);
    }

    /// Says something about an area or a world on the console.
    pub fn log(&self, name: &str, what: Message) {
        self.shared.log(&[Problem::of(name, what)]);
    }

    fn swap<T>(&self, swap: impl FnOnce(&Store, &Reading<'_>) -> io::Result<T>) -> io::Result<T> {
        let _one = self.reading();
        let tables = self.tables().ok();
        let reading = Reading {
            now_ms: now_ms(),
            states: tables.as_ref().map(|tables| &*tables.states),
            ..Reading::default()
        };
        self.shared.writes(|store| swap(store, &reading))
    }

    /// Says something on the console.
    pub fn say(&self, line: Message) {
        self.shared.say(line);
    }

    /// Puts the plots of an import into the areas, and notes which of those nobody has looked at yet.
    fn bring_import(&self, follow: &impl Follow<View>, areas: &[Planned]) -> Vec<Problem> {
        let folder = &self.shared.folder;
        let staged = Staged::of(folder);
        let unchecked = import::unchecked(folder);
        let mut problems = Vec::new();
        let mut new = None;
        if staged.is_ready() {
            let tables = self.tables().ok();
            let reading = Reading {
                states: tables.as_ref().map(|tables| &*tables.states),
                now_ms: now_ms(),
                ..Reading::default()
            };
            match staged.plots(areas, &reading) {
                Ok(view) => new = Some(view),
                Err(wrong) => problems = wrong,
            }
        }
        if new.is_none() && unchecked.is_empty() {
            return problems;
        }
        let changed: std::result::Result<_, Closed> = self.change(follow, |view| {
            let count = new.as_ref().map(|new| import::merge(view, new));
            for name in &unchecked {
                if let Some((area, _)) = view.find(name)
                    && let Some(area) = view.area_mut(area)
                {
                    area.is_unsure = true;
                }
            }
            Ok(count)
        });
        if let Ok(Some(count)) = changed {
            let what = Message::new("import.done").arg(count.to_string());
            problems.push(Problem::of("plots.log", what.tone(Tone::Quiet)));
            self.shared.is_import_in.store(true, Ordering::Release);
        }
        problems
    }

    /// As soon as the plots of an import are on the disk, brings over what it has of players. Then
    /// the import is over. Belongs into `enable`, after [`Self::enable`].
    pub fn take_import(&self, players: &PlayerData<Profile>) {
        if !self.shared.is_import_in.swap(false, Ordering::AcqRel) {
            return;
        }
        let (staged, players) = (Staged::of(&self.shared.folder), players.clone());
        self.saved(Box::new(move |_| {
            let bring = || {
                for (player, old) in staged.players()? {
                    players.change_any(player, |own| own.take_over(&old))?;
                }
                staged.discard()
            };
            if let Err(e) = bring() {
                error!("the import is not over and goes on at the next start: {e}");
            }
        }));
    }

    /// Changes plots and areas; see [`Store::change`]. It is on the disk within a second.
    pub fn change<R, E: From<Closed>>(
        &self,
        follow: &impl Follow<View>,
        edit: impl FnOnce(&mut View) -> std::result::Result<R, E>,
    ) -> std::result::Result<R, E> {
        let result = self.shared.store.change(follow, edit)?;
        self.saving.ask();
        Ok(result)
    }

    /// Takes in the flags a plugin adds, which stand in no file. What areas say about them counts
    /// from now on, and the console names what of it does not fit.
    pub fn describe(
        &self,
        follow: &impl Follow<View>,
        plugin: &str,
        flags: Vec<Foreign>,
    ) -> Described {
        let shared = &self.shared;
        let added = shared.store.change(follow, |view| {
            let before = view.foreign().clone();
            let refused = view.foreign_mut().add(plugin, flags);
            Ok::<_, Closed>((before, view.foreign().clone(), refused))
        });
        // It touches no plots, so nothing can be closed.
        let Ok((before, now, refused)) = added else {
            return Described::default();
        };
        if shared.store.is_read() {
            let areas = self.areas();
            let known = areas.unknown_flags(&before);
            let mut problems = areas.unknown_flags(&now);
            problems.retain(|problem| !known.contains(problem));
            shared.log(&problems);
        }
        let new = now.iter().filter(|flag| before.find(&flag.name).is_none());
        (new.map(|flag| Arc::clone(&flag.name)).collect(), refused)
    }

    /// Runs something off the tick as soon as all changes up to now are on the disk, however long
    /// that fails. It gets the state that is there. Not at all if the plugin ends before.
    pub fn saved(&self, then: Saved) {
        lock(&self.shared.waiting).push(then);
        // For what fails now, and what is left to do.
        self.saving.ask();
        let shared = Arc::clone(&self.shared);
        // Somebody waits, so it is written at once. Fails only while the plugin ends.
        let _ = scheduler::run_async(move || drop(shared.save()));
    }

    /// Writes the changes up to now at once and answers whether they are on the disk. If not, they are
    /// tried again as always. Only off the tick.
    pub fn save_now(&self) -> bool {
        loop {
            match self.shared.save() {
                Ok(true) if self.shared.store.waits_for_file() => {}
                Ok(is_more) => {
                    if is_more {
                        self.saving.ask();
                    }
                    return self.shared.store.is_read();
                }
                Err(_) => return false,
            }
        }
    }

    /// Adds an area with the default settings for a world that asks for its ground without being
    /// in the file, and writes that there.
    pub fn set_up(&self, follow: &impl Follow<View>, name: &str) {
        let shared = &self.shared;
        let set_up = shared.areas.change(&(), |now| {
            let mut next = now.clone();
            let problems = next.set_up(&shared.folder, name, |_| {});
            Ok::<_, std::convert::Infallible>((next, problems))
        });
        let Ok(mut problems) = set_up;
        let what = Message::new("setup.added").tone(Tone::Quiet);
        problems.push(Areas::problem(name, None, what));
        let (plan, wrong) = self.plan(&self.settings(), &self.areas());
        problems.extend(wrong);
        if let Some(area) = plan.iter().find(|area| *area.name == *name) {
            shared.store.put(follow, area);
            self.saving.ask();
        }
        shared.log(&problems);
    }

    /// Adds an area somebody asks for, and writes it into the file. An error changes nothing. Its
    /// plots count as soon as its world is loaded. Touches files.
    pub fn add(
        &self,
        follow: &impl Follow<View>,
        name: &str,
        settings: &AreaSettings,
    ) -> std::result::Result<(), Message> {
        let _one = self.reading();
        let shared = &self.shared;
        if !shared.store.is_read() {
            return Err(Message::new("access.closed"));
        }
        if shared.store.has_old_plots(name) {
            return Err(Message::new("setup.old-plots").arg(name.to_owned()));
        }
        shared.areas.change(&(), |now| {
            if let Some(refusal) = now.refusal(name, settings) {
                return Err(refusal);
            }
            // That of an earlier area with this name, which is gone together with its plots.
            let forgotten = Originals::of(&shared.folder).remove(name);
            forgotten.map_err(|error| Problem::failed("originals", &error).message())?;
            let mut next = now.clone();
            let problems = next.set_up(&shared.folder, name, |area| *area = settings.clone());
            match problems.into_iter().next() {
                Some(problem) => Err(problem.what),
                None => Ok((next, ())),
            }
        })?;
        let (plan, problems) = self.plan(&self.settings(), &self.areas());
        shared.log(&problems);
        if let Some(area) = plan.iter().find(|area| *area.name == *name) {
            shared.store.put(follow, area);
            self.saving.ask();
        }
        Ok(())
    }

    /// Writes these lines into a file; see
    /// [`Server::write_report`](soulplots_commands::Server::write_report).
    pub fn write_report(&self, lines: &[Message]) -> std::result::Result<String, Message> {
        let shared = &self.shared;
        let texts = shared.texts.get();
        let lines = lines
            .iter()
            .filter_map(|line| Some(texts?.plain(line) + "\n"));
        let text: String = lines.collect();
        let written = soulkit::files::write(&shared.folder.join(REPORT), text.as_bytes());
        written.map_err(|error| Problem::failed(REPORT, &error).message())?;
        Ok(REPORT.to_owned())
    }

    /// Reads everything again, for `/plot reload`. A mistake in the settings changes nothing.
    pub fn reload(&self, follow: &impl Follow<View>) -> Renewed {
        let _one = self.reading();
        let shared = &self.shared;
        let mut found = None;
        let problems = shared.config.reload_with(|settings| {
            let areas = Areas::read(&shared.folder, &settings.area_defaults, &[]);
            let mut problems = areas.problems().to_vec();
            let (presets, wrong) = Presets::load(&shared.folder);
            problems.extend(wrong);
            problems.extend(self.plan(settings, &areas).1);
            found = Some((settings.clone(), areas, presets));
            problems
        });
        let found = found.filter(|_| problems.iter().all(Problem::is_notice));
        let Some((settings, new, presets)) = found else {
            return Renewed {
                problems,
                ..Renewed::default()
            };
        };
        lock(&shared.wrong).clear();
        // What is gone from the settings, and what waits for the next start: that holds nothing up.
        let mut waiting = problems;
        let (areas, more) = self.areas().renewed(new);
        waiting.extend(more);
        let (plan, _) = self.plan(&settings, &areas);
        let is_whole = areas.is_whole();
        shared.store.keep_copies(copies(&settings));
        set(&shared.settings, settings);
        set(&shared.areas, areas);
        set(&shared.presets, presets);
        shared.use_looks();
        self.put_all(follow, &plan);
        let mut plots = self.areas().unknown_flags(shared.store.get().foreign());
        plots.extend(self.load(follow, &plan, is_whole));
        Renewed {
            waiting,
            plots,
            ..Renewed::default()
        }
    }

    /// What would be wrong with the areas under other settings, for whoever wants to change some: as
    /// little as [`Self::reload`] would take that, a change does.
    pub fn problems_with(&self, new: &Settings) -> Vec<Problem> {
        let areas = self.areas();
        let known = self.plan(&self.settings(), &areas).1;
        let next = areas.over(&new.area_defaults, &[]);
        let wrong = self.plan(new, &next).1;
        wrong
            .into_iter()
            .filter(|one| !known.contains(one))
            .collect()
    }

    /// Puts into force what somebody has changed in [`Self::config`] beside the file: what was written
    /// there by hand meanwhile waits until it is read again. Touches files.
    pub fn follow_config(&self, follow: &impl Follow<View>) {
        let _one = self.reading();
        let shared = &self.shared;
        let mut wrong = lock(&shared.wrong).clone();
        if !wrong.is_empty() {
            let (_, now) = shared.config.compare();
            wrong.retain(|one| now.iter().any(|now| now.key == one.key));
            lock(&shared.wrong).clone_from(&wrong);
        }
        let settings = Settings::clone(&shared.config.get());
        let (settings, _) = settings::without_doubt((settings, wrong.clone()));
        let areas = self.areas().over(&settings.area_defaults, &wrong);
        shared.store.keep_copies(copies(&settings));
        set(&shared.settings, settings);
        shared.use_looks();
        self.put_areas(follow, areas);
    }

    /// Changes what areas say themselves, in the file and in force, all or none. `plan` gets them as
    /// the file has them just now, also if somebody has edited it since it was read last, and answers
    /// what is to be done. That is done to both, so what was written by hand stays, and waits until it
    /// is read again. With `is_dry` everything is only tried. Touches files.
    pub fn edit_areas<E>(
        &self,
        follow: &impl Follow<View>,
        is_dry: bool,
        plan: impl FnOnce(&Areas) -> std::result::Result<Vec<Edit>, E>,
    ) -> std::result::Result<(), NotChanged<E>> {
        let _one = self.reading();
        let shared = &self.shared;
        let settings = self.settings();
        let base = &settings.area_defaults;
        let failed =
            |error: &io::Error| NotChanged::File(Problem::failed("worlds.toml", error).into());
        let stored = Stored::read(&shared.folder, base).map_err(|error| failed(&error))?;
        let before = stored.areas();
        if let Some(problem) = before.problems().iter().find(|_| !before.is_whole()) {
            return Err(NotChanged::File(problem.clone().into()));
        }
        let edits = plan(before).map_err(NotChanged::Refused)?;
        let after = before.edited(&edits, base).map_err(NotChanged::Wrong)?;
        let wrong = |areas: &Areas| {
            let all = areas.problems().iter().cloned();
            let mut all: Vec<_> = all.chain(self.plan(&settings, areas).1).collect();
            all.retain(|problem| !problem.is_notice());
            all
        };
        let known = wrong(before);
        let mut new = wrong(&after);
        // Their lines may have moved.
        new.retain(|new| {
            let is_same = |one: &Problem| (&one.key, &one.what) == (&new.key, &new.what);
            !known.iter().any(is_same)
        });
        if !new.is_empty() {
            return Err(NotChanged::Wrong(new));
        }
        if is_dry {
            return Ok(());
        }
        stored.write(&after).map_err(|error| failed(&error))?;
        // If what was read last has no place for it, it counts once the file is read again.
        if let Ok(areas) = self.areas().edited(&edits, base) {
            self.put_areas(follow, areas);
        }
        Ok(())
    }

    /// Lets the rules of these areas count.
    fn put_areas(&self, follow: &impl Follow<View>, new: Areas) {
        let shared = &self.shared;
        let (areas, _) = self.areas().renewed(new);
        let (plan, _) = self.plan(&self.settings(), &areas);
        set(&shared.areas, areas);
        self.put_all(follow, &plan);
    }

    /// Lets the settings of these areas count.
    fn put_all(&self, follow: &impl Follow<View>, plan: &[Planned]) {
        for area in plan {
            self.shared.store.put(follow, area);
        }
        if let Some(states) = self.states() {
            // Those of areas that were closed when tags came.
            self.renew_lists(follow, &states);
        }
    }

    /// Writes what is not on the disk yet, at the end of the plugin.
    pub fn disable(&self, ctx: &Ctx<'_>) {
        self.saving.finish();
        if let Err(e) = self.shared.writes(|store| store.finish(now_ms())) {
            error!("plots.log could not be written, the last changes are lost: {e}");
        }
        self.shared.news.finish(ctx);
    }

    /// Reads the file with the plots unless that has been done.
    fn load(&self, follow: &impl Follow<View>, areas: &[Planned], is_whole: bool) -> Vec<Problem> {
        let plan = Plan { areas, is_whole };
        let tables = (!areas.is_empty()).then(|| self.tables().ok()).flatten();
        let reading = Reading {
            now_ms: now_ms(),
            states: tables.as_ref().map(|tables| &*tables.states),
            ..Reading::default()
        };
        let store = &self.shared.store;
        let mut problems = store.load(follow, plan, &reading);
        if let Err(error) = store.tidy_exchanged() {
            problems.push(Problem::failed("backups", &error));
        }
        problems
    }

    fn plan(&self, settings: &Settings, areas: &Areas) -> (Vec<Planned>, Vec<Problem>) {
        let mut tables = None;
        let mut failed = Vec::new();
        // Whoever has no area needs no tables.
        if areas.names().next().is_some() {
            match self.tables() {
                Ok(read) => tables = Some(read),
                Err(e) => {
                    let what = Message::new("setup.no-tables").arg(e.to_string());
                    failed.push(Problem::of("worlds.toml", what));
                }
            }
        }
        let reading = Reading {
            now_ms: now_ms(),
            states: tables.as_ref().map(|tables| &*tables.states),
            ..Reading::default()
        };
        let (plan, mut problems) = areas.plan(settings.common(), &reading);
        problems.splice(0..0, failed);
        (plan, problems)
    }

    fn reading(&self) -> MutexGuard<'_, ()> {
        lock(&self.shared.reading)
    }
}

impl Shared {
    /// Writes what has changed; see [`Store::save`].
    fn save(&self) -> io::Result<bool> {
        let due = mem::take(&mut *lock(&self.waiting));
        // Taken after them, so it has their changes; what is written is at least as new.
        let view = self.store.get();
        match self.writes(|store| store.save(now_ms())) {
            Ok(is_more) if is_more && self.store.waits_for_file() => {
                lock(&self.waiting).splice(0..0, due);
                Ok(is_more)
            }
            Ok(is_more) => {
                if !due.is_empty() {
                    // Fails only while the plugin ends.
                    let _ =
                        scheduler::run_async(move || due.into_iter().for_each(|then| then(&view)));
                }
                Ok(is_more)
            }
            Err(error) => {
                lock(&self.waiting).splice(0..0, due);
                Err(error)
            }
        }
    }

    /// Does something that writes the file, and tells other plugins how it went.
    fn writes<T>(&self, write: impl FnOnce(&Store) -> T) -> T {
        let before = self.store.written();
        let result = write(&self.store);
        let now = self.store.written();
        let has_news = match &now.problem {
            Some(_) => now.problem != before.problem,
            None => before.problem.is_some() || !now.view.has_same_plots(&before.view),
        };
        if has_news {
            let text = now.problem.map(|problem| problem.to_string());
            self.news.add(api::Saved::new(text));
        }
        result
    }

    fn use_looks(&self) {
        if let Some(texts) = self.texts.get() {
            let settings = self.settings.read();
            texts.use_palette(settings.colors.palette());
            texts.use_name(&settings.messages.prefix);
            texts.use_default_language(&settings.messages.default_language);
        }
    }

    /// Says something on the console.
    fn say(&self, line: Message) {
        if let Some(texts) = self.texts.get() {
            texts.send(Sender::Console, vec![line]);
        }
    }

    /// Names tags in lists of blocks that no data pack has.
    fn log_tags<'a>(&self, missing: impl IntoIterator<Item = &'a Arc<str>>) {
        let missing: Vec<_> = missing.into_iter().map(|tag| format!("#{tag}")).collect();
        if !missing.is_empty() {
            self.say(Message::new("store.no-tags").arg(missing.join(", ")));
        }
    }

    fn log(&self, problems: &[Problem]) {
        if let Some(texts) = self.texts.get() {
            texts.log(problems);
        }
    }
}

/// What the console says of an area whose world is another one now.
fn exchanged(area: &Exchanged) -> Vec<Problem> {
    let name = &*area.area;
    let aside = area.aside.as_ref().map(|aside| {
        let command = Message::text(format!("/plot takeback {name}")).tone(Tone::Command);
        Message::new("store.other-world").arg(&**aside).arg(command)
    });
    let back = area.back.as_ref();
    let back = back.map(|back| Message::new("store.world-back").arg(&**back));
    let lines = aside.into_iter().chain(back);
    lines
        .map(|what| Problem::of(name, what.tone(Tone::Quiet)))
        .collect()
}

fn copies(settings: &Settings) -> usize {
    settings.storage.daily_copies as usize
}

fn set<T>(state: &State<T>, next: T) {
    let Ok(()) = state.change(&(), |_| Ok::<_, std::convert::Infallible>((next, ())));
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The time in milliseconds since 1970.
pub fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}
