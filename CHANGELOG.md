# Changelog

Versions follow [SemVer](https://semver.org); below 1.0 a breaking change raises the middle number.

## 0.1.0 (not released yet)

- `/plot plugin` (`version`) shows version, build, server and origin. `/plot` is also `/soulplots` and, unless `commands.familiar-names` is false, `/plots`, `/p`, `/plotsquared`, `/p2`, `/ps`, `/2` and `/plotme`.
- `/plot import` takes over areas, also those inside of a world, plots, members, flags, clusters, settings, presets for components and schematics from PlotSquared's folder: `-n` only shows them, and a list names what does not come over. It counts from the next start on, and a server killed meanwhile has all of it or nothing. Where old roads look different from the settings, clearing and joining plots waits until an admin has typed `/plot import agree <area>`. [Changing over](docs/from-plotsquared.md) explains each step.
- `road.offset` of an area says where its grid begins.
- As in PlotSquared, operators have no permission by themselves; `op-permissions = true` changes that.
- Plot worlds: every section `[worlds.<name>]` in `worlds.toml` is a world of plots, roads and walls, made or loaded at the start. Size, heights, blocks and biome are settings with PlotSquared's defaults. A world can also name the generator itself, `plugin:soulplots` or `plugin:soulplots:<name>`.
- The colours of messages are PlotSquared's; the section `colors` in `config.toml` changes them.
- Plots are protected: whoever breaks, places or uses something needs a right to the plot, a flag that permits it, or a permission such as `soulplots.admin.build.other`. A refusal names the missing permission in the chat; the same text comes again after `messages.repeat-after-ms` at the earliest.
- Strangers' flags tell beings apart: `hostile-interact` for monsters, `animal-interact` and `tamed-interact` for animals, `vehicle-use` for boats with a chest, `misc-break` for cushions. Lighting a fire needs `fire` in the list of `place`, and beings trample farmland only with `entity-change-block`.
- All flags for blocks, beings, nature and machines work, among them `redstone`, `disable-physics`, `tile-drop`, `instabreak`, `invincible`, `keep-inventory`, `beacon-effects` and `deny-portals`. `entity-cap`, `mob-cap`, `animal-cap`, `hostile-cap`, `misc-cap` and `vehicle-cap` limit what a plot holds, a merged plot as one.
- Mobs plan no way out of their plot (`paper-components.entity-pathing`), beacons act only in theirs (`enabled-components.disable-beacon-effect-overflow`), and `redstone.disable-unoccupied` and `redstone.disable-offline` stop machines while nobody is there.
- `/plot claim` and `/plot auto` take plots, as many as a permission such as `soulplots.plot.5` allows, and bring the player there. `/plot info`, `list`, `visit`, `home` and `middle` find plots; `/plot 3;-2 <command>` is about that plot from anywhere.
- `/plot setup` makes a world of plots, one question after the other, and takes you there without a restart. `/plot area create fields size=30` does it in one line; `/plot area list`, `info` and `tp` find areas.
- Plots inside of a world that exists: `/plot area create world:town` and two corners, or `selection` for what is selected with SoulEdit. Nothing outside of the area changes. With `terrain=all` the ground stays, and the plots are only borders in it. `/plot area regen` makes the ground anew.
- `/plot components` is a menu of blocks for the parts of a plot, which `components.toml` describes; `/plot music` is one of music discs.
- The WASM build has areas inside of worlds, but cannot make worlds of plots.
- `/plot trust`, `add`, `deny`, `remove`, `kick` and `leave` decide who may build on a plot and who stays outside. How long the lists can be, permissions such as `soulplots.trust.5` say.
- `/plot flag list`, `info`, `set`, `add` and `remove` show and change what holds on a plot. Each flag and each value can have its own permission.
- `/plot auto 2,2` claims a square of plots and joins it. Nothing is claimed beyond the border of the world.
- With `plot.auto_merge = true` in an area, a claimed plot is joined with its owner's plots beside it, within `soulplots.merge.<n>` and for the price of merging. If that is refused, the plot is claimed all the same and the player reads why.
- `/plot grant add <player>` lets somebody have a plot beyond their limit.
- Plots can cost money and be sold: `economy.use` and the prices of an area, `/plot flag set price 500` and `/plot buy`. That needs a plugin that keeps the players' money. Every payment is written down first, and the console names those a crash has interrupted.
- `/plot alias`, `desc`, `sethome`, `done` and `continue` say something about one's plot, `/plot toggle` turns things on and off for oneself.
- Whoever comes to a plot reads its name and owner (`titles.*`), its `greeting` and on leaving its `farewell`; owners hear of visitors with `notify-enter` and `notify-leave`, and of new comments (`enabled-components.comment-notifier`).
- `gamemode`, `guest-gamemode`, `fly`, `time`, `weather`, `music`, `feed` and `heal` hold as long as a player is on the plot. Game mode and flight are as before afterwards, also after a crash and with SoulGuard beside it, whose `fly` and `game-mode` hold where a region was entered last.
- Denied players get into a plot by no way, and are brought to the road if they are there already. `deny-exit`, `deny-teleport`, `deny-portal-travel`, `blocked-cmds` and `forcefield` work.
- Areas have a game mode (`world.gamemode`, creative) and, with `world.border`, an end that grows with the claims.
- `/plot toggle chat` talks only to players in the same plot, `chatspy` reads along; `chat.enabled` and `chat.forced` decide for an area.
- `teleport.on-login` and `teleport.on-death` bring players to their plot.
- `/plot rate`, or `like` and `dislike`, rate other people's plots; `/plot comment` and `inbox` leave and read comments.
- `/plot near`, `caps` and `help`. `/plot` alone shows the help.
- No line of the chat repeats itself within five seconds, answers to commands included; `messages.repeat-after-ms` changes that.
- Nobody waits for a chunk: the plot is one's own at once, and whoever goes to a plot stays where they are until its ground is there. `teleport.delay` lets players stand still before.
- `/plot clear`, `delete`, `set`, `setbiome`, `merge`, `unlink` and `setowner` change plots and their ground. The ground follows in the background, at most `queue.max-iteration-time` of a tick; meanwhile the plot is locked for everybody and everything. After a crash the work goes on by itself.
- `clear`, `delete`, `unlink` and `setowner` ask first, `/plot confirm` agrees. `unlink` says how many blocks on the former road will be lost.
- `/plot copy`, `move` and `swap` bring plots elsewhere, with blocks, contents, biomes and beings. Merged plots can only be copied.
- `/plot backup save`, `list` and `load` keep the ground of a plot and bring it back. Before `clear`, `delete`, `unlink` and `set` a backup is made by itself (`backup.automatic-backups`), three are kept for each plot (`backup.backup-limit`), and those of a deleted plot stay for admins for 24 hours (`backup.keep-deleted-hours`).
- A claimed plot gets another wall top and a sign with its owner.
- `/plot schematic save`, `paste`, `list` and `saveall` write plots into `.schem` files and lay such files on plots. `/plot claim` and `/plot auto` do so at once with `schematic.on_claim`, or with the name of a schematic from the list `schematic.schematics`.
- `/plot download` writes a plot into a folder of the server under a name nobody can guess. `downloads.address` in `config.toml` says where a web server offers that folder.
- `/plot createroadschematic` turns the road beside a plot and the crossing into the pattern for all roads of new chunks, chests, signs and beings included. `/plot debugroadregen` and `regenallroads` make those that exist anew, in the background and also after a crash; `/plot regenallroads stop` ends that. A `plot.schem` beside these files is on every new plot.
- Plots of players who stay away can expire: `enabled-components.plot-expiry` (off) and the sections `auto-clear.<name>`. By default staff are asked on entering such a plot. A plot stays whenever the server does not know when its owners were online last. `ban-deleter` asks in the same way about plots of banned players, and `/plot list expired` shows all of them.
- `/plot purge owner:Kim clear:true` gives up all plots that fulfil some conditions, after a question that names them. After a crash it goes on.
- `/plot database export`, `backup` and `check` write all plots into a readable file, make a copy that stays, and compare the file with the plots in memory. `/plot debug` shows areas, works and what is awake, and `/plot debugallowunsafe` opens plots on which work is running.
- `kill-road-mobs`, `kill-road-items` and `kill-road-vehicles` (off) keep roads clean near players.
- In clusters, which come with an import, only invited players claim plots.
- SoulEdit and other plugins that ask the server learn where plots refuse something. An edit over several plots changes only one's own.
- Placeholders for chat, tab list and scoreboard: those of PlotSquared behind `%soulplots_…%`, and behind `%plotsquared_…%` so that old texts go on working. `enabled-components.external-placeholders` turns them off.
- Other plugins can refuse what happens to a plot and hear what has changed, with four events that [For developers](docs/for-developers.md) describes. Entering and leaving is told only with `enabled-components.plot-crossing-events`.
- Plots are kept in `plots.log`, where every change is within a second and without the server waiting for it. A crash loses nothing older than that. A damaged file is not touched: all areas are closed, the console names line, reason and the newest copy, and `/plot reload` goes on once it is mended. The last seven daily copies stay in `copies/` (`storage.daily-copies`).
- Areas have PlotSquared's rules as settings in `worlds.toml`: which beings appear, default flags for plots and roads, building heights, and more. `[area-defaults]` in `config.toml` holds for all areas that do not say otherwise. What shapes the ground is written into the section of an area, so that a changed default never changes a world that exists.
- `/plot reload` (`rl`) reads settings, areas and texts again. If one of the files has a mistake, nothing changes.
- Answers have a prefix, `[Plots]` by default; `messages.prefix` changes it or takes it away.
