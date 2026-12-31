//! A small server for the tests of the commands: one world with plots, and Anna who types.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use souledit_core::common::biome::BiomeTable;
use souledit_core::common::state::{DataVersion, Fact, StateId, StateInfo, StateTableBuilder};
use soulkit::command::caller::Sender;
use soulkit::config::Section as _;
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulkit::selection::Selection;
use soulkit::testing::{English, Somebody, folder, type_line};
use soulplots_core::analysis::Values;
use soulplots_core::backup::Backup;
use soulplots_core::blank::Levels;
use soulplots_core::expiry::{self, Due, Reason};
use soulplots_core::flag::{Foreign, StateTable};
use soulplots_core::grid::{Grid, Plan, PlotId};
use soulplots_core::money::{Price, Prices};
use soulplots_core::plot::{Plot, Role};
use soulplots_core::profile::Profile;
use soulplots_core::schematic::Name;
use soulplots_core::set::Plots;
use soulplots_core::settings::{AreaSettings, Areas, Presets, Settings};
use soulplots_core::store::{Checked, Exchanged};
use soulplots_core::view::{Area, AreaNo, Rules, Terrain, View, WorkNo, WorldKey};
use soulplots_core::work::{Order, Tables};

use crate::access::Spot;
use crate::arrive::Trip;
use crate::pay::Payment;
use crate::seen::Trouble;
use crate::{
    Bank, COMMANDS, Change, Changer, Draft, Edit, Effect, Export, Found, InRegions, LoadedWorld,
    Renewed, Running, Saved, Schematics, Seen, Server, SoulPlots, Stand, Trimming, Unpaid,
};

/// Who types.
pub const ANNA: u128 = 1;
/// Is in the game, too.
pub const BEN: u128 = 2;
/// Is not in the game.
pub const CLEO: u128 = 3;

const WORLD: WorldKey = WorldKey {
    index: 0,
    generation: 1,
};
/// Permissions with a number behind them.
const NUMBERED: [&str; 6] = ["plot", "merge", "trust", "add", "deny", "cluster"];
/// What only admins have.
const ADMIN: [&str; 55] = [
    crate::packs::BASIC,
    crate::packs::FLAGS,
    crate::packs::INBOX,
    "soulplots.admin.components.other",
    "soulplots.admin.music.other",
    "soulplots.admin",
    "soulplots.confirm.bypass",
    "soulplots.admin.command.clear",
    "soulplots.admin.command.delete",
    "soulplots.admin.command.set",
    "soulplots.admin.command.setbiome",
    "soulplots.admin.command.setowner",
    "soulplots.admin.command.copy",
    "soulplots.admin.command.move",
    "soulplots.admin.command.swap",
    "soulplots.admin.backup.other",
    "soulplots.admin.command.schematic",
    "soulplots.admin.command.schematic.save",
    "soulplots.admin.command.schematic.paste",
    "soulplots.admin.command.download",
    "soulplots.admin.command.merge",
    "soulplots.admin.command.merge.other.offline",
    "soulplots.admin.command.unlink",
    "soulplots.admin.unsafe",
    "soulplots.admin.command.trust",
    "soulplots.admin.command.add",
    "soulplots.admin.command.deny",
    "soulplots.admin.command.remove",
    "soulplots.admin.command.kick",
    "soulplots.admin.entry.denied",
    "soulplots.admin.visit.untrusted",
    "soulplots.set.flag.other",
    "soulplots.admin.economy.bypass",
    "soulplots.admin.alias.set",
    "soulplots.admin.alias.remove",
    "soulplots.admin.command.done",
    "soulplots.admin.command.continue",
    "soulplots.admin.command.sethome",
    "soulplots.admin.command.rate",
    "soulplots.admin.command.chat",
    "soulplots.admin.command.autoclear",
    "soulplots.admin.inbox.other",
    "soulplots.admin.caps.other",
    "soulplots.grant.add",
    "soulplots.worldedit.bypass",
    "soulplots.cluster.create.other",
    "soulplots.cluster.delete.other",
    "soulplots.cluster.resize.other",
    "soulplots.cluster.resize.expand",
    "soulplots.cluster.resize.shrink",
    "soulplots.cluster.invite.other",
    "soulplots.cluster.kick.other",
    "soulplots.cluster.helpers.other",
    "soulplots.cluster.tp.other",
    "soulplots.cluster.sethome.other",
];

/// The texts as players see them.
pub fn english() -> English {
    English::read(
        "soulplots",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"),
    )
}

/// The world `world` with plots of 10 blocks and roads of 4. Copies are the same server.
#[derive(Clone)]
pub struct Town(Arc<Mutex<State>>);

#[allow(
    clippy::struct_excessive_bools,
    reason = "they have nothing to do with each other"
)]
struct State {
    view: View,
    settings: Settings,
    at: BTreeMap<u128, BlockPos>,
    /// Has all permissions besides Anna.
    admin: Option<u128>,
    /// What the server says about others: who has which permission.
    permitted: Vec<(u128, String)>,
    /// What somebody has denied on purpose.
    denied: Vec<(u128, String)>,
    /// It crashes with the next change.
    is_stopping: bool,
    /// No area has needed the blocks of the server yet.
    lacks_blocks: bool,
    profiles: BTreeMap<u128, Profile>,
    /// What everybody has; `None` if nobody knows about money.
    purses: Option<BTreeMap<u128, f64>>,
    /// The payments written down, by number.
    payments: Vec<Noted>,
    border: Option<Plan>,
    hidden: Option<u128>,
    /// What comes of reading the files again.
    renewed: Renewed,
    /// Where its files are.
    folder: PathBuf,
    areas: Areas,
    drafts: BTreeMap<u128, Draft>,
    selection: Option<Selection>,
    presets: Presets,
    /// Cannot make worlds of plots.
    is_wasm: bool,
    /// What has expired; `None` if nothing can.
    found: Option<expiry::Found>,
    /// The works that have failed.
    troubles: Vec<Trouble>,
    checked: Checked,
    exchanged: Vec<Exchanged>,
    is_unsafe: bool,
    /// Those of every plot.
    backups: Vec<Backup>,
    schematics: Vec<Found>,
    /// The last one that was written.
    report: Vec<Message>,
    /// The worlds whose chunks are removed, and whether free ground is made anew. `None` if the server is
    /// too old for that.
    trims: Option<Vec<(AreaNo, bool)>>,
    trimming: Option<Trimming>,
    /// The areas whose worlds got the generator of the plugin.
    taken: Vec<AreaNo>,
}

impl Town {
    /// Anna stands on 1;1, Ben on the road. Nobody owns anything.
    pub fn new() -> Self {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let mut view = View::default();
        let plots = Plots::new(Grid::new(10, 4, None).unwrap());
        view.insert(Area::new("world", "world", plots)).unwrap();
        view.load(WORLD, "world");
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let folder = folder(&format!("town-{number}"));
        let town = Self(Arc::new(Mutex::new(State {
            areas: Areas::read(&folder, &AreaSettings::default(), &[]),
            folder,
            drafts: BTreeMap::new(),
            selection: None,
            presets: Presets::default(),
            is_wasm: false,
            view,
            settings: Settings::default(),
            at: BTreeMap::from([(BEN, BlockPos::new(0, 64, 0))]),
            admin: None,
            permitted: Vec::new(),
            denied: Vec::new(),
            is_stopping: false,
            lacks_blocks: false,
            profiles: BTreeMap::new(),
            purses: None,
            payments: Vec::new(),
            border: None,
            hidden: None,
            renewed: Renewed::default(),
            found: None,
            troubles: Vec::new(),
            exchanged: Vec::new(),
            checked: Checked {
                plots: 5,
                copies: 2,
                ..Checked::default()
            },
            is_unsafe: false,
            backups: Vec::new(),
            schematics: Vec::new(),
            report: Vec::new(),
            trims: Some(Vec::new()),
            trimming: None,
            taken: Vec::new(),
        })));
        town.stand(ANNA, 1, 1);
        town
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }

    pub fn area(&self) -> AreaNo {
        self.state().view.find("world").unwrap().0
    }

    /// Puts a player into the middle of a plot.
    pub fn stand(&self, player: u128, x: i32, z: i32) {
        let grid = Grid::new(10, 4, None).unwrap();
        let [x, z] = grid.middle(PlotId::new(x, z));
        self.state().at.insert(player, BlockPos::new(x, 64, z));
    }

    /// Gives somebody a plot. Those given earlier are older.
    pub fn plot(&self, x: i32, z: i32, owner: u128) {
        self.edit(|area| {
            let age = i64::try_from(area.plots.len()).unwrap();
            let plot = Plot::new(PlotId::new(x, z), owner, age);
            area.plots.insert(plot).unwrap();
        });
    }

    /// Changes a plot that has an owner.
    pub fn change(&self, x: i32, z: i32, change: impl FnOnce(&mut Plot)) {
        self.edit(|area| {
            let number = area.plots.at(PlotId::new(x, z)).unwrap();
            area.plots.change(number, change).unwrap();
        });
    }

    pub fn edit(&self, change: impl FnOnce(&mut Area)) {
        self.change_in(self.area(), change);
    }

    /// Nothing is in the world any more, and its area has another one.
    pub fn clear_world(&self) {
        self.edit(|area| area.world = "elsewhere".into());
        self.state().view.load(WORLD, "world");
    }

    /// The same for any area.
    pub fn change_in(&self, area: AreaNo, change: impl FnOnce(&mut Area)) {
        change(self.state().view.area_mut(area).unwrap());
    }

    pub fn rules(&self, change: impl FnOnce(&mut Rules)) {
        self.edit(|area| change(Arc::make_mut(&mut area.rules)));
    }

    pub fn settings(&self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.state().settings);
    }

    /// Everybody has so much money, and a plot costs 100 for each the player has already, joining
    /// 30, and giving one up brings 40.
    pub fn pays(&self, each: f64) {
        self.settings(|settings| settings.enabled_components.economy = true);
        self.rules(|rules| {
            rules.prices = Some(Arc::new(Prices {
                claim: Price::parse("100 * {plots}").unwrap(),
                merge: Price::fixed(30.0),
                sell: Price::fixed(40.0),
            }));
        });
        self.state().purses = Some([ANNA, BEN, CLEO].map(|player| (player, each)).into());
    }

    /// Nobody knows about money any more.
    pub fn close_bank(&self) {
        self.state().purses = None;
    }

    /// What a player has.
    pub fn purse(&self, player: u128) -> f64 {
        self.state().purses.as_ref().unwrap()[&player]
    }

    /// What was paid with which command, each payment being over.
    pub fn payments(&self) -> Vec<(String, f64)> {
        let state = self.state();
        assert!(state.payments.iter().all(|one| one.is_over));
        assert!(state.view.paid().is_empty());
        let command = |what: &str| what.split(' ').nth(1).unwrap().to_owned();
        let payments = state.payments.iter().map(|one| &one.payment);
        payments
            .map(|payment| (command(&payment.what), payment.amount))
            .collect()
    }

    /// Lets the world end this many blocks from its middle.
    pub fn border(&self, blocks: i32) {
        self.state().border = Some(Plan {
            min: [-blocks; 2],
            max: [blocks - 1; 2],
        });
    }

    /// Anna has selected this with SoulEdit.
    pub fn select(&self, selection: &str) {
        self.state().selection = Some(selection.parse().unwrap());
    }

    /// What `components.toml` says.
    pub fn offer(&self, presets: &str) {
        let (presets, problems) = Presets::parse("", presets);
        assert_eq!(problems, []);
        self.state().presets = presets;
    }

    /// It has the WASM build.
    pub fn without_chunks(&self) {
        self.state().is_wasm = true;
    }

    /// What `worlds.toml` says.
    pub fn written(&self) -> String {
        let file = self.state().folder.join("worlds.toml");
        std::fs::read_to_string(file).unwrap_or_default()
    }

    /// Another plugin has these flags.
    pub fn describe(&self, flags: impl IntoIterator<Item = Foreign>) {
        let refused = self.state().view.foreign_mut().add("shop", flags);
        assert_eq!(refused, []);
    }

    /// Moves a player.
    pub fn put(&self, player: u128, x: i32, z: i32) {
        self.state().at.insert(player, BlockPos::new(x, 64, z));
    }

    pub fn hide(&self, player: u128) {
        self.state().hidden = Some(player);
    }

    pub fn make_admin(&self, player: u128) {
        self.state().admin = Some(player);
    }

    /// Gives a player a permission of which only the server knows.
    pub fn permit(&self, player: u128, node: &str) {
        self.state().permitted.push((player, node.to_owned()));
    }

    /// Exactly these permissions are denied to a player on purpose.
    pub fn deny(&self, player: u128, nodes: &[&str]) {
        let denied = nodes.iter().map(|node| (player, (*node).to_owned()));
        self.state().denied = denied.collect();
    }

    /// The blocks of the server are not read until somebody waits for them.
    pub fn forget_blocks(&self) {
        self.state().lacks_blocks = true;
    }

    /// Whether the server stops right before the next change.
    pub fn stops(&self, is_stopping: bool) {
        self.state().is_stopping = is_stopping;
    }

    /// The amounts of the payments that are not over.
    pub fn open_payments(&self) -> Vec<f64> {
        let state = self.state();
        let open = state.payments.iter().filter(|one| !one.is_over);
        open.map(|one| one.payment.amount).collect()
    }

    pub fn renews(&self, renewed: Renewed) {
        self.state().renewed = renewed;
    }

    /// These plots have expired, and of two more nobody knows.
    pub fn finds(&self, plots: &[(i32, i32)]) {
        let area = self.area();
        let due = plots.iter().map(|&(x, z)| Due {
            area,
            id: PlotId::new(x, z),
            reason: Reason::Away,
            asks: true,
        });
        let due = due.collect();
        self.state().found = Some(expiry::Found {
            due,
            unsure: 2,
            unmeasured: Vec::new(),
        });
    }

    /// The first work has failed.
    pub fn fails(&self, tries: u32, why: &str, seconds: u64) {
        let view = self.view();
        let (_, work) = view.works().iter().next().unwrap();
        self.state().troubles = vec![Trouble {
            work: Arc::clone(work),
            tries,
            why: why.to_owned(),
            next: Duration::from_secs(seconds),
        }];
    }

    pub fn takes_back(&self, exchanged: Vec<Exchanged>) {
        self.state().exchanged = exchanged;
    }

    pub fn checks(&self, checked: Checked) {
        self.state().checked = checked;
    }

    /// From now on each plot has these.
    pub fn backups(&self, backups: Vec<Backup>) {
        self.state().backups = backups;
    }

    /// These files lie in the folder.
    pub fn schematics(&self, schematics: Vec<Found>) {
        self.state().schematics = schematics;
    }

    /// The plugin has this folder.
    pub fn lies_in(&self, folder: &Path) {
        let mut state = self.state();
        state.areas = Areas::read(folder, &AreaSettings::default(), &[]);
        state.folder = folder.to_path_buf();
    }

    /// How many lines the last report had.
    pub fn report(&self) -> usize {
        self.state().report.len()
    }

    /// The server cannot remove chunks yet.
    pub fn cannot_trim(&self) {
        self.state().trims = None;
    }

    /// Which worlds have lost chunks, and whether free ground was made anew.
    pub fn trims(&self) -> Vec<(AreaNo, bool)> {
        self.state()
            .trims
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    pub fn taken(&self) -> Vec<AreaNo> {
        self.state().taken.clone()
    }

    pub fn is_trimming(&self, done: usize, all: usize) {
        let area = "world".into();
        self.state().trimming = Some(Trimming { area, done, all });
    }

    /// The state as it is.
    pub fn view(&self) -> View {
        self.state().view.clone()
    }

    /// What is to be done on the ground, the oldest first, and ends it.
    pub fn done(&self) -> Vec<Order> {
        let mut state = self.state();
        let works: Vec<_> = state
            .view
            .works()
            .iter()
            .map(|(number, _)| number)
            .collect();
        let done = works.into_iter().filter_map(|work| {
            state.view.end_order(work, None);
            state.view.end_work(work)
        });
        done.map(|work| work.order.clone()).collect()
    }

    /// Ends one work, with the order behind it if there is one.
    pub fn end(&self, work: WorkNo) {
        let view = &mut self.state().view;
        view.end_order(work, None);
        view.end_work(work).unwrap();
    }

    /// The plot with this id.
    pub fn show(&self, x: i32, z: i32) -> Option<Plot> {
        let view = self.view();
        let plots = &view.area(self.area())?.plots;
        plots.get(plots.at(PlotId::new(x, z))?).cloned()
    }

    /// Who stands in one of the lists of a plot by name.
    pub fn list(&self, x: i32, z: i32, role: Role) -> Vec<u128> {
        self.show(x, z).unwrap().members.list(role).collect()
    }

    /// Anna with all permissions.
    pub fn anna(&self) -> Somebody<SoulPlots> {
        let state = self.state();
        let mut anna = Somebody::player(Seen::new(
            Arc::new(state.view.clone()),
            Arc::new(state.settings.clone()),
            Arc::new(self.clone()),
            Changer::Sender(Sender::Player(ANNA)),
        ));
        if let Some((_, view)) = anna.body {
            anna.body = state.at.get(&ANNA).map(|at| (*at, view));
        }
        anna
    }

    /// Ben with all permissions besides those over other people's plots, where Anna stands.
    pub fn ben(&self) -> Somebody<SoulPlots> {
        let mut ben = self.ordinary(0);
        ben.sender = Sender::Player(BEN);
        ben
    }

    /// Where a player stands.
    pub fn at(&self, player: u128) -> BlockPos {
        self.state().at[&player]
    }

    /// Anna as an ordinary player, who can have so many plots and entries in each list.
    pub fn ordinary(&self, number: usize) -> Somebody<SoulPlots> {
        let mut anna = self.anna();
        for node in ADMIN {
            anna = anna.without(node);
        }
        for node in NUMBERED {
            anna = anna.without(&format!("soulplots.{node}.*"));
            for number in number + 1..=127 {
                anna = anna.without(&format!("soulplots.{node}.{number}"));
            }
        }
        anna
    }

    pub fn console(&self) -> Somebody<SoulPlots> {
        let own = self.anna().own;
        Somebody::console(own)
    }
}

impl Server for Town {
    fn change(&self, _: &Changer, edit: Edit<'_>) -> Result<(), Message> {
        let is_stopping = self.state().is_stopping;
        assert!(!is_stopping, "the server stops");
        let mut state = self.state();
        let mut next = state.view.clone();
        edit(&mut next)?;
        state.view = next;
        Ok(())
    }

    fn newest(&self) -> Arc<View> {
        Arc::new(self.view())
    }

    fn saved(&self, then: Saved) {
        then(&Arc::new(self.view()));
    }

    fn save(&self) -> bool {
        true
    }

    fn world(&self, id: &str) -> Option<WorldKey> {
        (id == "minecraft:overworld").then_some(WORLD)
    }

    fn position(&self, player: u128) -> Option<(WorldKey, BlockPos)> {
        Some((WORLD, *self.state().at.get(&player)?))
    }

    fn stand(&self, player: u128) -> Option<Stand> {
        let at = *self.state().at.get(&player)?;
        Some(Stand {
            world: WORLD,
            at: [
                f64::from(at.x) + 0.25,
                f64::from(at.y),
                f64::from(at.z) + 0.5,
            ],
            yaw: 90.0,
            pitch: 10.0,
        })
    }

    fn is_hidden(&self, player: u128) -> bool {
        self.state().hidden == Some(player)
    }

    fn knows_name(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case("Cleo")
    }

    fn profile(&self, player: u128) -> Option<Arc<Profile>> {
        (player != CLEO).then(|| self.any_profile(player))?
    }

    fn change_profile(&self, player: u128, change: Change<'_>) -> bool {
        player != CLEO && self.change_any_profile(player, change)
    }

    fn any_profile(&self, player: u128) -> Option<Arc<Profile>> {
        let profile = self.state().profiles.get(&player).cloned();
        Some(Arc::new(profile.unwrap_or_default()))
    }

    fn change_any_profile(&self, player: u128, change: Change<'_>) -> bool {
        change(self.state().profiles.entry(player).or_default());
        true
    }

    fn bank(&self) -> Option<&dyn Bank> {
        let has_one = self.state().purses.is_some();
        has_one.then_some(self)
    }

    fn border(&self, _: WorldKey) -> Option<Plan> {
        self.state().border
    }

    fn last_seen(&self, player: u128) -> Option<i64> {
        (player == CLEO).then_some(86_400_000)
    }

    fn may(&self, player: u128, node: &str) -> bool {
        let state = self.state();
        let mut permitted = state.permitted.iter();
        state.admin == Some(player) || permitted.any(|(who, own)| *who == player && own == node)
    }

    fn is_denied(&self, player: u128, node: &str) -> bool {
        let state = self.state();
        let mut denied = state.denied.iter();
        denied.any(|(who, own)| *who == player && own == node)
    }

    fn know(&self, _: &str) {}

    fn states(&self) -> Option<Arc<StateTable>> {
        if self.state().lacks_blocks {
            return None;
        }
        let mut builder = StateTableBuilder::new(DataVersion(1));
        let names = ["air", "stone", "dirt", "oak_sign"];
        // What the ground of an area consists of by itself.
        let ground = [
            "bedrock",
            "grass_block",
            "stone_slab",
            "sandstone_slab",
            "quartz_block",
            "oak_wall_sign",
        ];
        for (number, name) in (0..).zip(names.into_iter().chain(ground)) {
            let name = format!("minecraft:{name}");
            let id = StateId::new(number).unwrap();
            let info = StateInfo {
                text: name.clone(),
                facts: name
                    .ends_with("_sign")
                    .then_some(Fact::BlockEntity)
                    .into_iter()
                    .collect(),
                ..StateInfo::default()
            };
            builder.add_block(&name, id, id, [info]).unwrap();
        }
        builder.add_tag("minecraft:signs", ["oak_sign"]).unwrap();
        Some(Arc::new(builder.finish().unwrap()))
    }

    fn tables(&self) -> Option<Tables> {
        Some(Tables {
            states: self.states()?,
            biomes: Arc::new(BiomeTable::new([
                "minecraft:plains",
                "minecraft:desert",
                "minecraft:forest",
            ])),
            entity_types: Arc::new([]),
            placeable: Arc::default(),
        })
    }

    fn read_tables(&self) -> Option<Tables> {
        self.state().lacks_blocks = false;
        self.tables()
    }

    fn lost_blocks(&self, _: Spot) -> Option<u64> {
        Some(12)
    }

    fn levels(&self, _: AreaNo) -> Option<Levels> {
        None
    }

    fn backups(&self, _: &str, _: PlotId) -> Result<Vec<Backup>, String> {
        Ok(self.state().backups.clone())
    }

    fn schematics(&self) -> &dyn Schematics {
        self
    }

    fn regions(&self, _: AreaNo, _: Sender, then: InRegions) -> Result<Vec<Message>, Message> {
        let part = |x: i32| Plan {
            min: [x, 0],
            max: [x + 511, 511],
        };
        then(Some(vec![part(0), part(512)])).map(|line| vec![line])
    }

    fn trim(&self, area: AreaNo, renews: bool, _: Option<u128>) -> Result<usize, Message> {
        let mut state = self.state();
        let trims = state.trims.as_mut();
        let trims = trims.ok_or_else(|| Message::new("admin.trim.unsupported"))?;
        trims.push((area, renews));
        Ok(2)
    }

    fn take_over(&self, area: AreaNo) -> Result<(), Message> {
        self.state().taken.push(area);
        Ok(())
    }

    fn trimming(&self) -> Option<Trimming> {
        self.state().trimming.clone()
    }

    fn is_running(&self, _: WorkNo) -> bool {
        false
    }

    fn has_item(&self, name: &str) -> bool {
        name == "music_disc_cat"
    }

    fn discs(&self) -> Vec<String> {
        vec!["music_disc_cat".to_owned()]
    }

    fn presets(&self) -> Arc<Presets> {
        Arc::new(self.state().presets.clone())
    }

    fn areas(&self) -> Arc<Areas> {
        Arc::new(self.state().areas.clone())
    }

    fn loaded_world(&self, name: &str) -> Option<LoadedWorld> {
        let names = ["world", "minecraft:overworld"];
        names.contains(&name).then(|| LoadedWorld {
            key: WORLD,
            name: "world".to_owned(),
            heights: [-64, 319],
        })
    }

    fn makes_chunks(&self) -> bool {
        !self.state().is_wasm
    }

    fn is_repeated(&self, _: &str) -> bool {
        self.state().is_wasm
    }

    fn has_landscape(&self, _: WorldKey) -> bool {
        !self.state().is_wasm
    }

    fn add_area(&self, name: &str, settings: &AreaSettings) -> Result<(), Message> {
        let mut state = self.state();
        let state = &mut *state;
        let problems = state
            .areas
            .set_up(&state.folder, name, |area| *area = settings.clone());
        assert_eq!(problems, []);
        let mut area = Area::new(
            name,
            settings.world_of(name),
            Plots::new(settings.grid().unwrap()),
        );
        let mut rules = (*area.rules).clone();
        rules.terrain = if settings.is_single() {
            Terrain::Kept
        } else {
            settings.generator.terrain
        };
        rules.restores_terrain = settings.generator.restore_terrain;
        rules.is_augmented = settings.is_augmented();
        rules.floor = settings.is_single().then_some(settings.plot.height);
        area.follow(&Arc::new(rules));
        state.view.insert(area).unwrap();
        state.view.load(WORLD, "world");
        Ok(())
    }

    fn draft(&self, player: u128, change: &mut dyn FnMut(&mut Draft)) -> bool {
        change(self.state().drafts.entry(player).or_default());
        true
    }

    fn selection(&self, player: u128) -> Option<Selection> {
        self.state().selection.clone().filter(|_| player == ANNA)
    }

    fn due(&self) -> Option<Arc<expiry::Found>> {
        self.state().found.clone().map(Arc::new)
    }

    fn running(&self) -> Running {
        Running {
            works: [1, 2, 3, 4],
            troubles: self.state().troubles.clone(),
            handlers: vec!["Build".to_owned()],
            is_saved: true,
        }
    }

    fn toggle_unsafe(&self, _: u128) -> bool {
        let is_unsafe = &mut self.state().is_unsafe;
        *is_unsafe = !*is_unsafe;
        *is_unsafe
    }

    fn export(&self) -> io::Result<String> {
        Ok("exports/a.json".to_owned())
    }

    fn back_up(&self) -> io::Result<String> {
        Ok("copies/a.log".to_owned())
    }

    fn check(&self) -> io::Result<Checked> {
        Ok(self.state().checked.clone())
    }

    fn take_back(&self, _: AreaNo) -> io::Result<Vec<Exchanged>> {
        Ok(self.state().exchanged.clone())
    }

    fn now_ms(&self) -> i64 {
        1_000_000
    }

    fn folder(&self) -> PathBuf {
        self.state().folder.clone()
    }

    fn plugins(&self) -> Option<PathBuf> {
        self.folder().parent().map(Path::to_owned)
    }

    fn may_read(&self, _: &str) -> bool {
        true
    }

    fn write_report(&self, lines: &[Message]) -> Result<String, Message> {
        self.state().report = lines.to_vec();
        Ok("import-report.txt".to_owned())
    }

    fn reload(&self) -> Renewed {
        self.state().renewed.clone()
    }
}

impl Schematics for Town {
    fn known(&self) -> Arc<Vec<Name>> {
        Arc::new(self.all().unwrap())
    }

    fn all(&self) -> Result<Vec<Name>, Message> {
        let state = self.state();
        Ok(state
            .schematics
            .iter()
            .map(|one| one.name.clone())
            .collect())
    }

    fn look_at(&self, name: &Name) -> Result<Found, Message> {
        let state = self.state();
        let mut all = state.schematics.iter();
        let found = all.find(|one| *one.name.text() == *name.written().text());
        found.cloned().ok_or_else(|| Message::new("file.gone"))
    }
}

impl Bank for Town {
    fn balance(&self, player: u128) -> Option<f64> {
        self.state().purses.as_ref()?.get(&player).copied()
    }

    fn shown(&self, amount: f64) -> String {
        format!("${amount}")
    }

    fn pay(&self, payment: Payment) -> Result<u64, Unpaid> {
        let number = self.begin(payment)?;
        let paid = self.state().move_money(number, false);
        if paid.is_err() {
            self.state().payments.pop();
        }
        paid.map(|()| number)
    }

    fn begin(&self, payment: Payment) -> Result<u64, Unpaid> {
        let mut state = self.state();
        state.payments.push(Noted {
            payment,
            has_moved: false,
            is_over: false,
        });
        Ok(state.payments.len() as u64 - 1)
    }

    fn done(&self, number: u64) -> Result<(), Unpaid> {
        let mut state = self.state();
        assert!(state.view.paid().contains(&number));
        if !state.noted(number).has_moved {
            state.move_money(number, false)?;
        }
        state.noted(number).is_over = true;
        Ok(())
    }

    fn back(&self, number: u64) -> Result<(), Unpaid> {
        let mut state = self.state();
        assert!(!state.view.paid().contains(&number));
        if state.noted(number).has_moved {
            state.move_money(number, true)?;
        }
        state.noted(number).is_over = true;
        Ok(())
    }
}

/// A payment in the list.
struct Noted {
    payment: Payment,
    has_moved: bool,
    is_over: bool,
}

impl State {
    fn noted(&mut self, number: u64) -> &mut Noted {
        &mut self.payments[usize::try_from(number).unwrap()]
    }

    fn move_money(&mut self, number: u64, is_back: bool) -> Result<(), Unpaid> {
        let noted = self.noted(number);
        noted.has_moved = !is_back;
        let (mut from, mut to) = (noted.payment.from, noted.payment.to);
        let amount = noted.payment.amount;
        if is_back {
            (from, to) = (to, from);
        }
        let purses = self.purses.as_mut().ok_or(Unpaid::Failed)?;
        if let Some(from) = from {
            let purse = purses.get_mut(&from).ok_or(Unpaid::Failed)?;
            if *purse < amount {
                return Err(Unpaid::Poor);
            }
            *purse -= amount;
        }
        if let Some(to) = to {
            *purses.get_mut(&to).ok_or(Unpaid::Failed)? += amount;
        }
        Ok(())
    }
}

/// The answer to a line, with where it leads somebody.
pub fn lines(line: &str, who: &Somebody<SoulPlots>) -> Vec<String> {
    let english = english();
    let typed = type_line(COMMANDS, line, who, &english);
    let lines = match typed.effect {
        Some(Effect::Travel { lines, .. }) => lines,
        Some(Effect::Tell { lines, others }) => {
            let told = others.into_iter();
            let told = told.map(|(player, line)| {
                Message::join([Message::text(format!("To {player}: ")), line])
            });
            lines.into_iter().chain(told).collect()
        }
        Some(Effect::Biome { answer, .. }) => answer(Some("minecraft:plains".to_owned())),
        Some(Effect::Beings { answer, .. }) => answer(Some([5, 4, 3, 1, 1, 0])),
        Some(Effect::Measure { spots, answer }) => {
            answer(spots.into_iter().map(measured).collect())
        }
        Some(Effect::Point { line, .. }) => vec![line],
        Some(Effect::Menu { title, buttons }) => {
            let buttons = buttons.into_iter().map(|button| {
                let text = format!("{} {} ", button.item, button.line);
                let lore = button.lore.into_iter();
                let lore = lore.flat_map(|line| [Message::text(" | "), line]);
                Message::join([Message::text(text), button.name].into_iter().chain(lore))
            });
            std::iter::once(title).chain(buttons).collect()
        }
        Some(Effect::Export(exports)) => {
            let files = (1..).zip(&exports.files).map(|(number, file)| match file {
                Export::Schematic(_, name) => Ok(name.text().to_owned()),
                _ => Ok(format!("plot-{number}.schem")),
            });
            let answer = (exports.answer)(files.collect());
            exports.lines.into_iter().chain(answer).collect()
        }
        None => return typed.lines,
    };
    lines.iter().map(|line| english.text(line)).collect()
}

/// What a line writes into files.
pub fn exports(line: &str, who: &Somebody<SoulPlots>) -> Vec<Export> {
    match type_line(COMMANDS, line, who, &english()).effect {
        Some(Effect::Export(exports)) => exports.files,
        _ => Vec::new(),
    }
}

/// What a line and the answer `/plot confirm` lead to, with the question before.
pub fn confirmed(line: &str, who: &Somebody<SoulPlots>) -> Vec<String> {
    let mut all = lines(line, who);
    all.extend(lines("/plot confirm", who));
    all
}

/// Who goes where because of a line.
pub fn trips(line: &str, who: &Somebody<SoulPlots>) -> Vec<Trip> {
    match type_line(COMMANDS, line, who, &english()).effect {
        Some(Effect::Travel { trips, .. }) => trips,
        _ => Vec::new(),
    }
}

/// The plot a line leads the sender to; `None` if to none.
pub fn goes_to(town: &Town, line: &str, who: &Somebody<SoulPlots>) -> Option<String> {
    let trips = trips(line, who);
    let [trip] = &*trips else {
        return None;
    };
    assert_eq!(who.sender, Sender::Player(trip.player));
    let view = town.view();
    let area = view.area(town.area())?;
    let limits = -3..=9;
    let mut ids = limits
        .clone()
        .flat_map(|x| limits.clone().map(move |z| PlotId::new(x, z)));
    let is_there = |id: &PlotId| crate::arrive::home(area, *id, trip.player) == trip.to;
    ids.find(is_there).map(|id| id.to_string())
}

/// The farther to the east, the more was built. Nobody can measure plots west of the middle.
fn measured(spot: Spot) -> Option<Values> {
    let changes = i64::from(spot.id.x) * 100;
    let values = Values {
        means: [changes, 200, 300, 30_000, 250],
        spreads: [changes / 2, 0, 0, 0, 10],
    };
    (spot.id.x >= 0).then_some(values)
}
