//! `/plot setup`: asks for everything an area needs, one question after the other.

use soulkit::arguments;
use soulkit::command::kind::{Kind, Rest};
use soulkit::command::run::{Answer, Call};
use soulkit::command::{Caller, Fault, Offers, Optional, Sender};
use soulkit::message::Message;
use soulplots_core::settings::{AreaKind, AreaSettings, TERRAIN};

use super::draft::{self, Setup};
use super::make;
use crate::kind::offer_blocks;
use crate::{Asker, Command, PLOT, SoulPlots, look};

/// What a new world is called if nobody says anything else.
const WORLD: &str = "plotworld";

/// Where the area lies. Asked only for one inside of a world.
const PLACE: [(&str, &str); 3] = [
    ("generator.min", "setup.ask.min"),
    ("generator.max", "setup.ask.max"),
    ("generator.terrain", "setup.ask.terrain"),
];
/// The one of them that a whole world with a landscape has as well.
const TERRAINS: (&str, &str) = PLACE[2];
/// What the ground consists of, in the order in which it is asked, each with its question.
const GROUND: [(&str, &str); 17] = [
    ("plot.size", "setup.ask.plot-size"),
    ("plot.height", "setup.ask.plot-height"),
    ("plot.filling", "setup.ask.plot-filling"),
    ("plot.floor", "setup.ask.plot-floor"),
    ("plot.bedrock", "setup.ask.bedrock"),
    ("plot.biome", "setup.ask.biome"),
    ("plot.create_signs", "setup.ask.signs"),
    ("wall.filling", "setup.ask.wall-filling"),
    ("wall.height", "setup.ask.wall-height"),
    ("wall.block", "setup.ask.wall-block"),
    ("wall.block_claimed", "setup.ask.wall-claimed"),
    ("wall.place_top_block", "setup.ask.wall-top"),
    ("road.block", "setup.ask.road-block"),
    ("road.height", "setup.ask.road-height"),
    ("road.width", "setup.ask.road-width"),
    ("world.min_gen_height", "setup.ask.lowest"),
    ("world.max_gen_height", "setup.ask.highest"),
];

/// One question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Kind,
    Id,
    /// A setting of the area with this key, and its question.
    Value(&'static str, &'static str),
    World,
}

/// The answer to the open question, or one of the words that do something else.
#[derive(Debug)]
struct Typed;

impl Kind<SoulPlots> for Typed {
    type Value = String;

    fn parse(&self, text: &str, _: &dyn Caller<SoulPlots>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, caller: &dyn Caller<SoulPlots>, offers: &mut Offers<'_>) {
        let Sender::Player(player) = caller.sender() else {
            return;
        };
        let Some(setup) = draft::get(caller.own(), player).setup else {
            AreaKind::NAMES.all().for_each(|name| offers.add(name));
            return;
        };
        for word in ["back", "cancel", "defaults"] {
            offers.add(word);
        }
        if let Step::Value(key, _) = setup.open()
            && make::NAMES_BLOCKS.contains(&key)
        {
            return offer_blocks(caller, offers, "##");
        }
        for word in choices(caller, &setup) {
            offers.add(&word);
        }
    }

    fn explain(&self) -> Message {
        Message::new("setup.kind.answer")
    }

    fn rest(&self) -> Rest {
        Rest::All
    }
}

arguments! {
    struct Input for SoulPlots {
        answer: Option<String> = Optional(Typed),
    }
}

pub const COMMAND: Command = Command::new(
    &["setup", "create"],
    "soulplots.admin.command.setup",
    |given, call| {
        let typed = Input::read(given)?.answer;
        if let Some(later) = make::once_blocks_are_read(call) {
            return Ok(later);
        }
        let player = call.player()?;
        let known = draft::get(call.own(), player).setup;
        let has_begun = known.is_some();
        let setup = known.unwrap_or_else(|| Setup {
            settings: make::restoring(call.own().settings.area_defaults.clone()),
            id: None,
            step: 0,
        });
        let next = match typed.as_deref().map(str::trim) {
            None => setup,
            Some(word) if word.eq_ignore_ascii_case("cancel") => {
                draft::change(call.own(), player, |draft| draft.setup = None);
                let key = if has_begun {
                    "setup.cancelled"
                } else {
                    "setup.none-begun"
                };
                return Ok(Message::new(key).into());
            }
            Some(word) if word.eq_ignore_ascii_case("back") => Setup {
                step: setup.step.saturating_sub(1),
                ..setup
            },
            Some(word) if word.eq_ignore_ascii_case("defaults") => setup.skip(call.caller())?,
            Some(answer) if setup.open() == Step::World => {
                return finish(call, player, setup, answer);
            }
            Some(answer) => setup.take(call.caller(), answer)?,
        };
        let lines = show(call.caller(), &next);
        draft::change(call.own(), player, |draft| {
            draft.setup = Some(next.clone());
        });
        Ok(lines.into())
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.player()
.text("setup.start");

impl Setup {
    fn steps(&self) -> Vec<Step> {
        let value = |(key, text): &(&'static str, &'static str)| Step::Value(key, text);
        let mut steps = vec![Step::Kind];
        if self.settings.is_partial() {
            steps.push(Step::Id);
            steps.extend(PLACE.iter().map(value));
        } else if self.settings.is_augmented() {
            steps.push(value(&TERRAINS));
        }
        steps.extend(GROUND.iter().map(value));
        steps.push(Step::World);
        steps
    }

    fn open(&self) -> Step {
        let steps = self.steps();
        steps.get(self.step).copied().unwrap_or(Step::World)
    }

    /// Answers the open question and goes to the next one.
    fn take(mut self, caller: Asker<'_>, answer: &str) -> Result<Self, Message> {
        match self.open() {
            Step::Kind => {
                let kind = AreaKind::NAMES.parse_numbered(answer)?;
                if kind == AreaKind::Normal {
                    let defaults = caller.own().settings.area_defaults.clone();
                    self.settings.generator = make::restoring(defaults).generator;
                }
                self.settings.generator.r#type = kind;
                can_have(caller, &self.settings)?;
            }
            Step::Id => self.id = Some(make::read_name(answer)?),
            Step::Value(key, _) => {
                let settings = if key == "generator.terrain" {
                    let terrain = TERRAIN.parse_numbered(answer)?;
                    self.settings.with(key, TERRAIN.of(terrain))?
                } else {
                    self.settings.with(key, answer)?
                };
                if key == "generator.max" && settings.extent().is_none() {
                    return Err(Message::new("setup.no-plots"));
                }
                // By itself, as heights can still fit those that are asked later.
                let alone = AreaSettings::default().with(key, &settings.shown(key))?;
                if let Err((wrong, what)) = make::check_ground(caller, "", &alone)
                    && (wrong == key || wrong.is_empty())
                    && !key.ends_with("height")
                {
                    return Err(what);
                }
                self.settings = settings;
            }
            Step::World => {}
        }
        self.step += 1;
        Ok(self)
    }

    /// Whether nobody has said yet where an area inside of a world lies.
    fn lacks_place(&self) -> bool {
        self.settings.is_partial() && self.step <= PLACE.len()
    }

    /// Goes to the last question. What was not asked stays as in `area-defaults`.
    fn skip(mut self, caller: Asker<'_>) -> Result<Self, Message> {
        can_have(caller, &self.settings)?;
        if self.lacks_place() {
            return Err(Message::new("setup.defaults-later"));
        }
        self.step = self.steps().len() - 1;
        Ok(self)
    }
}

fn can_have(caller: Asker<'_>, settings: &AreaSettings) -> Result<(), Message> {
    if !settings.is_augmented() || caller.own().server.makes_chunks() {
        Ok(())
    } else {
        Err(Message::new("setup.no-landscapes"))
    }
}

/// The last answer: the name of the world. A height that does not fit is asked again.
fn finish(
    call: &Call<'_, SoulPlots>,
    player: u128,
    mut setup: Setup,
    world: &str,
) -> Answer<SoulPlots> {
    let caller = call.caller();
    let is_augmented = setup.settings.is_augmented();
    let there = call.own().server.loaded_world(world);
    let name = if let Some(there) = there.filter(|_| is_augmented) {
        there.name
    } else if setup.settings.is_partial() {
        let found = call.own().server.loaded_world(world);
        let found = found.ok_or_else(|| make::no_world(world))?;
        let id = setup.id.clone().unwrap_or_default();
        format!("{}:{id}", found.name)
    } else {
        make::read_name(world)?
    };
    if let Err((key, what)) = make::check_ground(caller, &name, &setup.settings) {
        let steps = setup.steps();
        let step = steps.iter().position(|step| matches!(step, Step::Value(own, _) if *own == key));
        let Some(step) = step else {
            return Err(what.into());
        };
        setup.step = step;
        let mut lines = vec![look::error(make::wrong(key, what))];
        lines.extend(show(caller, &setup));
        draft::change(call.own(), player, |draft| draft.setup = Some(setup.clone()));
        return Ok(lines.into());
    }
    let settings = make::settled(caller, &name, setup.settings);
    make::check(caller, &name, &settings)?;
    make::sure(call, &name, &settings)?;
    Ok(make::make(name, settings))
}

/// What can be answered, for a click.
fn choices(caller: Asker<'_>, setup: &Setup) -> Vec<String> {
    let owned = |name: &str| name.to_owned();
    match setup.open() {
        Step::Kind => AreaKind::NAMES.all().map(owned).collect(),
        Step::Value("generator.terrain", _) => TERRAIN.all().map(owned).collect(),
        Step::Value(key, _) => {
            let now = setup.settings.shown(key);
            if now.parse::<bool>().is_ok() {
                vec!["true".to_owned(), "false".to_owned()]
            } else {
                vec![now]
            }
        }
        Step::Id => Vec::new(),
        Step::World => {
            let server = &caller.own().server;
            let world = if setup.settings.is_partial() {
                let here = caller.world();
                here.and_then(|world| server.loaded_world(&world))
                    .map(|world| world.name)
            } else {
                let is_free = server.areas().get(WORLD).is_none()
                    && server.loaded_world(WORLD).is_none();
                is_free.then(|| WORLD.to_owned())
            };
            world.into_iter().collect()
        }
    }
}

/// The open question.
fn show(caller: Asker<'_>, setup: &Setup) -> Vec<Message> {
    let steps = setup.steps();
    let (key, now) = match setup.open() {
        Step::Kind => ("setup.ask.kind", None),
        Step::Id => ("setup.ask.id", setup.id.clone()),
        Step::Value(key, text) => (text, Some(setup.settings.shown(key))),
        Step::World if setup.settings.is_partial() => ("setup.ask.world", None),
        Step::World if setup.settings.is_augmented() => ("setup.ask.augmented-world", None),
        Step::World => ("setup.ask.new-world", None),
    };
    // The last answer can make a world at once, and stopping forgets all others.
    let click = |word: &str, about: &'static str| {
        let (command, about) = (format!("/plot setup {word}"), Message::new(about));
        if setup.open() == Step::World || word == "cancel" {
            look::writes(word, command, about)
        } else {
            look::runs(word, command, about)
        }
    };
    let title = Message::new("setup.step")
        .arg(setup.step + 1)
        .arg(steps.len());
    let mut lines = vec![title.heading(), Message::new(key)];
    if let Some(now) = now {
        lines.push(Message::new("setup.now").arg(click(&now, "setup.keep")));
    }
    let choices = choices(caller, setup);
    let is_one_of = !matches!(setup.open(), Step::Value(..)) || choices.len() > 1;
    if is_one_of && !choices.is_empty() {
        let choices = choices.iter().map(|word| click(word, "setup.choose"));
        lines.push(Message::new("setup.choices").arg(Message::listed(choices)));
    }
    let mut words = Vec::new();
    if setup.open() != Step::World && !setup.lacks_place() {
        words.push(click("defaults", "setup.defaults"));
    }
    if setup.step > 0 {
        words.push(click("back", "setup.back"));
    }
    words.push(click("cancel", "setup.cancel"));
    lines.push(
        Message::new("setup.how")
            .arg(Message::listed(words)),
    );
    lines
}
