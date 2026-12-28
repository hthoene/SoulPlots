//! The example of SoulPlots: a plugin that gives plots to shops and keeps those of the market from
//! being deleted, through the crate `soulplots-api`. It runs without SoulPlots as well, and says so
//! when it is asked for something.
//!
//! `/market <deed> [text] [field=value]…` does one thing at a time, from the console too, and tells
//! what came of it. `scripts/interface.py` tries SoulPlots that way.
//!
//! | Deed | What it does |
//! |---|---|
//! | `open <player>` | a plot for a shop: the next free one, or `plot=1;2`; also `size=2,1`, `free` |
//! | `change <plot>` | any change: `flag.pvp=true alias=market-1 trust=Kim remove=* owner=Kim home=1,64,1`. With `seen.flags.pvp=<version>` only if the value is still that one |
//! | `work <plot>` | `do=clear`, any work: `do=merge way=east`, `do=swap to=3;1`, `do=set component=floor blocks=stone`; the log says when it is over. The same `id=<uuid>` again begins nothing |
//! | `order <id>` | tells how far an order is, also after a start of the server |
//! | `show <plot>` | tells what a plot has, with `versions` its versions |
//! | `saved <plot>` | tells whether values with these versions are on the disk: `seen.flags.pvp=<version>` |
//! | `stall <plot>` | tells what a sale there costs, what is sold and what the market has noted, which are flags of this plugin: `/plot flag set market-tax 7` for owners, and `change 1;2 flag.market-note=paid` for the last one, which nobody else sees |
//! | `list` | tells which plots there are: `area=plots owner=Kim member=Kim count=5` |
//! | `areas` | tells which areas there are |
//! | `at <x,y,z>` | tells which plot is there and what `flag=pvp` comes to |
//! | `many <places>` | asks for that many places at once |
//! | `left <player>` | how many plots somebody may still have |
//! | `cost <calls>` | how long a call takes |
//! | `pages` | changes values on all pages for a panel and puts them back; the log says what is wrong. Only natively |
//!
//! The area is `plotworld`, unless `area=` names another one, and its world `minecraft:plotworld`,
//! unless `world=` does.
//!
//! **Plots whose name begins with `market` stay:** nobody deletes or clears them, whoever wants it.
//! The question SoulPlots asks does not say the name, so the handler asks for it.

#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::mem;
use std::thread;
use std::time::Instant;

use soulkit::arguments;
use soulkit::command::kind::{Choice, Word, Words};
use soulkit::command::{App, Command, Commands, Optional, Required};
use soulkit::message::Message;
use soulkit::uuid;
use soulkit_api::panel::testing::Trial;
use soulkit_server::sdk::{self, BlockPos, Ctx, info, prelude::*};
use soulkit_server::{Act, Kit, act};
use soulplots_api::{
    ARE_SAVED, ASK, Asked, At, CHANGE, CROSSED, Change, Claim, Component, Done, Fault, Flag, GET,
    Goal, Home, LIST, List, On, Outcome, PLOT, PLOTS_AT, Part, SAVED, SOULPLOTS, Seen, Side, Size,
    Stored, Unsure, Versions, WORKS, Which, Who, Work, Wrong, add_flags, areas, change, claim,
    flag_at, flag_of, limit, plot, plot_at, plots, progress,
};

/// The area of the market, unless `area=` says something else.
const AREA: &str = "plotworld";
/// Its world, unless `world=` does.
const WORLD: &str = "minecraft:plotworld";
/// How the names of its plots begin.
const NAME: &str = "market";

const TAX: Flag<u32> = Flag::new("market-tax", "What a sale on this plot costs.").default("5");
const GOODS: Flag<Vec<String>> = Flag::new("market-goods", "What is sold on this plot.");
const NOTE: Flag<String> = Flag::new("market-note", "What the market notes.").hidden();

/// What the library has to know about the plugin.
#[derive(Debug)]
struct Market;

impl App for Market {
    type Own = ();
    type Effect = Act;
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Deed {
    Open,
    Change,
    Work,
    Order,
    Show,
    Saved,
    Stall,
    List,
    Areas,
    At,
    Many,
    Left,
    Cost,
    Pages,
}

const DEEDS: Choice<Deed> = Choice(&[
    (&["open"], Deed::Open),
    (&["change"], Deed::Change),
    (&["work"], Deed::Work),
    (&["order"], Deed::Order),
    (&["show"], Deed::Show),
    (&["saved"], Deed::Saved),
    (&["stall"], Deed::Stall),
    (&["list"], Deed::List),
    (&["areas"], Deed::Areas),
    (&["at"], Deed::At),
    (&["many"], Deed::Many),
    (&["left"], Deed::Left),
    (&["cost"], Deed::Cost),
    (&["pages"], Deed::Pages),
]);

arguments! {
    struct Input for Market {
        deed: Deed = Required(DEEDS),
        text: Option<String> = Optional(Word),
        fields: Option<String> = Optional(Words),
    }
}

const COMMANDS: Commands<Market> = &[&[&Command::new(&["market"], "market.use", |given, _| {
    let Input { deed, text, fields } = Input::read(given)?;
    let (mut text, mut fields) = (text.unwrap_or_default(), fields.unwrap_or_default());
    if text.contains('=') {
        // `list` needs nothing before the fields.
        fields = format!("{} {fields}", mem::take(&mut text));
    }
    Ok(act(move |here| {
        let Some(ctx) = here.ctx() else {
            return Ok(Vec::new());
        };
        let said = match run(ctx, deed, &text, &Fields::read(&fields)) {
            Ok(said) => said,
            Err(Fault::Missing(why)) => format!("no SoulPlots: {why}"),
            Err(Fault::Refused(no)) => {
                let conflicts = no.conflicts().into_iter().map(|conflict| {
                    let by = conflict.by.map_or("nobody knows".to_owned(), |by| {
                        format!("{} {}", by.kind.word(), by.id.unwrap_or_default())
                    });
                    let (field, version) = (conflict.field, conflict.version);
                    let value = conflict.value;
                    format!("; {field} is {value:?}, version {version}, by {by}")
                });
                let conflicts: String = conflicts.collect();
                let (word, text) = (no.reason.word(), &no.text);
                format!("SoulPlots refuses, {word}: {text}{conflicts}")
            }
            Err(fault) => format!("failed: {fault}"),
        };
        Ok(vec![Message::text(format!("market {deed:?}: {said}"))])
    }))
})
.text("")
.takes(Input::PARAMS)]];

/// What is typed as `field=value`.
struct Fields<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Fields<'a> {
    fn read(text: &'a str) -> Self {
        let fields = text.split_whitespace();
        Self(
            fields
                .map(|one| one.split_once('=').unwrap_or((one, "")))
                .collect(),
        )
    }

    fn get(&self, name: &str) -> Option<&'a str> {
        let mut fields = self.0.iter();
        fields
            .find(|(field, _)| *field == name)
            .map(|(_, value)| *value)
    }

    fn area(&self) -> &'a str {
        self.get("area").unwrap_or(AREA)
    }

    fn world(&self) -> &'a str {
        self.get("world").unwrap_or(WORLD)
    }

    /// The versions somebody has seen, `seen.flags.pvp=<version>`.
    fn seen(&self) -> Result<Versions, Fault> {
        let seen = self.0.iter().filter_map(|(field, version)| {
            let field = field.strip_prefix("seen.")?;
            Some(version.parse().map(|version| (field.to_owned(), version)))
        });
        Ok(seen.collect::<Result<_, Wrong>>()?)
    }

    fn player(&self, name: &str) -> Result<Option<Uuid>, Fault> {
        self.get(name).map(player).transpose()
    }
}

fn run(ctx: &Ctx<'_>, deed: Deed, text: &str, fields: &Fields<'_>) -> Result<String, Fault> {
    match deed {
        Deed::Open => open(ctx, player(text)?, fields),
        Deed::Change => {
            let one = one_change(text, fields)?;
            if one.expects.is_empty() {
                let differs = change(ctx, one)?;
                return Ok(format!("[{}] changed", differs.join(" ")));
            }
            let changed = SOULPLOTS.call(ctx, &CHANGE, one.with_versions())?;
            let now = changed.plots.unwrap_or_default().pop();
            let now = now.map_or(String::new(), |now| versions(&now.versions));
            Ok(format!(
                "[{}] changed, now {now}",
                changed.differs.join(" ")
            ))
        }
        Deed::Saved => {
            let seen = Seen {
                area: fields.area().to_owned(),
                plot: text.to_owned(),
                versions: fields.seen()?,
            };
            let kept = SOULPLOTS.call(ctx, &ARE_SAVED, Unsure { plots: vec![seen] })?;
            let states: Vec<_> = kept.plots.iter().map(Stored::word).collect();
            let (states, why) = (states.join(", "), kept.text.unwrap_or_default());
            Ok(format!("{states}, everything: {}. {why}", kept.all))
        }
        Deed::Show if fields.get("versions").is_some() => {
            let which = Which::of(fields.area(), text).with_versions();
            Ok(versions(&SOULPLOTS.call(ctx, &GET, which)?.versions))
        }
        Deed::Work => {
            let work = one_work(text, fields)?;
            let id = work.start(ctx, |_, outcome| {
                tell(&outcome);
                Ok(())
            })?;
            Ok(format!(
                "{} is on the way as {}",
                work.work.word(),
                uuid::write(id.to_u128())
            ))
        }
        Deed::Order => {
            let order = progress(ctx, order_id(text)?)?;
            let (text, next) = (order.text, order.next_ms);
            let end = order.end.map(|done| said(&done));
            Ok(format!(
                "{} {end:?}, {text:?}, next in {next:?} ms",
                order.state.word()
            ))
        }
        Deed::Show => show(ctx, fields.area(), text),
        Deed::Stall => {
            let area = fields.area();
            let tax = TAX.of(ctx, area, text)?.unwrap_or_default();
            let goods = GOODS.of(ctx, area, text)?.unwrap_or_default();
            let note = NOTE.of(ctx, area, text)?;
            Ok(format!(
                "a sale costs {tax}, sells {goods:?}, note {note:?}"
            ))
        }
        Deed::List => list(ctx, fields),
        Deed::Areas => {
            let areas = areas(ctx)?.into_iter().map(|area| {
                let floor = area.heights.map(|heights| heights.floor);
                format!(
                    "{} in {:?} is {}, plots of {}x{} with roads of {}, floor {floor:?}, {} owned",
                    area.area,
                    area.world_id,
                    area.kind.word(),
                    area.size_x,
                    area.size_z,
                    area.road,
                    area.plots
                )
            });
            Ok(areas.collect::<Vec<_>>().join("; "))
        }
        Deed::At => {
            let (at, world) = (block(text)?, fields.world());
            let flag = fields.get("flag").unwrap_or("pvp");
            let value = flag_at(ctx, flag, world, at)?;
            let place = match plot_at(ctx, world, at)? {
                None => "outside".to_owned(),
                Some(place) if place.on == On::Road => format!("road of {}", place.area),
                Some(place) => {
                    let plot = place.plot.unwrap_or_default();
                    let owned = if place.owned { "owned" } else { "free" };
                    format!("plot {plot} of {}, {owned}", place.area)
                }
            };
            Ok(format!("{place}, {flag} is {value:?}"))
        }
        Deed::Many => many(ctx, fields.world(), number(text)?),
        Deed::Left => {
            let limit = limit(ctx, player(text)?, fields.area())?;
            let (has, left) = (limit.has, limit.left());
            Ok(format!("has {has}, {left:?} left"))
        }
        Deed::Cost => cost(ctx, fields.world(), number(text)?),
        Deed::Pages => pages(),
    }
}

/// A plot for a shop, where people may hit each other over the price.
fn open(ctx: &Ctx<'_>, player: Uuid, fields: &Fields<'_>) -> Result<String, Fault> {
    let area = fields.area();
    let wish = if let Some(plot) = fields.get("plot") {
        Claim::of(player, area, plot)
    } else {
        let size = fields.get("size").unwrap_or("1,1");
        let (x, z) = size.split_once(',').ok_or_else(|| wrong("size=2,1"))?;
        let (x, z) = (number(x)?, number(z)?);
        Claim::next(player, area, Size { x, z })
    };
    let free = fields.get("free").is_some();
    let got = claim(ctx, if free { wish.for_free() } else { wish })?;
    if got.paying {
        // It belongs to nobody yet. `soulplots:plot` tells when it does.
        return Ok(format!("{} is being paid", got.plot));
    }
    match change(ctx, Change::of(area, &*got.plot).flag("pvp", "true")) {
        // Several plots are being joined. `soulplots:ground` tells when that is done.
        Err(Fault::Refused(no)) if no.reason.word() == "busy" => Ok(format!(
            "{} is claimed, and work is running there",
            got.plot
        )),
        done => done.map(|_| format!("{} is claimed", got.plot)),
    }
}

/// A change out of typed fields.
fn one_change(plot: &str, fields: &Fields<'_>) -> Result<Change, Fault> {
    let mut begin = Change::of(fields.area(), plot);
    begin.expects = fields.seen()?;
    let mut fields = fields.0.iter();
    fields.try_fold(begin, |change, &(field, value)| {
        let who = || {
            if value == "*" {
                Ok(Who::Everybody)
            } else {
                player(value).map(Who::Player)
            }
        };
        if let Some(flag) = field.strip_prefix("flag.") {
            return Ok(if value.is_empty() {
                change.no_flag(flag)
            } else {
                // So that values with spaces can be typed.
                change.flag(flag, value.replace('+', " "))
            });
        }
        Ok(match field {
            "area" | "world" => change,
            seen if seen.starts_with("seen.") => change,
            "alias" if value.is_empty() => change.no_alias(),
            "alias" => change.alias(value),
            "home" if value.is_empty() => change.no_home(),
            "home" => {
                let BlockPos { x, y, z } = block(value)?;
                change.home(Home {
                    x: f64::from(x) + 0.5,
                    y: y.into(),
                    z: f64::from(z) + 0.5,
                    yaw: 90.0,
                    pitch: 0.0,
                })
            }
            "remove" => change.remove(who()?),
            "trust" => change.trust(who()?),
            "add" => change.add(who()?),
            "deny" => change.deny(who()?),
            "owner" => change.owner(player(value)?),
            _ => return Err(wrong(&format!("there is no field {field}"))),
        })
    })
}

/// A work out of typed fields.
fn one_work(plot: &str, fields: &Fields<'_>) -> Result<Work, Fault> {
    // So that values with spaces can be typed.
    let own = |field| fields.get(field).map(|value| value.replace('+', " "));
    let needs = |field: &str| wrong(&format!("{field}= is missing"));
    let what = fields.get("do").ok_or_else(|| needs("do"))?;
    let mut work = Work::clear(fields.area(), plot);
    work.work = what.into();
    work.way = fields.get("way").map(Side::from);
    work.to = fields.get("to").map(Goal::from);
    work.schematic = own("schematic");
    work.component = fields.get("component").map(Component::from);
    work.blocks = own("blocks");
    work.biome = own("biome");
    if let Some(id) = fields.get("id") {
        work.id = order_id(id)?;
    }
    Ok(work)
}

fn order_id(text: &str) -> Result<Uuid, Fault> {
    let id = uuid::read(text).ok_or_else(|| wrong("that is no UUID"))?;
    Ok(Uuid::from_u128(id))
}

/// What the market does when an order is over: it says so.
fn tell(outcome: &Outcome<Done>) {
    match outcome {
        Outcome::Ended(done) => info!("market is told: {}", said(done)),
        Outcome::Lost => info!("market is told nothing: SoulPlots has gone"),
    }
}

fn said(done: &Done) -> String {
    let id = uuid::write(done.id.to_u128());
    let (work, end, text) = (done.work.word(), done.end.word(), &done.text);
    format!(
        "{id} {work} of {} in {} is {end} {text:?}",
        done.plot, done.area
    )
}

fn show(ctx: &Ctx<'_>, area: &str, id: &str) -> Result<String, Fault> {
    let plot = plot(ctx, area, id)?;
    let boxes = plot.boxes.iter();
    let boxes =
        boxes.map(|one| format!("{},{}..{},{}", one.min_x, one.min_z, one.max_x, one.max_z));
    let pvp = flag_of(ctx, "pvp", area, id)?;
    Ok(format!(
        "{} is [{}] at [{}], owned {}, owners {}, trusted {}, added {}, denied {}, alias {:?}, \
         home {:?}, flags {:?}, pvp {pvp:?}",
        plot.plot,
        plot.plots.join(" "),
        boxes.collect::<Vec<_>>().join(" "),
        plot.owned,
        plot.owners.len(),
        names(&plot.trusted),
        names(&plot.added),
        names(&plot.denied),
        plot.alias,
        plot.home.map(|home| [home.x, home.y, home.z]),
        plot.flags,
    ))
}

fn list(ctx: &Ctx<'_>, fields: &Fields<'_>) -> Result<String, Fault> {
    let wanted = List {
        area: fields.get("area").map(str::to_owned),
        owner: fields.player("owner")?,
        member: fields.player("member")?,
        count: fields.get("count").map_or(Ok(100), number)?,
        // The names are not needed, so SoulPlots does not collect them.
        only: Some(vec![Part::Ground]),
        ..List::all()
    };
    let first = SOULPLOTS.call(ctx, &LIST, wanted.clone())?;
    let all = plots(ctx, &wanted)?;
    let named = all.iter().take(5).map(|plot| plot.plot.as_str());
    let named: Vec<_> = named.collect();
    Ok(format!(
        "{} plots, {} in the first part: {}",
        all.len(),
        first.entries.len(),
        named.join(", ")
    ))
}

/// Many questions as one call, which is much cheaper than one after the other.
fn many(ctx: &Ctx<'_>, world: &str, count: u32) -> Result<String, Fault> {
    let places = 0..i32::try_from(count).unwrap_or(i32::MAX);
    let places = places.map(|x| BlockPos { x, y: 64, z: 10 });
    let asked = At {
        world: world.to_owned(),
        at: None,
        places: Some(places.collect()),
    };
    let places = SOULPLOTS.call(ctx, &PLOTS_AT, asked)?.places;
    let places = places.unwrap_or_default();
    let on = |what: On| {
        let there = places.iter().flatten();
        there.filter(|place| place.on == what).count()
    };
    Ok(format!(
        "{} places, {} on plots, {} on roads",
        places.len(),
        on(On::Plot),
        on(On::Road)
    ))
}

/// How long a call takes that asks for the plot at a place.
fn cost(ctx: &Ctx<'_>, world: &str, calls: u32) -> Result<String, Fault> {
    let at = BlockPos { x: 9, y: 64, z: 9 };
    let mut best = f64::INFINITY;
    for _ in 0..10 {
        let start = Instant::now();
        for _ in 0..calls.max(1) {
            plot_at(ctx, world, at)?;
        }
        best = best.min(start.elapsed().as_secs_f64() / f64::from(calls.max(1)));
    }
    Ok(format!("{:.2} µs a call", best * 1e6))
}

fn wrong(what: &str) -> Fault {
    Error::msg(what.to_owned()).into()
}

fn number(text: &str) -> Result<u32, Fault> {
    text.parse().map_err(|_| wrong("that is no number"))
}

/// A player in the game, or `nobody`, who never is.
fn player(text: &str) -> Result<Uuid, Fault> {
    if text == "nobody" {
        return Ok(Uuid::from_u128(1));
    }
    Ok(Player::find(text)?.uuid())
}

fn block(text: &str) -> Result<BlockPos, Fault> {
    let numbers: Result<Vec<i32>, _> = text.split(',').map(str::parse).collect();
    match numbers.as_deref() {
        Ok(&[x, y, z]) => Ok(BlockPos { x, y, z }),
        _ => Err(wrong("that is no block x,y,z")),
    }
}

fn versions(versions: &Versions) -> String {
    let each = versions
        .iter()
        .map(|(field, version)| format!("{field}={version}"));
    each.collect::<Vec<_>>().join(" ")
}

fn names(people: &[Who]) -> String {
    let names: Vec<_> = people.iter().map(ToString::to_string).collect();
    format!("[{}]", names.join(" "))
}

/// Whether a plot of the market is about to go.
fn is_kept(ctx: &Ctx<'_>, asked: &Asked) -> bool {
    let Some(id) = asked.plot.as_deref() else {
        return false;
    };
    if !matches!(&*asked.what, "clear" | "delete") {
        return false;
    }
    match plot(ctx, &asked.area, id) {
        Ok(plot) => plot.alias.is_some_and(|name| name.starts_with(NAME)),
        Err(fault) => {
            // In the WASM build of SoulPlots nobody gets an answer here.
            info!("market does not know whose plot {id} is: {fault}");
            false
        }
    }
}

/// Plays a panel for the pages, on a thread of its own, since it waits for the disk.
fn pages() -> Result<String, Fault> {
    let trial = || {
        let start = Instant::now();
        let trial = Trial::on_server("soulplots");
        let faults = trial
            .example("expiry", "creative", BTreeMap::new())
            .faults();
        for fault in &faults {
            info!("market finds on a page: {fault}");
        }
        let (count, seconds) = (faults.len(), start.elapsed().as_secs_f32());
        info!("market has tried the pages in {seconds:.1} s, {count} faults");
    };
    let thread = thread::Builder::new().name("market-pages".to_owned());
    thread
        .spawn(trial)
        .map_err(|error| Error::msg(error.to_string()))?;
    Ok("begun".to_owned())
}

struct MarketPlugin;

impl Plugin for MarketPlugin {
    fn load(load: &mut Load<Self>) -> Result<Self> {
        WORKS.listen(load)?;
        add_flags(
            load,
            "market",
            [TAX.describe(), GOODS.describe(), NOTE.describe()],
        )?;
        ASK.listen(load, |_, ctx, asked| {
            if is_kept(ctx, asked) {
                info!("market keeps {:?} from {}", asked.plot, asked.what);
                asked.cancel();
            }
            Ok(())
        })?;
        PLOT.listen(load, |_, _, told| {
            let plot = told.plot.as_ref().map_or("all", |plot| &plot.plot);
            let differs = told.differs.join(" ");
            let by = told.by.as_deref().unwrap_or("nobody else");
            info!(
                "market hears: {} {plot} [{differs}], by {by}",
                told.change.word()
            );
            Ok(())
        })?;
        SAVED.listen(load, |_, _, told| {
            let why = told.text.as_deref().unwrap_or_default();
            info!("market hears: the plots are saved: {} {why}", told.saved);
            Ok(())
        })?;
        CROSSED.listen(load, |_, _, step| {
            if let Some(plot) = &step.entered {
                info!("market hears: into {}", plot.plot);
            }
            Ok(())
        })?;
        Kit::new("market", COMMANDS, |_| ()).load(load)?;
        Ok(Self)
    }
}

sdk::export_plugin!(MarketPlugin);
