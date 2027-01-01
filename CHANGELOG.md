# Changelog

Versions follow [SemVer](https://semver.org); below 1.0 a breaking change raises the middle number.

## 0.5.1

- **Fixed:** after a command that costs money, "You are at plot 2;1." no longer comes before "Plot 2;1 is yours now." now and then.

## 0.5.0 (2027-01-01)

- **SoulPlots comes as a WASM package too,** `soulplots.wasm`, for servers that want their plugins in a sandbox. It makes worlds of plots, and commands, protection, works and `/plot trim` are the same. It needs Soulshale 0.1.0-beta.44 and the grant `worlds.manage`, has no roads in the landscape of a whole world, and its new chunks stay as the world was made. The native package remains the faster one and can open worlds of the WASM one. [What is different](docs/for-operators.md#the-wasm-build)
- **The pages in SoulPanel are no longer a draft:** SoulPlots and SoulPanel now talk over version 1.0 of their interface, to which later versions only add. Each can be updated on its own, and SoulPanel 0.1 still shows the pages.
- **Fixed:** no more warning "was called again while in a call" in the log when SoulPlots puts beings into the world itself, such as those of a copied plot.

## 0.4.0 (2026-12-31)

- **Needs Soulshale 0.1.0-beta.42 or newer.** On beta.41 and older this version does not start.
- **Roads in a landscape have the biome of the settings,** `plot.biome`, instead of that of the hills and seas they cross. With `terrain=none` and `terrain=ore` that holds for the plots of an `augmented` world too, as it did for parts of a world. Plots with a landscape keep its biomes. New chunks have it at once; roads that are there already get it with `/plot regenallroads`, plots when they are cleared.
- **Nothing lies around on a cleared plot in a landscape:** a plant or a dripstone that could not stay used to drop as an item now and then.
- Large explosions take less time.
- New chunks without a road take less time in worlds with `terrain=road`.

## 0.3.0 (2026-12-28)

- **Pages in SoulPanel** say for the flag `blocked-cmds` and the setting `restore_terrain` which grant they need in the WASM build. The pages themselves need none. All grants: [for operators](docs/for-operators.md#grants-for-the-wasm-build).
- **Needs Soulshale 0.1.0-beta.41 or newer.** On beta.40 this version does not start.
- **A deleted or expired plot stays empty after a crash,** and can still be claimed at once. Before, a crash within about 15 seconds could bring the old buildings back on the free plot. The same holds for `clear`, `set`, biomes, schematics, restored backups, `merge`, `unlink` and `/plot trim … regenerate`, and nothing that was built and saved since is ever cleared again. A server that stops leaves nothing of it for the next start, so a world that is put in its place meanwhile, such as a backup, stays as it is.
- **WASM: `/wasm reload soulplots` loses no finished work any more.** If the server crashed after a reload and before its next save, a plot cleared or deleted just before could have its old buildings back.
- **One permission for everything players need:** `soulplots.permpack.basic`, `.basicflags` and `.basicinbox` bring the same as PlotSquared's. What you deny stays denied, and your numbers stay the limits. Give the number of plots besides, such as `soulplots.plot.2`. [For operators](docs/for-operators.md#a-set-for-players)
- **`/plot target <X;Z | nearest>`** points your compass to a plot of the world you are in, or to the nearest other one that has an owner, until you respawn or change the world. Players need `soulplots.target`.
- **`/plot import generator <world>`** gives a world from PlotSquared that still has another generator the one of SoulPlots, without a restart and without changing Soulshale's settings. It asks first: old chunks stay, new ones come from SoulPlots, and `/plot trim` does not work in this world afterwards. [More about it](docs/from-plotsquared.md)
- **A moved plot opens as soon as the server has it on the disk,** also with a neighbour's redstone clock in the same chunk, which made it longer before.
- **`chunk-processor.auto-trim` loses nothing any more:** the server itself notices the first change in a chunk, also by commands and other plugins, and saves the chunk with it. Before, a crash could cost what had changed within the last half minute. A flight over a new world writes no finished chunk at all, `/forceload` neither. It needs a **Soulshale with `soulshale.chunks` 1.16**.
- **A server without plot worlds spends 0.5 MB on SoulPlots instead of 3.1 MB.** The list of all blocks is read with the first plot world, the pages for SoulPanel are put together when somebody opens them.
- **Files of plot worlds are smaller in any case:** the unfinished chunks around what players have seen are no longer saved.
- **Money and plots fit together after a crash.** With a plugin for money that takes payments with a number, whoever has paid without getting a plot has their money back at the next start, and whoever has given up a plot without getting the money gets it; nobody pays or is paid twice. With other plugins the balances tell, and the console names only what nobody can say. Money for a deleted plot now comes once the plots are saved. [For operators](docs/for-operators.md#money)
- **RCON reads all answers of commands,** also those that take a moment, such as `/plot debug` or `/plot database backup`.
- Jukeboxes under a chest swap no discs over the border of a plot.
- The pages in the browser can be translated like all other texts: titles, explanations, refusals and questions. They answer in the first language of the browser if there is a file for it in `lang/`. The configuration file stays English.
- **Plots in a landscape:** `/plot area create hills type=augmented terrain=road` makes a whole world with mountains and trees, with roads between its plots, and `/plot setup` asks for it. `terrain=ore` and `terrain=road` work for a part of a world, too. New chunks have their roads at once; `clear`, `delete`, `unlink`, `regen` and `trim` bring back the landscape, beside the game and also after a crash. Areas of these kinds come over from PlotSquared. [What happens to ground that is there already](docs/for-operators.md#plot-worlds-and-their-rules).
- **Areas with `terrain=all` can bring back their landscape** when a plot is cleared or deleted. The new setting `generator.restore_terrain` decides; it is off for areas that exist, whose ground stays as before, and on for new ones made by command unless you add `restore=false`.

## 0.2.0 (2026-12-27)

- **Needs Soulshale 0.1.0-beta.40 or newer.** On beta.39 this version does not start.
- **Your own languages:** put `<language>.json` into `plugins/soulplots/lang/`, and players whose game is set to it read SoulPlots in it, with numbers and plurals as usual there. SoulPlots itself comes in English. [How to add a language](https://github.com/hthoene/SoulKit/blob/main/docs/translating.md)
- The new setting `messages.default-language` says what players read whose own language has no texts, such as `de` for `lang/de.json`.
- **Moving plots is safe even if the server crashes.** Copied, moved and swapped plots stay closed, and SoulPlots keeps them in files of its own, until the server has blocks, contents and beings on the disk, usually for less than a minute. A crash before that costs nothing: the work is done once more. If the server does not write, after `/save-off` for example, the console names the plots (`queue.disk-warning`). A neighbour's redstone clock in the same chunk makes it longer ([known limits](docs/for-operators.md#known-limits)).
- **Joined plots keep their ground between them after a crash.** If the server crashed within some seconds after its save had begun, the plots were joined, but the road between them was back for good, also after `/plot condense`. The same goes for plots that were taken apart.
- **Riders are asked at every border** like walking players, on horses and all other animals too, and also those who sit behind somebody. Whoever may not go on gets off, but not over more than three blocks of air: there the mount just stops.
- **Whom explosions push follows the flags as with PlotSquared.** TNT, creepers and the like hurt and push everybody on a plot with `pve`, whoever has lit them and also without `explosion` or `pvp`; players in creative mode are pushed only with both `pve` and `explosion`. A wind charge pushes players only with `explosion` and `pvp`, also the one who has thrown it, and beings where the thrower may hurt them.
- The new setting `strict.mace-pushes` keeps the smash of a mace from pushing those beside its target whom the player may not hurt. By default it pushes them, as with PlotSquared.
- A creeper somebody has lit breaks something only where they may light one.
- Copper golems carry items only inside the plot where they were built, and dragon eggs, melons and pumpkins stay in their plot.
- Items whose data say what a dispenser does with them (`dispense_behavior`) are asked about like any other.
- **Other plugins get exact answers** if they name the block or the kind of being when they ask whether a player may use or hurt something: `use` holds for the lever it names, and monsters are no animals. [For developers](docs/for-developers.md#asking-whether-something-may-be) shows how.
- The WASM build has the flags of other plugins right after `/wasm reload soulplots`; `/plot reload` is not needed any more.
- Members put out their own fire in a cauldron of their plot.
- **Tags of data packs follow `/reload`:** flags and settings such as `use = "#mine:shops"` have the new blocks at once, without a restart. A tag that is gone stays in the flag and counts again once it is back; until then the rest of the list goes on counting, and the console names the tag once.
- `/plot trim <world>` removes all chunks of a world of plots that no claimed plot needs, so that its files become smaller; they are made again when somebody comes. It asks before, goes on beside the game, and leaves each chunk whole after a crash. With `regenerate`, free ground that shares a chunk with a plot is made anew as well. **It needs a Soulshale with `soulshale.trim` 1.2;** on others it says so and changes nothing.
- `chunk-processor.auto-trim = true` leaves chunks no claimed plot needs out of the saves as long as nobody has changed anything in them, so that files of plot worlds stay small. They are made again when somebody comes. It is off, as with PlotSquared, and needs `enabled-components.chunk-processor = true`, the native build and a **Soulshale with `soulshale.chunks` 1.11**; on others the console says that it does nothing. Read [what it does and does not see](docs/for-operators.md#switching-things-off-keeping-an-eye-on-it) first.
- **SoulPlots in a browser,** with [SoulPanel](https://github.com/hthoene/SoulPanel), as a draft: a page with all plots, one with the settings, one with what differs in single areas, and one with the rules for plots that expire. Members, flags and names of plots can be changed there, and plots cleared, joined, taken apart, filled, moved, given away and deleted, with the permissions of the commands and one question before anything is lost. Such work is called done once that is on the disk. Changed settings count at once, as after `/plot reload`. If somebody else was faster, both values are shown, and a file that was edited by hand is not written over. Without SoulPanel nothing changes. [What each page does](docs/for-operators.md#in-a-browser).
- The page with all plots is there right after the server has started. Before, SoulPanel refused it as long as no area was read.
- **What waits for a restart waits as a whole:** `queue.max-iteration-time` and `schematics.paste-on-top` counted in part right after `/plot reload`. `/plot reload` names all such settings in one line.
- **A new world under an old name can begin without plots.** With `new_world_starts_empty = true`, for one area or in `[area-defaults]` for all, another world that is loaded under a known name no longer has the plots of the old one, such as after deleting a world and making it anew. They are put aside with their backups, clusters and works, and are back once the old world is. Nothing is deleted. By default plots stay with the name of the world, as before; the console says once that it is another world.
- **Plots follow what [SoulWorlds](https://github.com/hthoene/SoulWorlds) does with a world.** A copy gets the same areas and plots. A world that is deleted takes its plots with it, whatever `new_world_starts_empty` says, and has them again once it is restored, also under another name. SoulPlots refuses new ground for a world as long as plots there have owners, and does not make a deleted world anew at the next start.
- **`/plot takeback <area>`** brings back plots that were put aside, such as when it was the same world after all. It needs the permission `soulplots.admin.command.takeback`.
- **AI agents can look after plots.** With a plugin that lets agents onto the server, such as SoulMCP, they look up plots, claim them, change members, flags and names, and clear, delete, join and take apart plots. A person agrees before anything is lost. For a player an agent does only what that player could do with `/plot`, never what only admins may. Nothing runs without such a plugin. [For operators](docs/for-operators.md#ai-agents).
- Nothing has to be converted. Version 0.1.0 can still read `plots.log`; it takes plots that were put aside for those of areas it does not know, and keeps them.

For authors of plugins. What other plugins use already stays as it is.

- **Functions for AI agents** in the interface `soulplots:tools`. [The interface](docs/api.md#for-ai-agents) describes them.
- **Events with fields:** `soulplots:ask-fields`, `soulplots:plot-fields`, `soulplots:cluster-fields`, `soulplots:ground-fields` and `soulplots:crossed-fields` say the same as the events without `-fields`, which have lines of text. Plugins in Java hear only these: the library they use passes on no events with lines.
- The crate `soulplots-api` has the event about clusters, too.
- `examples/market/java` is a plugin in Java that hears the events, keeps a plot as it is, changes and clears one. The interface `soulplots` has version 1.2.
- **Two plugins that change the same plot no longer overwrite each other unnoticed.** `plot.get` and `plots.list` give each value a version if asked, and `plot.change` takes them back in `expects`. If one of them is another by now, nothing changes, and the refusal `conflict` names each value, what it is now, its version and who has changed it: a plugin, a player or the console. Another flag of the same plot is no conflict.
- **Whether a change is on the disk:** the event `soulplots:saved` tells when the plots were written or could not be, and the function `plots.saved` says it of single values, also after SoulPlots was loaded anew or the server has crashed.
- A refusal of `plot.change` names the field in `field` if one is to blame, such as `flags.pvp`.
- In Rust `Which` and `List` have the new field `versions`; `Which::of` makes one without it.

Trips to plots, such as `/plot home` and `/plot visit`, go through SoulKit's `Travel` now. For players this changes:

- Whoever dies on the way stays where they come back to life.
- If the ground at the plot does not load within 20 seconds, the trip ends with "You could not be taken there." Before, it went on without an end.
- Fire coral and firefly bushes no longer count as fire, so one arrives at a home among them instead of above.

The items in the menus of `/plot rate`, `/plot music` and `/plot components` have texts in the player's language now. Before, some showed keys such as `soulplots.flag.music.none`. The example in `components.toml` was called `&6Oak wall` there: colours are written as `<gold>`, as everywhere. Change it if your file has it.

## 0.1.0

The first version: plots for Soulshale 0.1.0-beta.39 or newer, with the commands, flags and settings PlotSquared's users know. [Installation and first steps](README.md), [reference](docs/reference.md), [changing over from PlotSquared](docs/from-plotsquared.md), [for server operators](docs/for-operators.md).

- **Native only.** WASM plugins cannot make worlds yet, so there is no `soulplots.wasm`.
- **Very untested,** and its further development is not guaranteed. Try it on a copy of your server first, and read the [known limits](docs/for-operators.md#known-limits).
- **After `/plot setbiome` a crash can lose more than the biome.** On Soulshale 0.1.0-beta.39 a chunk in which only biomes were changed may be saved only when it unloads. If the server crashes before that, the biomes are as before, and what was built in that chunk afterwards can be missing too. A proper stop saves everything. The fault is Soulshale's and is fixed after beta.39.
- **[Not there yet](docs/from-plotsquared.md#not-there-yet):** some rare commands. Java plugins that need PlotSquared do not find it with SoulPlots.

### Plot worlds

- Every section `[worlds.<name>]` in `worlds.toml` is a world of plots, roads and walls, made or loaded at the start. Size, heights, blocks and biome are settings with PlotSquared's defaults. A world can also name the generator itself, `plugin:soulplots` or `plugin:soulplots:<name>`.
- `/plot setup` makes a world of plots, one question after the other, and takes you there without a restart. `/plot area create fields size=30` does it in one line; `/plot area list`, `info` and `tp` find areas.
- Plots inside of a world that exists: `/plot area create world:town` and two corners, or `selection` for what is selected with SoulEdit. Nothing outside of the area changes. With `terrain=all` the ground stays, and the plots are only borders in it. `/plot area regen` makes the ground anew.
- `/plot area single shop` makes one plot of a box selected with SoulEdit, with everything that stands there. The ground it had is kept in a file and comes back when the plot is cleared or given up.
- `/plot template export fields` writes the settings and schematics of an area into a folder; `/plot template import meadows fields` makes another area like it, on any server the folder is copied to.
- What shapes the ground is written into the section of an area, so that a changed default never changes a world that exists. `road.offset` says where the grid begins.
- Areas have PlotSquared's rules as settings: which beings appear, default flags for plots and roads, building heights, game mode (`world.gamemode`, creative) and more. `[area-defaults]` in `config.toml` holds for all areas that do not say otherwise.
- With `world.border` a world has an end that grows with the claims.
- `/plot createroadschematic` turns the road beside a plot and the crossing into the pattern for all roads of new chunks, chests, signs and beings included. `/plot debugroadregen` and `regenallroads` make those that exist anew, in the background and also after a crash, in parts of the world that are not loaded and in both of Soulshale's formats for worlds as well; `/plot regenallroads stop` ends that. A `plot.schem` beside these files is on every new plot.

### Getting plots

- `/plot claim` and `/plot auto` take plots, as many as a permission such as `soulplots.plot.5` allows, and bring the player there. `/plot auto 2,2` claims a square of plots and joins it. Nothing is claimed beyond the border of the world.
- With `plot.auto_merge = true` in an area, a claimed plot is joined with its owner's plots beside it, within `soulplots.merge.<n>` and for the price of merging. If that is refused, the plot is claimed all the same and the player reads why.
- New plots can get a schematic, always the same with `schematic.on_claim`, or one the player chooses from `schematic.schematics`.
- `/plot grant add <player>` lets somebody have a plot beyond their limit.
- Plots can cost money and be sold: `economy.use` and the prices of an area, `/plot flag set price 500` and `/plot buy`. That needs a plugin that keeps the players' money. Every payment is written down first, and the console names those a crash has interrupted.
- `/plot cluster` makes rectangles of plots in which only their owner, helpers and invited players claim: `create`, `delete`, `resize`, `invite`, `kick`, `leave`, `helpers`, `tp`, `sethome`, `list` and `info`. How many somebody can have, permissions such as `soulplots.cluster.2` say. Clusters come over with an import, their home included.
- A claimed plot gets another wall top and a sign with its owner in PlotSquared's colours, which `colors.sign-label`, `sign-id`, `sign-owner` and `sign-claimed` change. Nobody waits for a chunk: the plot is one's own at once, and wall and sign follow, also where no player is.

### Members, finding and visiting

- `/plot trust`, `add`, `deny`, `remove`, `kick` and `leave` decide who may build on a plot and who stays outside. How long the lists can be, permissions such as `soulplots.trust.5` say.
- `/plot info`, `list`, `visit`, `home`, `middle`, `near` and `caps` find plots and tell about them; `/plot 3;-2 <command>` is about that plot from anywhere.
- `/plot alias`, `desc`, `sethome`, `done` and `continue` say something about one's plot.
- Whoever goes to a plot stays where they are until its ground is there. `teleport.delay` lets players stand still before, `teleport.on-login` and `teleport.on-death` bring them to their plot.

### Protection and flags

- Whoever breaks, places or uses something needs a right to the plot, a flag that permits it, or a permission such as `soulplots.admin.build.other`. A refusal names the missing permission in the chat.
- `/plot flag list`, `info`, `set`, `add` and `remove` show and change what holds on a plot. Each flag and each value can have its own permission.
- All flags for blocks, beings, nature and machines work, among them `use`, `redstone`, `disable-physics`, `tile-drop`, `instabreak`, `invincible`, `keep-inventory`, `beacon-effects` and `deny-portals`. `entity-cap`, `mob-cap`, `animal-cap`, `hostile-cap`, `misc-cap` and `vehicle-cap` limit what a plot holds, a merged plot as one. With `enabled-components.chunk-processor` each chunk holds only so many beings, and so many chests, signs and other blocks with data.
- Mobs plan no way out of their plot (`paper-components.entity-pathing`), beacons act only in theirs (`enabled-components.disable-beacon-effect-overflow`), and `redstone.disable-unoccupied` and `redstone.disable-offline` stop machines while nobody is there.
- Denied players get into a plot by no way, and are brought to the road if they are there already. `deny-exit`, `deny-teleport`, `deny-portal-travel`, `blocked-cmds` and `forcefield` work.
- Whoever comes to a plot reads its name and owner (`titles.*`), its `greeting` and on leaving its `farewell`; owners hear of visitors with `notify-enter` and `notify-leave`.
- `gamemode`, `guest-gamemode`, `fly`, `time`, `weather`, `music`, `feed` and `heal` hold as long as a player is on the plot. Game mode and flight are as before afterwards, also after a crash and with SoulGuard beside it, whose `fly` and `game-mode` hold where a region was entered last.
- Pistons, fluids, trees, grass, vines, sculk and fire stop at the edge of a plot, also where there is no road or a narrow one. Trees and bone meal at an edge grow as far as they may. Of two hoppers the one that moves the item is asked.
- **SoulEdit keeps to one's own plots:** an edit over several changes only those. Added players build by hand but do not edit, and with the flag `no-worldedit` nobody edits a plot. Whoever has `soulplots.worldedit.bypass` lifts both with `/plot toggle worldedit`.

### Changing plots

- `/plot clear`, `delete`, `set`, `setbiome`, `merge`, `unlink` and `setowner` change plots and their ground. The ground follows in the background, at most `queue.max-iteration-time` of a tick; meanwhile the plot is locked for everybody and everything. After a crash the work goes on by itself, and chunks that players have changed and the server has saved since stay as they are.
- Work on a plot that fails is tried again until it works, at growing intervals and without a restart. The console says why, `/plot debug` lists it, and `/plot reload` tries it at once.
- `/plot components` is a menu of blocks for the parts of a plot, which `components.toml` describes; `/plot music` is one of music discs.
- `clear`, `delete`, `unlink` and `setowner` ask first, `/plot confirm` agrees. `unlink` says how many blocks on the former road will be lost.
- `/plot copy`, `move` and `swap` bring plots elsewhere, with blocks, contents, biomes and beings. Merged plots can only be copied.
- `/plot backup save`, `list` and `load` keep the ground of a plot and bring it back. Before `clear`, `delete`, `unlink` and `set` a backup is made by itself (`backup.automatic-backups`), three are kept for each plot (`backup.backup-limit`), and those of a deleted plot stay for admins for 24 hours (`backup.keep-deleted-hours`).
- **What has come to a plot stays for a day as a backup** after `copy`, `move`, `swap` and `backup load` (`backup.keep-arrived-hours`, at most `backup.arrived-megabytes`). After a crash SoulPlots compares it with the plot and the console says what is missing: the server can lose beings it has called saved. `/plot backup load <number> missing` brings back only those.
- `/plot schematic save`, `paste`, `list` and `saveall` write plots into `.schem` files and lay such files on plots. Files of older versions of the game, from Minecraft 1.13 on, are upgraded, as large as `schematics.upgrade-megabytes` allows.
- `/plot download` writes a plot into a folder of the server under a name nobody can guess. `downloads.address` says where a web server offers that folder. `/plot download world` makes a world of it that the game opens at home.

### Chat, comments and ratings

- `/plot toggle chat` talks only to players in the same plot, `chatspy` reads along; `chat.enabled` and `chat.forced` decide for an area.
- `/plot rate`, or `like` and `dislike`, rate other people's plots; `/plot comment` and `inbox` leave and read comments, and owners hear of new ones (`enabled-components.comment-notifier`).

### Running a server

- `/plot` is also `/soulplots` and, unless `commands.familiar-names` is false, `/plots` and `/p`. `/plot help` shows what one can do, `/plot plugin` version, build and server.
- As in PlotSquared, operators have no permission by themselves; `op-permissions = true` changes that.
- Plots are kept in `plots.log`, where every change is within a second and without the server waiting for it. A damaged file is not touched: all areas are closed, the console names line, reason and the newest copy, and `/plot reload` goes on once it is [mended](docs/for-operators.md#when-the-file-is-damaged). The last seven daily copies stay in `copies/` (`storage.daily-copies`).
- `/plot reload` reads settings, areas and texts again. If one of the files has a mistake, nothing changes.
- Plots of players who stay away can expire: `enabled-components.plot-expiry` (off) and the sections `auto-clear.<name>`. By default staff are asked on entering such a plot. A plot stays whenever the server does not know when its owners were online last. `ban-deleter` asks in the same way about plots of banned players, and `/plot list expired` shows all of them. With a `threshold`, plots people have built much on stay; `/plot debugexec analyze` shows what was measured, `calibrate-analysis` proposes a threshold from the ratings.
- `/plot purge owner:Kim clear:true` gives up all plots that fulfil some conditions, after a question that names them. After a crash it goes on.
- `/plot condense <area> start <radius>` moves plots far out to free places near the middle, joined ones as well; `info` says before how many there are, and `stop` ends it.
- `/plot database export`, `backup` and `check` write all plots into a readable file, make a copy that stays, and compare the file with the plots in memory. `/plot debug` shows areas, works and what is awake, and `/plot debugallowunsafe` opens plots on which work is running.
- `kill-road-mobs`, `kill-road-items` and `kill-road-vehicles` (off) keep roads clean near players. `strict` closes two gaps PlotSquared leaves open.
- Messages have the look all our plugins share, with commands and entries to click; the section `colors` changes their colours, `messages.prefix` the name in front. No line repeats itself within five seconds, answers to commands included (`messages.repeat-after-ms`).

### Changing over from PlotSquared

- `/plot import` takes over areas, also those inside of a world, plots, members, flags, clusters, settings, presets for components, schematics and backups of plots from PlotSquared's folder: `-n` only shows them, and a list names what does not come over. It counts from the next start on, and a server killed meanwhile has all of it or nothing. Where old roads look different from the settings, clearing and joining plots waits until an admin has typed `/plot import agree <area>`. [Changing over](docs/from-plotsquared.md) explains each step.

### Other plugins

- Placeholders for chat, tab list and scoreboard: those of PlotSquared behind `%soulplots_…%`, and behind `%plotsquared_…%` so that old texts go on working. `enabled-components.external-placeholders` turns them off.
- SoulEdit and other plugins that ask the server learn where plots refuse something. They can refuse what happens to a plot and hear what has changed, with five events that [For developers](docs/for-developers.md#events) describes. They come in SoulPlots' own name, which no other plugin can publish under, and name in `by` the plugin that has caused them. Without a listener SoulPlots prepares none.
- **Other plugins can read, claim and change plots,** whether native, WASM or Java: which plot is at a place, what a plot has, all plots of a player or an area; claim for a player with limit and price or without; change flags, members, name, home and owner. They can also clear, give up, join, take apart, copy, move and swap plots, paste schematics and set blocks and biomes; each of these works runs and ends once, also when the server crashes, and the event `soulplots:done` tells the end. Authors take the crate `soulplots-api`; the [reference](docs/api.md) lists all functions, `examples/market` is a whole plugin. The new settings are in `[api]`.
- **Flags of other plugins:** a plugin can add flags of its own, at any time, which players set and see like all others, or hidden ones that only keep something with a plot. Their values stay in the files when the plugin is gone, and count again when it comes back. [How it works](docs/for-developers.md#flags-of-your-own).
