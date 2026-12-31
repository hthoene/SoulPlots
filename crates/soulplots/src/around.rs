//! The server as the commands see it.

use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock, PoisonError};

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit::pos::BlockPos;
use soulkit::selection::Selection;
use soulkit_protect::catalog::Catalog;
use soulkit_server::api::Extensions;
use soulkit_server::sdk::{
    self, Ctx, Key, OfflinePlayer, Owner, Player, PlayerView, Uuid, Vec3, World, WorldHandle,
    scheduler, services,
};
use soulkit_server::target::plugins_folder;
use soulkit_server::{PlayerData, Reply, by_target, grants, worlds};
use soulplots_api::NewFlags;
use soulplots_commands::access::Spot;
use soulplots_commands::{
    Bank, BeingsAnswer, BiomeAnswer, Change, Changer, Draft, Edit, InRegions, LoadedWorld, Renewed,
    Running, Saved, Schematics, Server, Stand, Trimming,
};
use soulplots_core::backup::Backup;
use soulplots_core::blank::Levels;
use soulplots_core::expiry::Found;
use soulplots_core::flag::StateTable;
use soulplots_core::grid::{Plan, PlotId};
use soulplots_core::profile::Profile;
use soulplots_core::set::Place;
use soulplots_core::settings::{self, AreaSettings, Presets};
use soulplots_core::store::{Checked, Exchanged};
use soulplots_core::view::{AreaNo, Here, View, WorkNo, WorldKey};
use soulplots_core::work::Tables;

use crate::areas::Areas;
use crate::bank::Till;
use crate::borders::Borders;
use crate::expiry::Expiry;
use crate::generator::{self, Grounds};
use crate::handler::caps;
use crate::library::Library;
use crate::rights::{Rights, key};
use crate::works::Works;
use crate::{files, nature, nodes, regions};

/// As WASM a plugin does one thing at a time: while it waits, the world cannot answer it.
const CAN_WAIT: bool = by_target(true, false);
/// The plugin for selections, with its placeholder.
const SELECTION: (&str, &str) = ("souledit", "selection");
/// What the names of music discs begin with.
const DISCS: &str = "minecraft:music_disc_";
const VANILLA: &str = "minecraft:";
const OVERWORLD: &str = "minecraft:overworld";

/// Everything commands ask for.
#[derive(Clone)]
pub struct Around {
    pub areas: Areas,
    pub players: PlayerData<Profile>,
    pub till: Arc<Till>,
    pub borders: Borders,
    pub rights: Rights,
    pub expiry: Expiry,
    /// Known once the plugin is loaded, before the first command.
    pub grounds: Arc<OnceLock<Arc<Grounds>>>,
    pub library: Library,
    /// The plugins that add flags.
    pub flags: Extensions<NewFlags>,
    /// Whether operators have all permissions by themselves.
    pub op_permissions: bool,
}

impl fmt::Debug for Around {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Around")
            .field("areas", &self.areas)
            .finish_non_exhaustive()
    }
}

impl Server for Around {
    fn change(&self, by: &Changer, edit: Edit<'_>) -> Result<(), Message> {
        self.areas.change_by(by, edit)
    }

    fn newest(&self) -> Arc<View> {
        self.areas.get()
    }

    fn saved(&self, then: Saved) {
        self.areas.files().saved(then);
    }

    fn save(&self) -> bool {
        self.areas.files().save_now()
    }

    fn world(&self, id: &str) -> Option<WorldKey> {
        worlds::find(id).map(|world| key(world.0))
    }

    fn position(&self, player: u128) -> Option<(WorldKey, BlockPos)> {
        let at = Player::new(Uuid::from_u128(player)).position().ok()?;
        Some((key(at.world), worlds::block(at.pos)))
    }

    fn stand(&self, player: u128) -> Option<Stand> {
        let place = Player::new(Uuid::from_u128(player)).position().ok()?;
        let Vec3 { x, y, z } = place.pos;
        Some(Stand {
            world: key(place.world),
            at: [x, y, z],
            yaw: place.yaw,
            pitch: place.pitch,
        })
    }

    fn is_hidden(&self, player: u128) -> bool {
        let hidden = PlayerView::hidden_by_default();
        hidden.is_ok_and(|hidden| hidden.iter().any(|one| one.to_u128() == player))
    }

    fn knows_name(&self, name: &str) -> bool {
        OfflinePlayer::find(name).is_ok()
    }

    fn profile(&self, player: u128) -> Option<Arc<Profile>> {
        self.players.get(player)
    }

    fn change_profile(&self, player: u128, change: Change<'_>) -> bool {
        let is_changed = self.players.change(player, change).is_some();
        self.areas.look_at(player);
        is_changed
    }

    fn any_profile(&self, player: u128) -> Option<Arc<Profile>> {
        let profile = self.players.get_any(player);
        profile.inspect_err(|e| sdk::error!("{e}")).ok()
    }

    fn change_any_profile(&self, player: u128, change: Change<'_>) -> bool {
        let changed = self.players.change_any(player, change);
        changed.inspect_err(|e| sdk::error!("{e}")).is_ok()
    }

    fn bank(&self) -> Option<&dyn Bank> {
        self.till.bank()
    }

    fn border(&self, world: WorldKey) -> Option<Plan> {
        self.borders.get(world)
    }

    fn last_seen(&self, player: u128) -> Option<i64> {
        let times = OfflinePlayer::of(Uuid::from_u128(player)).play_times();
        let seen = times.ok().flatten()?.last_seen;
        (seen > 0).then_some(seen)
    }

    fn may(&self, player: u128, node: &str) -> bool {
        nodes::may(player, node)
    }

    fn is_denied(&self, player: u128, node: &str) -> bool {
        nodes::is_denied(player, node)
    }

    fn know(&self, node: &str) {
        if !self.op_permissions {
            nodes::know(node);
        }
    }

    fn states(&self) -> Option<Arc<StateTable>> {
        self.areas.files().states()
    }

    fn tables(&self) -> Option<Tables> {
        self.areas.files().known_tables()
    }

    fn read_tables(&self) -> Option<Tables> {
        let tables = self.areas.files().tables();
        let tables = tables.inspect_err(|e| sdk::error!("{e}"));
        tables.ok()
    }

    fn lost_blocks(&self, spot: Spot) -> Option<u64> {
        self.areas.works()?.lost_blocks(spot)
    }

    fn levels(&self, area: AreaNo) -> Option<Levels> {
        let view = self.areas.get();
        self.areas.works()?.levels(view.area(area)?)
    }

    fn backups(&self, area: &str, id: PlotId) -> Result<Vec<Backup>, String> {
        let works = self.areas.works();
        let all = works.map(|works| works.backups().list(area, id));
        let all = all.unwrap_or_else(|| Ok(Vec::new()));
        all.map_err(|error| error.to_string())
    }

    fn schematics(&self) -> &dyn Schematics {
        &self.library
    }

    fn regions(&self, area: AreaNo, to: Sender, then: InRegions) -> Result<Vec<Message>, Message> {
        let known =
            |regions: sdk::Result<Vec<Plan>>| regions.inspect_err(|e| sdk::error!("{e}")).ok();
        let Some(world) = self.areas.get().world_of(area) else {
            return then(None).map(|line| vec![line]);
        };
        let world = WorldHandle {
            index: world.index,
            generation: world.generation,
        };
        if CAN_WAIT {
            return then(known(regions::of(world))).map(|line| vec![line]);
        }
        let works = self.areas.works();
        let works = works.ok_or_else(|| Message::new("access.closed"))?;
        let works = works.clone();
        let tell = move |regions| {
            let line = then(known(regions));
            let texts = works.texts();
            texts.send(to, vec![line.unwrap_or_else(|why| why.tone(Tone::Error))]);
        };
        let asked = regions::look(world, tell);
        asked.map_err(|error| Message::text(error.to_string()))?;
        Ok(Vec::new())
    }

    fn trim(&self, area: AreaNo, renews: bool, by: Option<u128>) -> Result<usize, Message> {
        let works = self.areas.works();
        let works = works.ok_or_else(|| Message::new("access.closed"))?;
        works.trim(area, renews, by)
    }

    fn take_over(&self, area: AreaNo) -> Result<(), Message> {
        let view = self.areas.get();
        let area = view.area(area);
        let (grounds, area) = self
            .grounds
            .get()
            .zip(area)
            .ok_or_else(|| Message::new("access.closed"))?;
        grounds.take_over(&area.name)
    }

    fn trimming(&self) -> Option<Trimming> {
        self.areas.works()?.trims().get()
    }

    fn is_running(&self, work: WorkNo) -> bool {
        let works = self.areas.works();
        works.is_some_and(|works| works.is_running(work))
    }

    fn has_item(&self, name: &str) -> bool {
        let name = if name.contains(':') {
            name.to_owned()
        } else {
            format!("minecraft:{name}")
        };
        let items = sdk::registry_entries("minecraft:item");
        items.is_ok_and(|items| items.contains(&name))
    }

    fn discs(&self) -> Vec<String> {
        let items = sdk::registry_entries("minecraft:item").unwrap_or_default();
        let discs = items.iter().filter(|item| item.starts_with(DISCS));
        discs
            .filter_map(|disc| disc.strip_prefix(VANILLA))
            .map(str::to_owned)
            .collect()
    }

    fn presets(&self) -> Arc<Presets> {
        self.areas.files().presets()
    }

    fn areas(&self) -> Arc<settings::Areas> {
        self.areas.files().areas()
    }

    fn loaded_world(&self, name: &str) -> Option<LoadedWorld> {
        let world = World::find(name).ok()?;
        let key = key(world.0);
        let mut heights = [0; 2];
        let read = world.info(|info| {
            heights = [info.min_y, info.min_y + info.height.cast_signed() - 1];
        });
        read.ok()?;
        // A world has several names; its areas have to agree on one.
        let view = self.areas.get();
        let areas = view.world(key).unwrap_or_default();
        let known = areas.first().and_then(|area| view.area(*area));
        let name = if let Some(area) = known {
            area.world.to_string()
        } else {
            let own = worlds::name(world)?;
            if own.id == OVERWORLD {
                own.folder
            } else {
                own.id.strip_prefix(VANILLA).unwrap_or(&own.id).to_owned()
            }
        };
        Some(LoadedWorld { key, name, heights })
    }

    fn makes_chunks(&self) -> bool {
        generator::MAKES_CHUNKS
    }

    fn is_repeated(&self, area: &str) -> bool {
        self.grounds.get().is_some_and(|it| it.is_repeated(area))
    }

    fn has_landscape(&self, world: WorldKey) -> bool {
        nature::is_known(WorldHandle {
            index: world.index,
            generation: world.generation,
        })
    }

    fn add_area(&self, name: &str, settings: &AreaSettings) -> Result<(), Message> {
        let grounds = self.grounds.get();
        let grounds = grounds.ok_or_else(|| Message::new("access.closed"))?;
        grounds.add(name, settings)
    }

    fn draft(&self, player: u128, change: &mut dyn FnMut(&mut Draft)) -> bool {
        let Some(online) = self.rights.kept.players.get(player) else {
            return false;
        };
        let draft = &online.own.draft;
        change(&mut draft.lock().unwrap_or_else(PoisonError::into_inner));
        true
    }

    fn selection(&self, player: u128) -> Option<Selection> {
        let (plugin, what) = SELECTION;
        let answer = services::placeholder(plugin, what, Some(Uuid::from_u128(player)));
        answer.ok().flatten()?.parse().ok()
    }

    fn due(&self) -> Option<Arc<Found>> {
        Some(Arc::clone(&self.expiry.expired()?.found))
    }

    fn running(&self) -> Running {
        Running {
            works: self.areas.works().map(Works::phases).unwrap_or_default(),
            troubles: self.areas.works().map(Works::troubles).unwrap_or_default(),
            handlers: self.areas.awake(),
            is_saved: self.areas.files().is_saved(),
        }
    }

    fn toggle_unsafe(&self, player: u128) -> bool {
        let online = self.rights.kept.players.get(player);
        online.is_some_and(|online| !online.own.is_unsafe.fetch_xor(true, Ordering::Relaxed))
    }

    fn export(&self) -> io::Result<String> {
        self.areas.files().export()
    }

    fn back_up(&self) -> io::Result<String> {
        self.areas.files().back_up()
    }

    fn check(&self) -> io::Result<Checked> {
        self.areas.files().check()
    }

    fn take_back(&self, area: AreaNo) -> io::Result<Vec<Exchanged>> {
        self.areas.take_back(area)
    }

    fn now_ms(&self) -> i64 {
        files::now_ms()
    }

    fn folder(&self) -> PathBuf {
        self.areas.files().folder("")
    }

    fn plugins(&self) -> Option<PathBuf> {
        plugins_folder(&self.folder())
    }

    fn may_read(&self, folder: &str) -> bool {
        grants::has(&format!("files.read.{folder}"))
    }

    fn write_report(&self, lines: &[Message]) -> Result<String, Message> {
        self.areas.files().write_report(lines)
    }

    fn reload(&self) -> Renewed {
        let renewed = self.areas.reload();
        if renewed.problems.is_empty() {
            // The operator may let other plugins in now.
            self.flags.look_soon();
            // What was open waited for the plots if their file was damaged.
            let server = self.clone();
            if let Err(e) = scheduler::run_async(move || server.till.decide(&server)) {
                sdk::error!("the payments that were open wait for the next start: {e}");
            }
        }
        renewed
    }
}

/// Counts the beings in the loaded chunks of a plot and answers with that.
pub fn tell_beings(
    (view, catalog): (Arc<View>, Arc<Catalog>),
    spot: Spot,
    answer: BeingsAnswer,
    reply: Reply,
) -> sdk::Result<()> {
    let place = view.area(spot.area).and_then(|area| {
        let here = Here {
            area: spot.area,
            place: Place::Plot(area.plots.at(spot.id)?),
        };
        let min = area.plots.grid().whole_cell(spot.id).min;
        let world = World::find(&area.world).ok()?;
        Some((
            world.0,
            here,
            worlds::sdk_block(BlockPos::new(min[0], 0, min[1])),
        ))
    });
    let Some((world, here, at)) = place else {
        reply.send(answer(None));
        return Ok(());
    };
    scheduler::run_on(Owner::of_block(world, at), 0, move |ctx| {
        let beings = caps::count(&catalog, &view, ctx, (world, here), Uuid::NIL);
        reply.send(answer(Some(beings.0)));
        Ok(())
    })?;
    Ok(())
}

/// The biome of a block, in a tick of its place; `None` if the chunk is not loaded.
pub fn biome(ctx: &Ctx<'_>, world: WorldHandle, at: sdk::BlockPos) -> Option<String> {
    let world = ctx.world(world);
    let is_loaded = world.is_chunk_loaded(at.x >> 4, at.z >> 4).unwrap_or(false);
    let biome = is_loaded.then(|| world.biome(at).and_then(Key::name));
    biome.and_then(Result::ok)
}

/// Answers with the biome of a block, if its chunk is loaded anyway.
pub fn tell_biome(world: &str, at: BlockPos, answer: BiomeAnswer, reply: Reply) -> sdk::Result<()> {
    let Ok(world) = World::find(world) else {
        reply.send(answer(None));
        return Ok(());
    };
    let at = worlds::sdk_block(at);
    scheduler::run_on(Owner::of_block(world.0, at), 0, move |ctx| {
        reply.send(answer(biome(ctx, world.0, at)));
        Ok(())
    })?;
    Ok(())
}
