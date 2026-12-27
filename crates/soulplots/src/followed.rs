//! Plots follow what SoulWorlds does with worlds: they go aside with a world that is deleted on
//! purpose, come back with it, and are copied with it. That holds whatever `new_world_starts_empty`
//! says, for here nobody has to guess whether it is another world. What would harm plots is refused.
//!
//! Without SoulWorlds nothing of this happens, and it costs nothing.

use std::collections::VecDeque;
use std::fs;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use soulkit::message::Message;
use soulkit_api::{Api, Event, Function, record};
use soulkit_server::sdk::{Concurrent, Load, Result, Uuid, World, scheduler};
use soulplots_core::schematic::road_file;
use soulplots_core::store::Closed;
use soulplots_core::view::{Area, View};

use crate::areas::Areas;
use crate::generator::Grounds;
use crate::plugin::SoulPlots;

record! {
    /// A world as SoulWorlds names it.
    pub struct Named {
        /// The name players type.
        name: String,
        /// Its id.
        world: String,
        /// The UUID in its folder.
        identity: Option<Uuid>,
    }
}

record! {
    /// What has become of a world. SoulWorlds' docs/api.md describes it.
    pub struct Followed {
        /// What.
        change: String,
        /// The name players type.
        name: String,
        /// Its id.
        world: String,
        /// The UUID in its folder.
        identity: Option<Uuid>,
        /// The one it is a copy of, or what it was called before it was deleted.
        from: Option<Named>,
        /// The one that had to go for it.
        left: Option<Named>,
        /// The number under which SoulWorlds waits. An older one does not.
        news: Option<u64>,
    }
}

record! {
    /// What is about to happen to a world.
    pub struct Asked {
        /// What.
        what: String,
        /// The number of the question.
        ask: u64,
        /// The name players type.
        name: String,
        /// Its id.
        world: String,
        /// The one that is copied.
        from: Option<Named>,
    }
}

record! {
    /// Why it shall not happen.
    pub struct Refusal {
        /// The number of the question.
        ask: u64,
        /// The reason.
        text: String,
    }
}

record! {
    /// Something SoulWorlds has told.
    pub struct News {
        /// Its number.
        news: u64,
    }
}

static SOULWORLDS: Api = Api::new("soulworlds", (1, 0));
const REFUSE: Function<Refusal, ()> = Function::open("ask.refuse", "");
/// SoulWorlds keeps its work written down between the two, so after a crash it tells it again.
const WAIT: Function<News, ()> = Function::open("news.wait", "");
const DONE: Function<News, ()> = Function::open("news.done", "");

/// What has happened and is still to be followed, in this order.
#[derive(Debug, Default)]
pub struct Queue {
    changes: Mutex<VecDeque<Followed>>,
    /// One is followed at a time.
    following: Mutex<()>,
}

/// Hears it from SoulWorlds. In `load`.
pub fn listen(load: &mut Load<SoulPlots, Concurrent>) -> Result<()> {
    let told: Event<Followed> = Event::new("soulworlds:world-fields", "");
    told.listen(load, |plugin, ctx, change| {
        let followed = ["cloned", "deleted", "restored", "exchanged", "regenerated"];
        if followed.contains(&change.change.as_str()) {
            let next = Follower {
                areas: plugin.areas.clone(),
                grounds: Arc::clone(&plugin.grounds),
            };
            if let Some(news) = change.news {
                // Without it only a crash at this moment would do harm.
                let _ = SOULWORLDS.call(ctx, &WAIT, News { news });
            }
            let queue = Arc::clone(&plugin.followed);
            lock(&queue.changes).push_back(Followed::clone(change));
            scheduler::run_async(move || {
                let _one = lock(&queue.following);
                let change = lock(&queue.changes).pop_front();
                if let Some(change) = change {
                    next.follow(&change);
                    if let Some(news) = change.news {
                        // Changes are on the disk only within a second.
                        next.areas.files().saved(Box::new(move |_| {
                            // If SoulWorlds has gone or has given up, nobody waits.
                            let _ = SOULWORLDS.call_from_thread(&DONE, News { news });
                        }));
                    }
                }
            })?;
        }
        Ok(())
    })?;
    let asked: Event<Asked> = Event::new("soulworlds:ask-fields", "");
    asked.listen(load, |plugin, ctx, asked| {
        if let Some(why) = refusal(&plugin.areas.get(), asked) {
            asked.cancel();
            let (ask, text) = (asked.ask, plugin.kit.texts().plain(&why));
            // It is refused in any case, only without the reason if this fails.
            let _ = SOULWORLDS.call(ctx, &REFUSE, Refusal { ask, text });
        }
        Ok(())
    })?;
    Ok(())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether an area lies in this world. Its settings may say the name or the id.
fn is_of(area: &Area, name: &str, id: &str) -> bool {
    let short = id.strip_prefix("minecraft:").unwrap_or(id);
    [name, id, short].iter().any(|name| area.is_in(name))
}

/// Why something must not happen now.
fn refusal(view: &View, asked: &Asked) -> Option<Message> {
    let (name, id) = match (&*asked.what, &asked.from) {
        ("clone", Some(from)) => (&from.name, &from.world),
        ("regenerate" | "exchange", _) => (&asked.name, &asked.world),
        _ => return None,
    };
    let is_there = |area: &Area| is_of(area, name, id);
    let mut works = view.works().iter();
    let is_at_work = works.any(|(_, work)| {
        // What is done is in a copy of the world, and in the state that is kept when it goes.
        if work.is_settled() {
            return false;
        }
        let mut places = work.places();
        places.any(|place| {
            view.find(&place.area)
                .is_some_and(|(_, area)| is_there(area))
        })
    });
    let is_at_work = is_at_work.then(|| Message::new("work.in-world"));
    if asked.what != "regenerate" {
        return is_at_work;
    }
    let areas = view.areas().filter(|(_, area)| is_there(area));
    let owned = areas.flat_map(|(_, area)| area.plots.iter());
    let owned = owned.filter(|(_, plot)| plot.owners().next().is_some());
    let owned = owned.count();
    if owned > 0 {
        // That holds longer.
        return Some(Message::new("work.owned-in-world").arg(Message::count(owned)));
    }
    is_at_work
}

struct Follower {
    areas: Areas,
    grounds: Arc<Grounds>,
}

impl Follower {
    fn follow(&self, change: &Followed) {
        let number = |identity: Option<Uuid>| identity.map(Uuid::to_u128);
        let identity = number(change.identity);
        let world = self.world_of(&change.name, &change.world);
        let from = change.from.as_ref();
        let from = from.map(|from| {
            (
                self.world_of(&from.name, &from.world),
                number(from.identity),
            )
        });
        let done = match (&*change.change, from, identity) {
            ("deleted", _, Some(gone)) => self.areas.part(&world, gone, None),
            ("exchanged", from, Some(next)) => {
                // The same world in an earlier state keeps its plots.
                let left = change.left.as_ref().and_then(|left| number(left.identity));
                let former = from.as_ref().map_or(&*world, |(name, _)| name);
                match left.filter(|gone| *gone != next) {
                    Some(gone) => self.areas.part(&world, gone, Some((next, former))),
                    None => self.renewed(&world),
                }
            }
            ("regenerated", ..) => self.renewed(&world),
            ("restored", Some((former, whose)), Some(own)) if whose == Some(own) => self
                .with_areas(&former, &world, change, || {
                    self.areas.bring_back(&world, (&former, own), false)
                }),
            ("restored" | "cloned", Some((former, whose)), _) => {
                self.with_areas(&former, &world, change, || {
                    self.copy(&former, whose, &world)
                })
            }
            _ => Ok(()),
        };
        if let Err(error) = done {
            let what = Message::new("store.not-followed").arg(error.to_string());
            self.areas.files().log(&world, what);
        }
    }

    /// The same world has other ground than before.
    fn renewed(&self, world: &str) -> io::Result<()> {
        let done: std::result::Result<(), Closed> = self.areas.change(|view| {
            view.renewed(world);
            Ok(())
        });
        done.map_err(|_| io::Error::other("the areas are closed"))
    }

    /// What the settings call a world.
    fn world_of(&self, name: &str, id: &str) -> String {
        let view = self.areas.get();
        let mut areas = view.areas();
        let known = areas.find(|(_, area)| is_of(area, name, id));
        known.map_or_else(|| name.to_owned(), |(_, area)| area.world.to_string())
    }

    /// Sees to it that the world has the same areas as the `former` one, and gives them their plots
    /// before they count.
    fn with_areas(
        &self,
        former: &str,
        world: &str,
        change: &Followed,
        give: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        let files = self.areas.files();
        let mut new = Vec::new();
        let known = files.areas();
        for name in known.names() {
            let Some(settings) = known.get(name) else {
                continue;
            };
            let own = settings.world_of(name);
            if !own.eq_ignore_ascii_case(former) {
                continue;
            }
            let copy = format!("{world}{}", &name[own.len()..]);
            if known.get(&copy).is_some() {
                continue;
            }
            if !settings.is_partial() {
                self.copy_schematics(name, &copy)?;
            }
            match self.areas.add(&copy, settings) {
                Ok(()) => new.push((copy, settings.is_partial())),
                Err(why) => files.log(&copy, why),
            }
        }
        give()?;
        if !new.is_empty()
            && let Ok(world) = World::find(&change.world)
        {
            self.areas.loaded(world.0);
        }
        for (area, _) in new.iter().filter(|(_, is_partial)| !is_partial) {
            // Chests and signs of its schematics are put into new chunks from here on. What is wrong
            // with the schematics the console has said.
            let _ = self.grounds.blank(area);
        }
        Ok(())
    }

    /// Schematics of roads and plots belong to an area by its name.
    fn copy_schematics(&self, from: &str, to: &str) -> io::Result<()> {
        let files = self.areas.files();
        let folder = files.folder(&files.settings().paths.schematics);
        for name in ["sideroad", "intersection", "plot"] {
            let place = |area| road_file(area, name).below(&folder);
            let (from, to) = (place(from), place(to));
            if from.try_exists()? && !to.try_exists()? {
                if let Some(parent) = to.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(from, to)?;
            }
        }
        Ok(())
    }

    /// The plots of the world itself, or those that went aside with it.
    fn copy(&self, former: &str, whose: Option<u128>, world: &str) -> io::Result<()> {
        let view = self.areas.get();
        let mut areas = view.areas().filter(|(_, area)| area.is_in(former));
        let is_there = areas.any(|(_, area)| !area.is_gone && area.identity == whose);
        match whose {
            Some(whose) if !is_there => self.areas.bring_back(world, (former, whose), true),
            _ => self.areas.copy(former, world),
        }
    }
}
