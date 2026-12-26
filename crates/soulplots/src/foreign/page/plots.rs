//! All plots with an owner, as objects of a page. What is changed there runs the commands somebody
//! would type for it, one after the other, on a copy of the plots; that counts if all of them agree.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::Arc;

use soulkit::command::Sender;
use soulkit::message::Tone;
use soulkit_api::panel::{Asks, Choice, Noun, Options};
use soulkit_api::{Reason, Refused};
use soulkit_server::Soon;
use soulkit_server::panel::{Ask, Asker, Beside, Found, No, Objects, Ready, Step, Table};
use soulkit_server::sdk::Uuid;
use soulkit_server::sdk::calls::Data;
use soulplots_commands::access::{self, Spot};
use soulplots_commands::foreign::{Behalf, Refusal, Said, Stopped, Word};
use soulplots_commands::{Changer, Trial};
use soulplots_core::flag;
use soulplots_core::plot::{Plot, Standing};
use soulplots_core::view::View;

use super::object::{
    DERIVED, EVERYBODY, LISTS, Object, Place, find, people, stranger, typed, uuid,
};
use super::{Ground, blocks, quoted, works};

/// What the page is called, for ever.
pub const PAGE: &str = "plots";

/// What somebody needs to see plots, as with `/plot list all` and `/plot info`.
const TO_SEE: [&str; 3] = [
    "soulplots.list",
    concat!("soulplots.list", ".all"),
    "soulplots.info",
];
/// Shows also what its owner hides.
const FORCE: &str = "soulplots.admin.info.force";
/// So many players a command takes.
const AT_ONCE: usize = 50;
/// So often it is tried again if somebody else changes plots at the same moment.
const TRIES: usize = 5;
/// So many proposals an answer has.
const PROPOSED: usize = 50;

/// The plots, as objects.
#[derive(Debug)]
pub struct Plots<G> {
    pub(super) ground: Arc<G>,
}

/// A command that makes a part of a change.
struct Line {
    path: String,
    name: &'static str,
    behind: String,
}

/// A plot as it shall be.
type New = (Spot, Plot);

/// The page, for a panel.
pub fn plots<G: Ground>(ground: &Arc<G>) -> Table<Plots<G>> {
    let ground = Arc::clone(ground);
    let plots = Arc::new(Plots { ground });
    let (shown, listed) = (Arc::clone(&plots), Arc::clone(&plots));
    let mut table = Table::new(PAGE, "Plots", Arc::clone(&plots))
        .info(|info| {
            let help = "All plots that belong to somebody. In the game /plot claim and /plot auto get \
                        a new one.";
            info.help = Some(help.to_owned());
        })
        .object(
            move || shown.state(),
            move || blocks::all(&listed.ground.view()),
        )
        .noun(Noun::new("plot", "plots"), "Nobody has a plot yet.")
        .columns(["area", "owners", "alias", "parts", "claimed", "set-flags"])
        .filters([
            "area", "owners", "trusted", "added", "denied", "set-flags", "merged", "finished", "busy",
        ]);
    for (path, _) in LISTS {
        let asked = Arc::clone(&plots);
        table = table.options(path, move |options| asked.people(options));
    }
    let asked = Arc::clone(&plots);
    table = table.options(works::NEW_OWNER, move |options| asked.players(options));
    for deed in &works::DEEDS {
        let plots = Arc::clone(&plots);
        table = table.does(deed.id, move |press, who| plots.press(deed, press, who));
    }
    table
}

impl<G: Ground> Plots<G> {
    /// Another number once the page is another one, because of areas or flags that have come.
    fn state(&self) -> u64 {
        let view = self.ground.view();
        let mut hasher = DefaultHasher::new();
        view.areas()
            .for_each(|(_, area)| area.name.hash(&mut hasher));
        for flag in view.foreign().visible() {
            (&flag.name, &flag.help, &flag.default).hash(&mut hasher);
            format!("{:?}", flag.kind).hash(&mut hasher);
        }
        hasher.finish()
    }

    /// The person behind a request: the player, or `None` for who needs no permission here: the
    /// console, and an agent, whose rights the plugin that lets it in has checked.
    pub(super) fn person(&self, who: &Asker) -> Result<Option<u128>, Refused> {
        match (&who.person.kind, who.person.player) {
            (Asks::Console | Asks::Agent, _) => Ok(None),
            (Asks::Player, Some(player)) if self.is_online(player.to_u128()) => {
                Ok(Some(player.to_u128()))
            }
            (Asks::Player, Some(_)) => {
                let text = "your permissions are only known while you are in the game: join, and try \
                            it again";
                Err(Refused::new(Reason::Offline, text))
            }
            _ => {
                let text = "plots are changed by players in the game, by agents and by the console";
                Err(Refused::new(Reason::NotAllowed, text))
            }
        }
    }

    fn is_online(&self, player: u128) -> bool {
        self.ground.with("", |caller| {
            caller.players().iter().any(|one| one.id == player)
        })
    }

    /// Whether a player in the game has all of these permissions.
    fn holds(&self, player: u128, nodes: &[&str]) -> bool {
        self.ground.with("", |caller| {
            nodes
                .iter()
                .all(|node| access::may_other(caller, player, node))
        })
    }

    /// Whom something is hidden from: all but the player it is for, and those who may see everything.
    fn looks(&self, who: &Asker) -> Looks {
        match (&who.person.kind, who.person.player) {
            (Asks::Console | Asks::Agent, _) => Looks::Everywhere,
            (_, Some(player)) => {
                let player = player.to_u128();
                if self.is_online(player) && self.holds(player, &[FORCE]) {
                    return Looks::Everywhere;
                }
                Looks::As(Some(player))
            }
            _ => Looks::As(None),
        }
    }

    /// Why a command has done nothing.
    pub(super) fn refused(&self, why: &Refusal) -> Refused {
        let reason = match why.word {
            _ if why.is_about_rights() => Reason::NotAllowed,
            Word::Unreadable => Reason::Invalid,
            word => word.name().into(),
        };
        Refused::new(reason, self.ground.say(&why.text))
    }

    /// Players in the game and whoever else has the name that was typed.
    fn players(&self, options: &Options) -> Vec<Choice> {
        let typed = options.text.as_deref().unwrap_or_default().trim();
        let lower = typed.to_lowercase();
        let online = self.ground.with("", |caller| caller.players()).into_iter();
        let mut players: Vec<_> = online.map(|player| (player.id, player.name)).collect();
        players.retain(|(_, name)| name.to_lowercase().contains(&lower));
        if !typed.is_empty()
            && !players
                .iter()
                .any(|(_, name)| name.eq_ignore_ascii_case(typed))
            && let Some(player) = self.ground.player(typed)
        {
            let name = self.ground.name(player);
            players.push((player, name.unwrap_or_else(|| typed.to_owned())));
        }
        let players = players.into_iter().take(PROPOSED - 1);
        players
            .map(|(player, name)| Choice::new(uuid(player)).title(name))
            .collect()
    }

    /// The same, and everybody.
    fn people(&self, options: &Options) -> Vec<Choice> {
        let typed = options.text.as_deref().unwrap_or_default().trim();
        let mut people = self.players(options);
        if "everybody".contains(&typed.to_lowercase()) || typed == "*" {
            people.push(Choice::new(EVERYBODY).title("Everybody"));
        }
        people
    }

    /// The plots as they would be after all changes of a step, and what the commands have said.
    fn tried(
        &self,
        view: &Arc<View>,
        person: Option<u128>,
        step: &Step<Object>,
    ) -> Result<(Vec<New>, Vec<Said>), No> {
        let trial = Arc::new(Trial::new(Arc::clone(view)));
        let plugin = Arc::from(&*step.who().plugin);
        let (mut plots, mut all) = (Vec::new(), Vec::new());
        for ready in step.wanted() {
            let missing = || Refused::not_found(&format!("plot {}", ready.name));
            let (spot, _) = find(view, &ready.name).ok_or_else(missing)?;
            let after = ready.after.as_ref().ok_or_else(missing)?;
            let before = quoted(view, spot)?;
            let mut told = Vec::new();
            for line in self.lines(ready, step)? {
                let said = self.ground.with(&plugin, |caller| {
                    let own = Behalf::person(caller, &plugin, person).trying(&trial);
                    own.run([&before, line.name, &line.behind], step.is_agreed())
                });
                let said = said.map_err(|why| match why {
                    Stopped::Ask(what) => No::Ask(self.ground.say(&what)),
                    Stopped::Refused(why) => {
                        let refused = self.refused(&why);
                        let mut at = step.refuse(ready, &line.path, refused.text);
                        at.reason = refused.reason;
                        at.into()
                    }
                })?;
                let wrong = said.lines.iter().find(|line| line.tone == Tone::Error);
                told.extend(wrong.map(|wrong| (line.path, self.ground.say(wrong))));
                all.push(said);
            }
            let next = trial.view();
            let (_, place) = find(&next, &ready.name).ok_or_else(missing)?;
            // A command may do less than was wanted, or something besides.
            if let Some((path, is)) = other(&after.0, &place.read().0) {
                let mut told = told.into_iter();
                let why = told.find(|(of, _)| *of == path).map(|(_, why)| why);
                let why = why.unwrap_or_else(|| match is {
                    Some(is) => format!("it would become {}", typed(&is)),
                    None => "it would be gone".to_owned(),
                });
                return Err(step.refuse(ready, &path, why).into());
            }
            plots.push((spot, place.plot.clone()));
        }
        Ok((plots, all))
    }

    /// The commands that make a plot what it shall be.
    fn lines(&self, ready: &Ready<Object>, step: &Step<Object>) -> Result<Vec<Line>, Refused> {
        let nothing = BTreeMap::new();
        let of = |one: &Option<Object>| one.as_ref().map(|one| &one.0).cloned();
        let (before, after) = (of(&ready.before), of(&ready.after));
        let (before, after) = (
            before.as_ref().unwrap_or(&nothing),
            after.as_ref().unwrap_or(&nothing),
        );
        let mut lines = people_lines(before, after);
        for (path, _) in LISTS {
            if let Some(name) = after.get(path).and_then(stranger) {
                let player = self.ground.player(&name).map(uuid);
                let text = match player {
                    Some(player) => format!("{name} is written {player}"),
                    None => format!("the server knows nobody called {name}"),
                };
                return Err(step.refuse(ready, path, text));
            }
        }
        for path in before
            .keys()
            .chain(after.keys().filter(|path| !before.contains_key(*path)))
        {
            let new = after.get(path);
            // Those of people are made already.
            if before.get(path) == new || LISTS.iter().any(|(list, _)| list == path) {
                continue;
            }
            let value = new.map(typed);
            if value
                .as_deref()
                .is_some_and(|value| value.trim().is_empty() || value.contains(char::is_control))
            {
                return Err(step.refuse(ready, path, "it has to be one line that is not empty"));
            }
            let (name, behind) = match (path.strip_prefix("flags."), value) {
                (Some(flag), Some(value)) => ("flag set", format!("{flag} {value}")),
                (Some(flag), None) => ("flag remove", flag.to_owned()),
                (None, value) if path == "alias" => match value {
                    None => ("alias", "remove".to_owned()),
                    Some(value)
                        if value.contains(|c: char| c.is_whitespace() || "\"'\\".contains(c)) =>
                    {
                        return Err(step.refuse(ready, path, "it is one word without quotes"));
                    }
                    Some(value) => ("alias", format!("set {value}")),
                },
                (None, _) => continue,
            };
            lines.push(Line {
                path: path.clone(),
                name,
                behind,
            });
        }
        Ok(lines)
    }

    /// Puts plots in, if each is as it was in this state; `false` if not.
    fn commit(
        &self,
        view: &View,
        plots: Vec<New>,
        who: &Asker,
        person: Option<u128>,
    ) -> Result<bool, Refused> {
        let by = match person {
            Some(player) => Changer::Sender(Sender::Player(player)),
            None => Changer::Plugin(who.plugin.as_str().into()),
        };
        let mut is_other = false;
        let mut plots = Some(plots);
        let done = self.ground.with(&who.plugin, |caller| {
            caller.own().server.change(&by, &mut |now| {
                for (spot, plot) in plots.take().into_iter().flatten() {
                    let old = at(view, spot);
                    let area = now.area_mut(spot.area).ok_or_else(access::no_area)?;
                    let (number, is) = access::at_rest(area, spot.id)?;
                    if old != Some(is) {
                        is_other = true;
                        return Err(soulkit::message::Message::new("access.changed"));
                    }
                    let put = area.plots.change(number, |old| *old = plot);
                    put.map_err(|why| access::refused(&why, area))?;
                }
                Ok(())
            })
        });
        match done {
            Ok(()) => Ok(true),
            Err(_) if is_other => Ok(false),
            Err(why) => Err(self.refused(&why.into())),
        }
    }
}

fn at(view: &View, spot: Spot) -> Option<&Plot> {
    let area = view.area(spot.area)?;
    area.plots.get(area.plots.at(spot.id)?)
}

/// The first value that is not as it was wanted, and what it is.
fn other(
    wanted: &BTreeMap<String, Data>,
    is: &BTreeMap<String, Data>,
) -> Option<(String, Option<Data>)> {
    let paths = wanted.keys().chain(is.keys());
    let mut paths = paths.filter(|path| wanted.get(*path) != is.get(*path));
    let path = paths.next()?;
    Some((path.clone(), is.get(path).cloned()))
}

/// The commands for those who come and go. Whoever goes from one list to another only comes there.
fn people_lines(before: &BTreeMap<String, Data>, after: &BTreeMap<String, Data>) -> Vec<Line> {
    let names = |of: &BTreeMap<String, Data>, path: &str| {
        let (everybody, players) = people(of.get(path));
        let everybody = everybody.then(|| "*".to_owned());
        let players = players.into_iter().map(uuid);
        everybody.into_iter().chain(players).collect::<Vec<_>>()
    };
    let all = |of| LISTS.map(|(path, _)| names(of, path));
    let (old, new) = (all(before), all(after));
    let mut lines = Vec::new();
    let mut add = |path: &str, name, who: Vec<String>| {
        lines.extend(who.chunks(AT_ONCE).map(|some| Line {
            path: path.to_owned(),
            name,
            behind: some.join(","),
        }));
    };
    for ((path, _), who) in LISTS.iter().zip(&old) {
        let gone = who
            .iter()
            .filter(|one| !new.iter().any(|list| list.contains(one)));
        add(path, "remove", gone.cloned().collect());
    }
    for (((path, _), name), (who, was)) in LISTS
        .iter()
        .zip(["trust", "add", "deny"])
        .zip(new.iter().zip(&old))
    {
        let come = who.iter().filter(|one| !was.contains(one));
        add(path, name, come.cloned().collect());
    }
    lines
}

/// Whose plots are not hidden from somebody.
enum Looks {
    Everywhere,
    /// Where this one belongs, and where nothing is hidden.
    As(Option<u128>),
}

impl Looks {
    /// As `/plot info` does it.
    fn may_read(&self, place: &Place<'_>) -> bool {
        let Self::As(player) = self else { return true };
        let standing = player.map(|player| place.plot.standing(player));
        !matches!(standing, None | Some(Standing::Guest | Standing::Denied))
            || !place
                .area
                .rules
                .flags
                .is_on(&place.plot.flags, flag::HIDE_INFO)
    }
}

impl<G: Ground> Objects for Plots<G> {
    type Object = Object;

    fn list(&self, ask: &Ask) -> Found<Object> {
        let view = self.ground.view();
        let looks = self.looks(&ask.who);
        let search = ask.list.search.as_deref().unwrap_or_default().trim();
        let player = if search.is_empty() {
            None
        } else {
            self.ground.player(search)
        };
        let places = view.areas().flat_map(|(_, area)| {
            area.plots.iter().map(|(_, plot)| Place {
                area,
                plot,
                foreign: view.foreign(),
            })
        });
        let places = places.filter(|place| looks.may_read(place));
        let all = places.map(|place| (place.name(), place));
        let found = ask.find_with(all, Place::value, |name, place, text| {
            let alias = place.plot.alias();
            name.to_lowercase().contains(text)
                || alias.is_some_and(|alias| alias.to_lowercase().contains(text))
                || player.is_some_and(|player| {
                    place.plot.is_owner(player) || place.plot.members.named(player).is_some()
                })
        });
        let objects = found.objects.into_iter();
        let mut answer = Found::new(objects.map(|(name, place)| (name, place.read())).collect());
        (answer.next, answer.total) = (found.next, found.total);
        answer
    }

    fn get(&self, name: &str) -> Option<Object> {
        Some(find(&self.ground.view(), name)?.1.read())
    }

    fn apply(&self, step: &mut Step<Object>) -> Result<(), No> {
        let person = if step.is_back() {
            // Nobody is asked what they may do.
            None
        } else {
            self.person(step.who())?
        };
        for _ in 0..TRIES {
            let view = self.ground.view();
            step.compare(|name| Some(find(&view, name)?.1.read()))?;
            let (plots, said) = self.tried(&view, person, step)?;
            if step.take().is_empty() {
                return Ok(());
            }
            if self.commit(&view, plots, step.who(), person)? {
                for said in said {
                    self.ground.follow_up(person, said);
                }
                return Ok(());
            }
        }
        let text = "others are changing the plot all the time: try it again in a moment";
        Err(Refused::new(Reason::Busy, text).into())
    }

    fn saving(&self) -> Option<&Soon> {
        Some(self.ground.saving())
    }

    /// Commands are run, which may wait for names of players.
    fn touches_files(&self) -> bool {
        true
    }

    fn beside(&self, name: &str) -> Beside {
        let view = self.ground.view();
        let Some((_, place)) = find(&view, name) else {
            return Beside::default();
        };
        let value = |path: &&str| Some(((*path).to_owned(), place.value(path)?));
        Beside {
            above: place.above(),
            derived: DERIVED.iter().filter_map(value).collect(),
            ..Beside::default()
        }
    }

    fn may_see(&self, who: &Asker) -> bool {
        // Of whoever is not in the game nobody knows it here; the panel does.
        let player = who
            .person
            .player
            .filter(|_| who.person.kind == Asks::Player);
        let player = player.map(Uuid::to_u128);
        let player = player.filter(|player| self.is_online(*player));
        player.is_none_or(|player| self.holds(player, &TO_SEE))
    }

    fn may_read(&self, who: &Asker, name: &str) -> bool {
        let view = self.ground.view();
        find(&view, name).is_none_or(|(_, place)| self.looks(who).may_read(&place))
    }

    fn unsaved(&self, _: &str) -> Option<String> {
        Some(self.ground.written().problem?.to_string())
    }

    fn title(&self, name: &str, object: &Object) -> Option<String> {
        let (_, id) = name.rsplit_once(' ')?;
        Some(match object.0.get("alias") {
            Some(alias) => format!("{id} {}", typed(alias)),
            None => id.to_owned(),
        })
    }

    fn help(&self, name: &str, _: &Object) -> Option<String> {
        let view = self.ground.view();
        let (_, place) = find(&view, name)?;
        let owners = place.plot.owners().filter_map(|one| self.ground.name(one));
        let owners: Vec<_> = owners.collect();
        let area = &place.area.name;
        Some(if owners.is_empty() {
            format!("In {area}")
        } else {
            format!("In {area}, of {}", owners.join(", "))
        })
    }
}
