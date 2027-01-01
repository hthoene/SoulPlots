//! The plugin's life: what it registers and starts.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use soulkit::command::spec::Familiar;
use soulkit::command::{Caller as _, Sender};
use soulkit_protect::State;
use soulkit_protect_server::contract::GRANT;
use soulkit_protect_server::movement::{self, Walks};
use soulkit_protect_server::{Kept, Wake, handler as shared};
use soulkit_server::api::Tell;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};
use soulkit_server::{Kit, PermissionSets, PlayerData, players, target};
use soulplots_api::SAVED;
use soulplots_commands::{COMMANDS, Changer, Effect, Seen, Server};
use soulplots_core::import::Staged;
use soulplots_core::profile::Profile;
use soulplots_core::view::View;

use crate::areas::Areas;
use crate::around::{self, Around};
use crate::bank::Till;
use crate::borders::Borders;
use crate::contract::{self, Events};
use crate::expiry::Expiry;
use crate::exports::Archive;
use crate::files::Files;
use crate::followed::{self, Queue};
use crate::foreign::{self, Orders};
use crate::generator::Grounds;
use crate::library::Library;
use crate::needs::Handlers;
use crate::rights::Rights;
use crate::roads::Roads;
use crate::travel::Travel;
use crate::untouched::Untouched;
use crate::visit::{self, Visits};
use crate::works::{Shelf, Works};
use crate::{fresh, handler, menu, nodes};

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulPlots {
    pub(crate) kit: Arc<Kit<soulplots_commands::SoulPlots>>,
    /// What players may do.
    pub(crate) rights: Rights,
    /// The plots.
    pub(crate) areas: Areas,
    /// What happens on the ground.
    pub(crate) works: Works,
    pub(crate) grounds: Arc<Grounds>,
    /// What the handlers remember.
    pub(crate) memory: handler::Memory,
    /// The borders of the worlds.
    pub(crate) borders: Borders,
    /// Who comes to plots and leaves them.
    pub(crate) visits: Visits,
    /// What is kept of players.
    players: PlayerData<Profile>,
    /// The permissions that bring many others.
    packs: PermissionSets,
    /// Everything commands and other plugins ask for.
    pub(crate) server: Arc<Around>,
    /// What other plugins have ordered.
    pub(crate) orders: Orders,
    /// What SoulWorlds has done to worlds.
    pub(crate) followed: Arc<Queue>,
}

impl ConcurrentPlugin for SoulPlots {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let folder = data_dir()?;
        // First, so that everything below reads what an import has brought.
        let notes = Staged::of(&folder).begin();
        let mut wake = Wake::default();
        shared::register(load, &mut wake)?;
        handler::register(load, &mut wake)?;
        visit::register(load, &mut wake)?;
        let walks = Walks::new(load, folder.join("modes"))?;
        let players = PlayerData::new("soulplots", folder.join("players"), players::WAIT);
        let state = Arc::new(State::new(View::default()));
        let rights = Rights {
            untouched: Untouched::new(Arc::clone(&state)),
            state,
            kept: Arc::new(Kept::default()),
            players: players.clone(),
        };
        let events = Events::new()?;
        let handlers = Handlers::new(wake, rights.clone(), events);
        let state = Arc::clone(&rights.state);
        let (temp, shelf) = (folder.join("temp"), Shelf::new(&folder));
        let till: Arc<Till> = Arc::default();
        players.load(load)?;
        let borders = Borders::default();
        Borders::follow(load)?;
        menu::follow(load)?;
        followed::listen(load)?;
        hear_of_the_stop(load)?;
        let (files, problems) = Files::open(folder, state, Tell::while_heard(SAVED)?);
        let settings = files.settings();
        contract::register(&rights, &files, &players)?;
        let areas = Areas::new(files, handlers);
        let expiry = Expiry::new(areas.clone(), rights.clone());
        areas.keep_with(expiry.clone(), Roads::new(rights.clone()));
        load.on::<event::WorldLoad>()
            .priority(Priority::LOWEST)
            .handle(|plugin, _, event| {
                plugin.areas.loaded(event.world());
                plugin.grounds.loaded(event.world());
                plugin.works.look();
                plugin.works.compare_ground();
                plugin.works.look_at_arrivals();
                plugin.borders.read_soon(event.world())
            })?;
        load.on::<event::WorldLoadFailed>()
            .handle(|plugin, _, event| {
                plugin.grounds.failed(event.dimension());
                Ok(())
            })?;
        load.on::<event::WorldUnload>()
            .priority(Priority::MONITOR)
            .ignore_cancelled()
            .handle(|plugin, _, event| {
                plugin.rights.untouched.leave_world(event.world());
                plugin.works.leave_world(event.world());
                plugin.areas.unloaded(event.world());
                plugin.borders.unloaded(event.world());
                Ok(())
            })?;
        load.on::<event::ResourcesReloaded>()
            .handle(|plugin, _, _| plugin.areas.read_tags())?;

        let familiar = if settings.commands.familiar_names {
            Familiar::With
        } else {
            Familiar::Without
        };
        // The commands need the texts, which need the commands' kit.
        let (travel, archive) = (Arc::new(OnceLock::new()), Arc::new(OnceLock::new()));
        let to_come = Arc::new(OnceLock::new());
        let (flags, link) = foreign::register(load, &areas)?;
        let server = Arc::new(Around {
            areas: areas.clone(),
            players: players.clone(),
            till: Arc::clone(&till),
            borders: borders.clone(),
            rights: rights.clone(),
            expiry: expiry.clone(),
            grounds: Arc::clone(&to_come),
            library: Library::new(areas.files().clone()),
            flags,
            op_permissions: settings.op_permissions,
        });
        let kit = commands(&areas, &server, &travel, &archive);
        let kit = Arc::new(kit.familiar(familiar).asks(events.ask()));
        let wait = settings.messages.repeat_after_ms;
        kit.texts().repeat_after(Duration::from_millis(wait.into()));
        let journeys = soulkit_server::Travel::new();
        journeys.load(load)?;
        travel.get_or_init(|| Travel {
            kept: Arc::clone(&rights.kept),
            texts: Arc::clone(kit.texts()),
            handlers: areas.handlers(),
            journeys,
        });
        let visits = Visits {
            rights: rights.clone(),
            files: areas.files().clone(),
            travel,
            walks,
            expiry,
            events,
        };
        areas.follow_players(visits.clone());
        let handlers = areas.handlers();
        players.on_loaded(move |player, _| {
            if let Some(handlers) = handlers.upgrade() {
                handlers.look_at(player);
            }
        });
        areas.files().speak_with(kit.texts());
        till.open(kit.texts(), areas.files().home());
        till.load(load)?;
        kit.log(&notes);
        kit.log(&problems);
        kit.load(load)?;
        nodes::register(load, &settings)?;
        let packs = nodes::packs();
        packs.load(load)?;
        let new_chunks = fresh::register(load)?;
        let grounds = Grounds::load(&areas, kit.texts(), new_chunks)?;
        to_come.get_or_init(|| Arc::clone(&grounds));
        rights.untouched.look_at(Arc::clone(&grounds));
        let orders = Orders::default();
        let works = Works::new(
            areas.clone(),
            Arc::clone(&grounds),
            Arc::clone(kit.texts()),
            (temp, shelf),
            orders.clone(),
        );
        areas.follow_with(works.clone());
        archive.get_or_init(|| Archive::new(works.clone(), Arc::clone(&grounds)));
        let this = Self {
            kit,
            rights,
            areas,
            works,
            grounds,
            memory: handler::Memory::new(),
            borders,
            visits,
            players,
            packs,
            server,
            orders,
            followed: Arc::default(),
        };
        link.get_or_init(|| foreign::Link::of(&this));
        Ok(this)
    }

    fn enable(&self, ctx: &Ctx<'_>) -> Result<()> {
        self.rights.kept.enable()?;
        self.players.enable()?;
        self.packs.look_at_all();
        self.borders.enable()?;
        // Before the plots are read, or the console would call these flags unknown.
        self.server.flags.look(ctx);
        self.areas.enable()?;
        self.areas.files().tell_missing(&GRANT);
        self.server.till.enable(&self.server)?;
        self.areas.files().take_import(&self.players);
        movement::enable(&self.visits)?;
        self.grounds.load_worlds();
        self.works.arrivals_from_before();
        self.works.look();
        self.works.compare_ground();
        self.works.look_at_arrivals();
        Ok(())
    }

    fn disable(&self, ctx: &Ctx<'_>) -> Result<()> {
        movement::disable(&self.visits, ctx);
        self.works.stop();
        self.areas.files().disable(ctx);
        self.orders.finish(ctx);
        self.packs.finish();
        self.players.finish();
        Ok(())
    }
}

/// Tells the works when the server stops, for a WASM plugin can also be stopped alone. The native build
/// cannot.
fn hear_of_the_stop(load: &mut Load<SoulPlots, Concurrent>) -> Result<()> {
    if target::by_target(true, false) {
        return Ok(());
    }
    load.on::<event::PluginDisable>()
        .handle(|plugin, _, event| {
            // The layer all WASM plugins run in stays on as long as the server runs.
            if event.plugin() == "wasm" {
                plugin.works.server_stops();
            }
            Ok(())
        })?;
    Ok(())
}

/// The commands, tied to the plots and the server.
fn commands(
    areas: &Areas,
    server: &Arc<Around>,
    travel: &Arc<OnceLock<Travel>>,
    archive: &Arc<OnceLock<Archive>>,
) -> Kit<soulplots_commands::SoulPlots> {
    let areas = areas.clone();
    let server: Arc<dyn Server> = server.clone();
    let files = areas.files().clone();
    let (travel, archive) = (Arc::clone(travel), Arc::clone(archive));
    Kit::with(
        "soulplots",
        COMMANDS,
        move |sender| {
            Seen::new(
                files.plots(),
                files.settings(),
                Arc::clone(&server),
                Changer::Sender(sender),
            )
        },
        move |effect, ask| match effect {
            Effect::Travel { lines, trips } => {
                // Beside the tick a trip may end before this returns, and its line comes last.
                ask.later().send(lines);
                if let Some(travel) = travel.get() {
                    for trip in trips {
                        travel.go(trip);
                    }
                }
                Ok(Vec::new())
            }
            Effect::Tell { lines, others } => {
                if let Some(travel) = travel.get() {
                    for (player, line) in others {
                        travel.texts.send(Sender::Player(player), vec![line]);
                    }
                }
                Ok(lines)
            }
            Effect::Point {
                who,
                world,
                at: [x, z],
                line,
            } => {
                let to = Location {
                    world: WorldHandle {
                        index: world.index,
                        generation: world.generation,
                    },
                    pos: Vec3 { x, y: 64.0, z },
                    yaw: 0.0,
                    pitch: 0.0,
                };
                Player::new(Uuid::from_u128(who)).set_compass_target(&to)?;
                Ok(vec![line])
            }
            Effect::Biome { world, at, answer } => {
                around::tell_biome(&world, at, answer, ask.later())?;
                Ok(Vec::new())
            }
            Effect::Beings { spot, answer } => {
                let Some(travel) = travel.get() else {
                    return Ok(answer(None));
                };
                let known = (areas.get(), Arc::clone(&travel.kept.catalog()));
                around::tell_beings(known, spot, answer, ask.later())?;
                Ok(Vec::new())
            }
            Effect::Measure { spots, answer } => {
                let reply = ask.later();
                let Some(works) = areas.works() else {
                    return Ok(answer(Vec::new()));
                };
                works.measure_all(spots, move |values| reply.send(answer(values)));
                Ok(Vec::new())
            }
            Effect::Export(exports) => {
                if let Some(archive) = archive.get() {
                    archive.add(exports.files, exports.answer, ask.later())?;
                }
                Ok(exports.lines)
            }
            Effect::Menu { title, buttons } => {
                if let Some(travel) = travel.get()
                    && let Sender::Player(player) = ask.sender()
                {
                    menu::open(travel, player, &title, buttons)?;
                }
                Ok(Vec::new())
            }
        },
    )
}
