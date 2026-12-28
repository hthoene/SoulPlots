//! The settings of the server, of plots that expire, and of single areas as pages. A change counts at
//! once, as after `/plot reload`, and what that would refuse is refused here. Who may make one is up
//! to the panel, by the mark of each setting: there is no command for it, only the files.

use std::collections::BTreeMap;
use std::sync::Arc;

use soulkit::config::{Own, Section as _};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit_api::panel::{Block, Choice, Counts, Making, Mark, Noun, Shape};
use soulkit_api::{Reason, Refused, Value as _};
use soulkit_server::Soon;
use soulkit_server::panel::{
    self, Ask, Beside, Found, No, Objects, OwnValues, Ready, Sections, Step, Table, told,
};
use soulkit_server::sdk::calls::Data;
use soulplots_core::settings::{self, AreaKind, AreaSettings, Edit, Settings, is_ground};

use crate::areas::Areas;
use crate::files::{Files, NotChanged};

/// What the pages are called, for ever.
pub const SETTINGS: &str = "settings";
pub const EXPIRY: &str = "expiry";
pub const AREAS: &str = "areas";

/// The world an area lies in.
const WORLD: &str = "in-world";
/// Whether it is all of it.
const KIND: &str = "kind";
/// What it can be.
const KINDS: [&str; 4] = [
    "a whole world",
    "a whole world with a landscape",
    "a part of a world",
    "a single plot",
];
/// How many plots have owners there.
const PLOTS: &str = "plots";
/// How many rules it has of its own.
const COUNT: &str = "count";

/// Sections that belong together, with their titles.
type Group = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const GROUPS: [Group; 6] = [
    (
        "players",
        "What players can do",
        &[
            ("limit", "How many plots"),
            ("claim", "Claiming"),
            ("teleport", "Ways to plots"),
            ("done", "Finished plots"),
            ("ratings", "Ratings"),
            ("comments", "Comments"),
            ("confirmation", "Questions before something is lost"),
        ],
    ),
    (
        "looks",
        "What players see",
        &[
            ("messages", "Messages"),
            ("titles", "Titles"),
            ("chat", "Chat"),
            ("timeformat", "Dates"),
            ("colors", "Colours"),
        ],
    ),
    (
        "acting",
        "Machines and beings",
        &[
            ("redstone", "Redstone"),
            ("paper-components", "Ways of mobs"),
            ("chunk-processor", "What a chunk may hold"),
            ("forcefield", "Forcefield"),
        ],
    ),
    (
        "ground",
        "Work on the ground, and files",
        &[
            ("queue", "Speed"),
            ("general", "Blocks"),
            ("schematics", "Schematics"),
            ("single-plots", "Single plots"),
            ("backup", "Backups of plots"),
            ("storage", "Copies of all plots"),
            ("paths", "Folders"),
            ("downloads", "Downloads"),
        ],
    ),
    (
        "expiring",
        "Plots that expire",
        &[
            ("auto-clear-defaults", "When"),
            (
                "auto-clear-defaults.calibration",
                "How work in a plot is weighed",
            ),
        ],
    ),
    (
        "all-areas",
        "Where an area says nothing itself",
        &[("area-defaults", "All areas")],
    ),
];

/// Where settings and areas are, and how they change. A test has no server.
pub trait Rules: Send + Sync + 'static {
    /// The files, for reading.
    fn files(&self) -> &Files;
    /// Lets settings count that were changed; see [`Files::follow_config`].
    fn follow(&self);
    /// See [`Files::edit_areas`].
    fn edit<E>(
        &self,
        is_dry: bool,
        plan: impl FnOnce(&settings::Areas) -> Result<Vec<Edit>, E>,
    ) -> Result<(), NotChanged<E>>;
    /// A message for whoever is answered.
    fn say(&self, message: &Message) -> String;
}

impl Rules for Areas {
    fn files(&self) -> &Files {
        Self::files(self)
    }

    fn follow(&self) {
        self.follow_config();
    }

    fn edit<E>(
        &self,
        is_dry: bool,
        plan: impl FnOnce(&settings::Areas) -> Result<Vec<Edit>, E>,
    ) -> Result<(), NotChanged<E>> {
        Self::edit(self, is_dry, plan)
    }

    fn say(&self, message: &Message) -> String {
        self.files().for_panel(message)
    }
}

/// `config.toml`.
pub fn server(files: &Files) -> panel::Settings<Settings> {
    let checked = files.clone();
    let page = panel::Settings::new(SETTINGS, "Settings", files.config())
        .check(move |new| checked.problems_with(new));
    GROUPS.iter().fold(page, |page, (id, title, sections)| {
        page.group(id, title, sections.iter().copied())
    })
}

/// The sections below `auto-clear`.
pub fn expiry(files: &Files) -> Table<Sections<Settings, settings::Expiry>> {
    let sections = Sections::new(
        files.config(),
        |settings| &settings.auto_clear,
        |settings| &mut settings.auto_clear,
    );
    sections
        .page(EXPIRY, "Rules for plots that expire", "the settings")
        .info(|info| {
            let help = "Several rules for when plots expire, such as for single worlds. A plot expires as \
                        soon as one of them says so. Without any, what stands in the settings below \
                        \"Plots that expire\" holds everywhere; with one or more, only these hold. Nothing \
                        expires while enabled-components.plot-expiry is off.";
            info.help = Some(help.to_owned());
        })
        .noun(
            Noun::new("rule", "rules"),
            "There are no such rules: what the settings say holds everywhere.",
        )
        .columns(["worlds", "days", "confirmation"])
        .can_make(Mark::Careful)
        .making(Making::new("Any name, such as creative.").title("Name"))
        .can_remove(
            "The rule does not hold any more. If it is the last one, what the settings say about plots \
             that expire holds everywhere again.",
        )
}

/// The areas of `worlds.toml`.
pub fn areas<R: Rules>(rules: &Arc<R>) -> Table<OfAreas<R>> {
    Table::new(AREAS, "Areas", Arc::new(OfAreas(Arc::clone(rules))))
        .info(|info| {
            let help = "What differs in single areas from what the settings say for all. In the game \
                        /plot setup and /plot area create make new areas. One that was written into \
                        worlds.toml by hand is here after the next start.";
            info.help = Some(help.to_owned());
        })
        .object(|| 0, blocks)
        .noun(Noun::new("area", "areas"), "There is no area with plots yet.")
        .columns([WORLD, KIND, PLOTS, COUNT])
        .searched([WORLD])
}

fn blocks() -> Vec<Block> {
    let own = Values::blocks("all areas", &[]);
    let (ground, rules): (Vec<_>, Vec<_>) =
        own.into_iter().partition(|block| is_ground(block.id()));
    let ground = ground
        .into_iter()
        .map(|block| block.mark(Mark::Locked).counts(Counts::Restart));
    let shown =
        |path: &str, title: &str, shape| Block::field(path, title, shape).mark(Mark::Locked);
    vec![
        Block::flags(
            "own",
            "What differs here",
            Noun::new("rule", "rules"),
            rules,
        ),
        Block::section(
            "about",
            "About",
            [
                shown(WORLD, "World", Shape::text(1, None)),
                shown(KIND, "Kind", Shape::word(KINDS.map(Choice::new))),
                shown(PLOTS, "Plots with an owner", Shape::whole(0, i64::MAX)),
                shown(COUNT, "Own rules", Shape::whole(0, i64::MAX)),
            ],
        ),
        Block::section("ground", "Ground", ground)
            .help("What shapes the ground stays as it is: new chunks would not fit the old ones."),
    ]
}

/// What areas say themselves, as objects named like the areas.
#[derive(Debug)]
pub struct OfAreas<R>(Arc<R>);

type Values = OwnValues<AreaSettings>;

impl<R: Rules> OfAreas<R> {
    /// What an area says itself in the file, if it is one of those in force.
    fn stored(&self, name: &str) -> Option<Own> {
        let files = self.0.files();
        files.areas().own(name)?;
        files.stored_areas().ok()?.own(name)
    }

    /// What there is to say of an area beside its settings.
    fn derived(&self, name: &str, own: &Own) -> BTreeMap<String, Data> {
        let (areas, view) = (self.0.files().areas(), self.0.files().plots());
        let Some(area) = areas.get(name) else {
            return BTreeMap::new();
        };
        let kind = match area.generator.r#type {
            AreaKind::Normal => KINDS[0],
            AreaKind::Augmented => KINDS[1],
            AreaKind::Partial => KINDS[2],
            AreaKind::Single => KINDS[3],
        };
        let found = view.find(name).and_then(|(number, _)| view.area(number));
        let plots = found.map_or(0, |area| area.plots.len());
        let rules = own.iter().filter(|(key, _)| !is_ground(key)).count();
        let number = |count: usize| Data::Int(i64::try_from(count).unwrap_or(i64::MAX));
        BTreeMap::from([
            (WORLD.to_owned(), area.world_of(name).into()),
            (KIND.to_owned(), kind.into()),
            (PLOTS.to_owned(), number(plots)),
            (COUNT.to_owned(), number(rules)),
        ])
    }

    fn edit(step: &Step<Values>, ready: &Ready<Values>) -> Result<Edit, Refused> {
        let (Some(from), Some(to)) = (&ready.before, &ready.after) else {
            let text = Message::new("page.no-making");
            return Err(step.refuse_whole(ready, told(&text)));
        };
        let (from, to) = (from.own(), to.own());
        let mut keys = from.iter().chain(to.iter()).map(|(key, _)| key);
        if let Some(key) = keys.find(|key| is_ground(key) && from.get(key) != to.get(key)) {
            let text = Message::new("page.ground");
            return Err(step.refuse(ready, key, told(&text)));
        }
        drop(keys);
        let name = ready.name.clone();
        Ok(Edit { name, from, to })
    }

    /// The refusal of values that do not go.
    fn wrong(step: &Step<Values>, all: &[Ready<Values>], problems: &[Problem]) -> Refused {
        let none = || Refused::new(Reason::Invalid, told(&Message::new("page.not-allowed")));
        let Some(problem) = problems.first() else {
            return none();
        };
        let text = told(&problem.what);
        let of = |ready: &&Ready<Values>| {
            let rest = problem.key.strip_prefix("worlds.")?;
            rest.strip_prefix(&*ready.name)?.strip_prefix('.')
        };
        let ready = all.iter().find(|ready| of(ready).is_some());
        let Some(ready) = ready.or_else(|| all.first()) else {
            return none();
        };
        let key = of(&ready).or_else(|| problem.key.strip_prefix("area-defaults."));
        // It can be about one entry of a value.
        let is_it = |known: &String| {
            let rest = key.and_then(|key| key.strip_prefix(&**known));
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        let parts = AreaSettings::default().parts("");
        let mut known = parts
            .iter()
            .flat_map(|part| part.entries.iter().map(|entry| part.key(entry)));
        match known.find(is_it) {
            Some(path) => step.refuse(ready, &path, text),
            None => step.refuse_whole(ready, text),
        }
    }
}

impl<R: Rules> Objects for OfAreas<R> {
    type Object = Values;

    fn list(&self, ask: &Ask) -> Found<Values> {
        let files = self.0.files();
        let (now, stored) = (files.areas(), files.stored_areas());
        // A file nobody can read holds nothing new.
        let stored = stored.as_ref().map_or(&*now, |stored| stored);
        let base = &files.settings().area_defaults;
        let above = Values::beside(base, &Own::default(), &Own::default()).above;
        let all = now.names().filter_map(|name| {
            let own = stored.own(name)?;
            let mut values = above.clone();
            if let Data::Fields(fields) = Values::new(&own).into_data() {
                values.extend(fields);
            }
            values.extend(self.derived(name, &own));
            Some((name.to_owned(), (own, values)))
        });
        let value =
            |(_, values): &(Own, BTreeMap<String, Data>), path: &str| values.get(path).cloned();
        let found = ask.find_with(all, value, |name, (_, values), text| {
            let world = values.get(WORLD);
            let is_in = |world: &Data| matches!(world, Data::Text(world) if world.to_lowercase().contains(text));
            name.to_lowercase().contains(text) || world.is_some_and(is_in)
        });
        let objects = found.objects.into_iter();
        let objects = objects.map(|(name, (own, _))| (name, Values::new(&own)));
        let mut answer = Found::new(objects.collect());
        (answer.next, answer.total) = (found.next, found.total);
        answer
    }

    fn get(&self, name: &str) -> Option<Values> {
        self.stored(name).as_ref().map(Values::new)
    }

    fn beside(&self, name: &str) -> Beside {
        let files = self.0.files();
        let stored = self.stored(name).unwrap_or_default();
        let live = files.areas().own(name).unwrap_or_default();
        let mut beside = Values::beside(&files.settings().area_defaults, &live, &stored);
        beside.derived = self.derived(name, &stored);
        beside
    }

    fn apply(&self, step: &mut Step<Values>) -> Result<(), No> {
        let mut wanted = Vec::new();
        let done = self.0.edit(step.is_dry(), |file| {
            step.compare(|name| {
                self.0.files().areas().own(name)?;
                file.own(name).as_ref().map(Values::new)
            })?;
            wanted = step.wanted().to_vec();
            let edits = wanted.iter().map(|ready| Self::edit(step, ready));
            edits.collect::<Result<Vec<_>, Refused>>()
        });
        done.map_err(|why| match why {
            NotChanged::Refused(refused) => refused,
            NotChanged::Wrong(problems) => Self::wrong(step, &wanted, &problems),
            NotChanged::File(problem) => {
                let text = told(&problem.message());
                Refused::new(Reason::NotSaved, text)
            }
        })?;
        // The file has it already.
        drop(step.take());
        Ok(())
    }

    fn saving(&self) -> Option<&Soon> {
        None
    }

    fn touches_files(&self) -> bool {
        true
    }
}
