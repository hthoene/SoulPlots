# For server operators

- [Who may do what](#who-may-do-what)
- [Plot worlds and their rules](#plot-worlds-and-their-rules)
- [Tick time and memory](#tick-time-and-memory)
- [What is on the disk](#what-is-on-the-disk)
- [The plots: `plots.log`](#the-plots-plotslog)
- [Copies and backups](#copies-and-backups)
- [Money](#money)
- [Together with SoulEdit and SoulGuard](#together-with-souledit-and-soulguard)
- [Other plugins that use plots](#other-plugins-that-use-plots)
- [In a browser](#in-a-browser)
- [AI agents](#ai-agents)
- [Stricter than PlotSquared](#stricter-than-plotsquared)
- [Known limits](#known-limits)
- [After a crash](#after-a-crash)
- [When work on a plot fails](#when-work-on-a-plot-fails)
- [Switching things off, keeping an eye on it](#switching-things-off-keeping-an-eye-on-it)

Settings for the whole server are in `plugins/soulplots/config.toml`, those of single areas in `plugins/soulplots/worlds.toml`, each explained there and in the [reference](reference.md#settings). `/plot reload` reads both again, and the texts; where it says so, a change needs a restart. A mistake is named with file and line, and the old settings stay.

## Who may do what

**Nobody has any permission by themselves, operators included,** as with PlotSquared. Either a plugin for permissions gives them, or `op-permissions = true` in `config.toml` gives all of them to operators; everybody else still has none then. The console may do everything. **Whoever has all permissions is not asked before something is destroyed** and pays nothing for plots, because `soulplots.confirm.bypass` and `soulplots.admin.economy.bypass` are among them.

- **Numbers are limits:** `soulplots.plot.5` allows five plots, `soulplots.trust.3` three trusted players for each plot. The highest number somebody has counts, `*` means no limit. **Without a number the limit is 0:** `soulplots.trust` alone trusts nobody. Numbers above `limit.max-plots` (127) are not looked for.
- **Other people's plots** need `soulplots.admin.command.<command>`. `soulplots.admin` contains everything that begins like it.
- **Flags** need `soulplots.set.flag.<flag>` and one permission for each value, such as `soulplots.set.flag.pvp.true`, or `soulplots.set.flag.pvp.*` for all.
- **Refusals name the missing permission** in the chat.

`soulplots.set.*` and the like need a plugin for permissions that knows wildcards, such as LuckPerms.

### A set for players

Claiming, building with friends and visiting:

```
soulplots.permpack.basic
soulplots.plot.2
soulplots.trust.10
soulplots.add.10
soulplots.deny.20
```

Three packs bring what PlotSquared's bring, [all of it is listed](reference.md#permission-packs):

| Pack | For |
|---|---|
| `soulplots.permpack.basic` | claiming, clearing and giving up plots, members, visiting one's own and shared ones, joining up to 4 plots, `/plot list`, biomes, buying, downloads |
| `soulplots.permpack.basicflags` | the harmless flags with all their values, also `price`, but not `gamemode spectator` |
| `soulplots.permpack.basicinbox` | comments and their boxes |

- **What you deny stays denied:** whoever has `soulplots.permpack.basicflags` but not `soulplots.set.flag.pvp.true` cannot turn on `pvp`. `soulplots.set.flag.fly` keeps away the whole flag, `soulplots.set.flag.fly.*` too.
- **Your numbers count:** with `soulplots.merge.2` it is 2, not 4, and `soulplots.set.flag.feed.3` stays the most for `feed`. How many plots and members somebody can have, no pack says.
- **It follows your permission plugin:** at once when that says that something has changed, and with every change of world. So a group can have a pack in one world only.
- A permission that is allowed or denied only in a part of a world is not asked for there.
- WASM build: each player can be given up to 1,024 permissions, far more than all packs together bring. The native build has no such limit.

**More for them, if you want it:**

| For | Permissions |
|---|---|
| Visiting everybody | `soulplots.visit.other`, `soulplots.visit.unowned`, `soulplots.near`, `soulplots.list.area`, `soulplots.list.player` |
| Leaving other people's plots | `soulplots.leave` |
| More flags | for each two: `soulplots.set.flag.untrusted-visit` with `soulplots.set.flag.untrusted-visit.*`. Likely ones: `untrusted-visit`, `deny-teleport`, `device-interact` |
| Floor, wall and border | `soulplots.set.floor`, `.set.wall`, `.set.border` |
| Backups of one's own | `soulplots.backup`, `.backup.save`, `.backup.list`, `.backup.load` |
| Ratings | `soulplots.rate`, or `soulplots.like` and `soulplots.dislike`, as `ratings.use-likes` says |
| Hearing of new comments | `soulplots.comments.notifications.enabled` |
| Moving house | `soulplots.copy`, `soulplots.move`, `soulplots.swap` |
| Files | `soulplots.schematic.save` |

### A set for staff

| For | Permissions |
|---|---|
| Helping on other people's plots | `soulplots.admin.build.other`, `.destroy.other`, `.interact.other`, `soulplots.admin.entry.denied`, `soulplots.admin.visit.untrusted`, `soulplots.admin.info.force` |
| Order | `soulplots.admin.command.kick`, `.clear`, `.delete`, `.setowner`, `soulplots.admin.backup.other`, `soulplots.inbox.read.report`, `soulplots.inbox.modify.report` |
| Reading plot chat | `soulplots.toggle`, `soulplots.admin.command.chat` |
| Deciding about expired plots | `soulplots.admin.command.autoclear` |
| Roads | `soulplots.admin.build.road`, `soulplots.admin.destroy.road`, `soulplots.createroadschematic`, `soulplots.debugroadregen`, `soulplots.regenallroads` |

**Think twice about these:**

| Permission | Why |
|---|---|
| `soulplots.*`, `soulplots.admin` | everything; `soulplots.admin` also contains `/plot purge`, which gives up many plots at once |
| `soulplots.confirm.bypass` | nobody is asked any more before something is destroyed |
| `soulplots.admin.economy.bypass` | plots cost nothing |
| `soulplots.debugallowunsafe` | building on plots while work is running there: what is built can be lost |
| `soulplots.set.flag.price`, `soulplots.set.flag.server-plot`, `soulplots.set.flag.keep` | selling plots, taking a plot away from its owner, plots that never expire |
| `soulplots.admin.unsafe` | blocks in `/plot set` that fall off or bring machines to life |

## Plot worlds and their rules

Each section `[worlds.<name>]` in `worlds.toml` is a world of plots. It is made at the next start and needs only what differs from `[area-defaults]` in `config.toml`:

```toml
[worlds.plotworld]
plot.size = 42
road.width = 7

[worlds.city]
plot.size = 100
plot.filling = "stone:70,andesite:30"
world.gamemode = "survival"
flags = { pvp = true, use = "#buttons,#wooden_doors" }
```

`/plot setup` asks for all of this and makes the world without a restart; `/plot area create city size=100` does it in one line. Both write the section into `worlds.toml` and leave your comments there as they are.

**Plots in a part of a world that exists:** `/plot area create world:town`, then go to two corners, or `selection` for what is selected with SoulEdit. Nothing outside of the area changes. The terrain says what becomes of the ground, see below.

**Plots in a landscape:** a whole world with mountains, trees and caves, `/plot area create hills type=augmented terrain=road`, or a part of one with `terrain=` for `world:town`.

| `terrain` | Plots | Roads and walls | `clear` and `delete` bring back |
|---|---|---|---|
| `none` | as the settings say | as the settings say | the same |
| `ore` | the same, with the ores of the landscape in their filling | as the settings say | the same |
| `road` | the landscape | as the settings say, from the bottom to the sky | the landscape |
| `all` | the landscape | none, plots are only borders | the landscape, if `generator.restore_terrain` is on |

- **Chunks that are there before the area stay as they are.** In a world that becomes an `augmented` area, roads are only in new chunks, and if it is loaded meanwhile, from the next time on that it is loaded, usually after a restart. `/plot regenallroads` lays them in the others; it asks before, because what stands there is gone then. Partial areas get their roads at once, after a question.
- **What was built in the landscape before the area existed is not known to SoulPlots.** Clearing a plot takes it away and brings back what the generator makes there. With `terrain=all` you decide that: areas made by command bring it back unless you add `restore=false`, those written into `worlds.toml` by hand or taken over from PlotSquared only with `generator.restore_terrain = true`. Without it, plots cannot be cleared, and a deleted one keeps everything on it.
- **It is nearly, not exactly the same ground:** trees, ores and the like can differ in about one of a thousand blocks, more in a dense forest. Chests come back empty, and villagers and animals of structures do not come back.
- **`threshold` of `[auto-clear]` spares plots in a landscape,** since mountains and trees count as built.
- **It takes longer** than in other areas: the server has to generate the ground anew. That runs beside the tick on threads of its own, with at most 64 MB for the plugin and more in files; the server itself needs some 100 MB more meanwhile.
- **Biomes:** whatever the settings lay has `plot.biome`, so roads and walls do with `road`, and the whole area with `none` and `ore`. A plot with a landscape has the biomes of the landscape, also at its edge where a square of 4 × 4 blocks holds part of the road. Roads made by an earlier version get theirs with `/plot regenallroads`.
- It needs a **Soulshale 0.1.0-beta.42 or newer** and the native build. In worlds of another plugin's generator only `none` and `all` are possible if that generator does not work apart from its world; the command says so.

**One plot of something that stands already:** select a box with SoulEdit and type `/plot area single shop`. Everything in it stays, and nothing is built around it. Its lowest block is the height of the floor, and the plot goes from the bottom of the world to its top.

- **The ground it had is written into `originals/` first** and comes back with `clear`, `delete` and `/plot area regen`. Until that is done, a moment for most plots, nothing of this is possible.
- **Without that file** the plot is protected as before, but nobody can clear it or give it up, and the console says so after each start. Put the file back from a backup and type `/plot reload`, or let the ground count as it is now with `/plot import agree world:shop`.
- `single-plots.max-size` in `config.toml` (1000) limits the length of each side.

- **What shapes the ground cannot change any more once the world exists,** or new chunks would not fit the old ones: `plot`, `wall`, `road` and the heights of generation. SoulPlots therefore writes these values into the section at the start. Decide on size and roads before anybody builds.
- **Everything else can change at any time:** game mode, flags for all plots (`flags`) or for the road (`road.flags`), mobs, prices, plot chat, border.
- **Creative is the default** in plot worlds. Players get back their own game mode when they leave, also after a crash.
- **As the first world of the server** a world can name the generator itself, with the native package: `plugin:soulplots:<name>`, or `plugin:soulplots` for one called like the world.
- **Taking a section away** leaves the world on the disk and its plots in `plots.log`. Both are back when the section is.

## Tick time and memory

Clearing, merging, pasting and the like run in the background, in slices of a tick; a plot is locked for everybody while work runs on it. After `copy`, `move` and `swap` it stays locked until the server has the ground on the disk, usually for less than a minute.

- **The server stutters meanwhile:** lower `queue.max-iteration-time` (10 ms per tick for all works in a world). They take longer then. When ticks are slow anyway, they take less by themselves.
- **SoulEdit has a limit of its own** (8 ms); when both work in the same tick, the times add up.
- **Memory:** a plot takes about 250 bytes, works at most 64 MB together, schematics up to `schematics.max-megabytes` (64). While much ground changes, the server itself needs several hundred MB more, as with its own `/fill`.
- **Machines and beings** slow servers down more than plots do: `redstone.disable-unoccupied`, `redstone.disable-offline`, and caps such as `flags = { mob-cap = 50, entity-cap = 200, vehicle-cap = 10 }` for an area. `enabled-components.chunk-processor` limits each chunk instead, blocks such as chests and hoppers as well: `[chunk-processor]`.

How fast it is, and under which conditions that was measured: [architecture, section 13](architecture.md#13-open-assumptions).

## What is on the disk

Everything is in `plugins/soulplots/`:

| File, folder | Holds | Goes away |
|---|---|---|
| `config.toml`, `worlds.toml`, `lang/` | settings, areas, your own texts | never by itself |
| `plots.log` | all plots with members, flags, ratings, comments, works that are still to do, and how the last 1,024 works each other plugin has ordered have ended | never |
| `copies/` | `plots.log` as it was at the beginning of a day | the oldest after `storage.daily-copies` (7) of them |
| `backups/` | the ground of plots | more than `backup.backup-limit` (3) for a plot, and older than `backup.most-days` (0: never); [as it came](#after-a-crash) after `backup.keep-arrived-hours` (24), or the oldest when all of that takes more than `backup.arrived-megabytes` (1024) |
| `arrived-since` | since when ground has come to plots that a crash could still take | when the server stops as it should |
| `originals/` | the ground single plots had before they were plots | when an area with the same name is made after its section was taken away |
| `works/`, `temp/` | what running works need | with the work |
| `players/` | switches of `/plot toggle`, granted plots, which comments somebody has read | never |
| `modes/` | the game mode players had before a plot changed it | when they have it back |
| `payments.log`, `payments-open.log` | [payments](#money) | the first as soon as they are over, the second never |
| `schematics/`, `downloads/` | schematics, files of `/plot download` | downloads after `downloads.keep-days` (30) |
| `patterns/` | the ground of worlds [the WASM build](#the-wasm-build) has made | never; keep it with the world |
| `templates/` | areas written down with `/plot template export`, to set up the same ones elsewhere | never by itself |
| `exports/` | files of `/plot database export` | never by itself |
| `import/`, `import-report.txt` | what [`/plot import`](from-plotsquared.md#step-by-step) has taken over, until the next start; what was lost | with that start; with the next import |

The blocks themselves are in the server's worlds.

**Texts** are changed, and languages added, in `lang/<language>.json`, for example `{"soulplots.work.cleared": "All gone."}` in `en_us.json`. Everybody reads the language of their client if there is a file for it.

## The plots: `plots.log`

Every change is on the disk within a second, without a tick waiting for it. After a crash at most that second is missing. If the disk is full, the console says so, and it is tried again; nothing is lost meanwhile.

Each line is a checksum and what has changed, in plain JSON. The last line that names a plot counts, so the file grows and is written anew by itself once most of it is out of date.

### When the file is damaged

**SoulPlots closes all areas:** nobody can claim, build or change anything, admins neither, because nobody can say whose the plots are. The file is not touched. The console names each damaged line with the reason, and the newest copy that is whole.

1. Keep the damaged file: copy it to another place.
2. **Mend the line** the console names, if you can see what is wrong. Delete the checksum in front of it, the first word; a line without one is accepted.
3. **Or take the copy:** put the newest file of `copies/` in the place of `plots.log`. It holds the plots as they were at the beginning of that day; what changed since is lost. Plots claimed since then look unowned although they are built on, so compare with the damaged file.
4. Type `/plot reload`. The areas open again if everything can be read.

**Only the last line is torn** after a crash or a power cut: that is no damage. It is cut off, kept in `plots.log.torn`, and the server starts as usual.

**The file is gone** while there are copies: the areas are closed as well. Put a copy in its place; to begin without any plots, take away the folder `copies` too.

### A new world under an old name

Plots go by the name of their world. If you delete a world and make another one with the same name, it has the plots of the old one. The same holds for a world you have moved, and for a map that is copied afresh from a template: their plots keep their owners.

Each world also has an identity, a UUID in its folder that the server makes. SoulPlots notes it, and says on the console when another world has come under a known name and keeps the plots: once for each area, not again for each copy.

**To let new worlds begin empty,** set `new_world_starts_empty = true` for an area in `worlds.toml`, or in `[area-defaults]` of `config.toml` for all. If another world is loaded under a known name then, SoulPlots puts everything the old one had aside: plots, clusters, works that are still to do, the backups, and the ground of a single plot. The area begins without plots. Once the old world is there again, such as from a backup, it gets its own back by itself. Nothing is deleted.

What is put aside stays in `plots.log` under a name such as `plotworld@20261225-201500-<uuid>`, with the time and the old identity.

- **When the identity changes although it is the same world:** some ways of copying a world leave its identity out (`data/paper/metadata.dat`, in older worlds `uid.dat`). With the setting on its plots are put aside then, too, and **what is built there has no owner until you bring them back**. The console says so and names the command: `/plot takeback <area>`. After moving worlds by hand, look at the console at the first start.
- **`/plot takeback <area>`** takes what was put aside last, for all areas of the world that lost their plots at that moment. What they have now is put aside in exchange, so the same command goes back. It works whatever the setting says, needs the permission `soulplots.admin.command.takeback` and waits until no work is left in the world.
- **With [SoulWorlds](https://github.com/hthoene/SoulWorlds) nobody has to guess,** so this holds whatever the setting says: `/worlds delete` puts plots, clusters, works and backups aside with the world, and `/worlds restore` brings them back. Under another name, and for a clone, the areas of the world get sections of their own in `worlds.toml` with the same settings and schematics. A clone has the same plots and clusters; the backups of its plots begin anew. A world that is not there any more on purpose is not made anew at the next start, though its section stays: delete that if you do not need the area any more.
- **What SoulPlots refuses there:** `/worlds regen` while plots in the world have owners, since what they have built would be gone; and `regen`, `clone` and an exchange by `restore` as long as SoulPlots is changing ground in the world. An earlier state of the same world leaves the plots as they are now.
- **A world you make anew on purpose,** such as every month, with the setting on: its old plots stay in `plots.log`, a few hundred bytes for each. The old backups in `backups/` you can delete yourself.
- **Switching the setting on or off** moves nothing by itself: it counts from the next other world on. What was put aside stays there until you bring it back.

**To edit it by hand,** stop the server first. If it changes while the server runs, the plots in memory count, and the changed file is kept beside it.

`/plot database check` compares the file with the plots in memory and reads all copies. `/plot database export` writes everything into one readable file.

## Copies and backups

There are three kinds, and you need all of them:

| | Against | How |
|---|---|---|
| **Daily copies** of `plots.log` | mistakes in whose a plot is | by themselves; before large changes also `/plot database backup`, whose copy stays until you delete it |
| **Backups of plots** | ground that was cleared or changed | by themselves before `clear`, `delete`, `unlink` and `set`; `/plot backup list` and `load` bring them back. Those of deleted plots stay for admins for `backup.keep-deleted-hours` (24) |
| **Backups of the server** | a broken disk, and everything else | yours. SoulPlots makes none, and the first two are on the same disk |

- **Back up worlds and `plugins/soulplots` together,** best with the server stopped. `plots.log` from another day than the world shows plots as free on which somebody has built, or the other way round.
- **Take the whole folder.** With it, works that were cut off go on after the start.
- **Moving to another server:** copy worlds, as whole folders if `new_world_starts_empty` is on (or their plots are [put aside](#a-new-world-under-an-old-name)), SoulPlots' folder and the data of the players (`playerdata`). Without the latter nobody knows when owners were online last; their plots do not expire then.
- **A backup of a plot** has blocks with contents, biomes and beings, not members and flags. That of a merged plot fits as long as the plot has the same shape.

## Money

Off by default. It needs a plugin that keeps the players' money and offers it to others through Soulshale, `enabled-components.economy = true` in `config.toml` and `economy.use = true` for the area.

- **Prices** of an area: `economy.prices.claim`, `merge` and `sell`, as a number or a formula such as `"100 * {plots}"`.
- **Without such a plugin** everything that has a price is refused, so that plots are not free by accident.
- **After a crash** money and plots fit together again if the plugin that keeps the money takes payments with a number, as Soulshale offers it. SoulPlots writes the number of each payment down together with the plot. At the next start whoever has paid without getting a plot has their money back, and whoever has given up a plot without getting the money gets it. Nobody pays or is paid twice.
- **With a plugin that takes no numbers** SoulPlots tells from the balances whether money had moved. Where nobody can say, the console names the payment, and it is noted in `payments-open.log`: look at the accounts and the plot, and put right what does not fit. What such a plugin had not saved itself before the crash is lost.

## Together with SoulEdit and SoulGuard

SoulPlots needs neither of them. If they are there, nothing has to be set.

**[SoulEdit](https://github.com/hthoene/SoulEdit)** asks before every edit. One over several plots changes only those where the player may edit, brushes, `/undo` and `/redo` included.

- **Added players** build by hand while an owner is online, but do not edit. `/plot trust` is what allows editing.
- **`/plot flag set no-worldedit true`** keeps everybody from editing the plot, its owner included.
- **`soulplots.worldedit.bypass`** and then `/plot toggle worldedit` (or `/plot wea`) lifts these two for oneself. On plots of others one still needs `soulplots.admin.build.other` and `soulplots.admin.destroy.other`.
- The permission `souledit.bypass.regions` of SoulEdit lifts everything for staff: SoulEdit does not ask then.
- Outside of plot worlds everybody with the permissions of SoulEdit may edit. Whoever shall only edit on plots must not get into other worlds, or needs a protection there.

**[SoulGuard](https://github.com/hthoene/SoulGuard)** protects regions, also inside of plot worlds, such as a spawn on the road.

- **Each decides for itself, and one refusal is enough.** A region cannot permit what the plot refuses. For a spawn on roads or plots, permit it in the plot world as well: `road.flags`, or a plot of the server with flags of its own.
- **Game mode and flight** of a region and of a plot at the same place: the one entered last counts, and players get back what they had before both.
- **In worlds without plots** SoulPlots refuses nothing.

**Other plugins** can ask what is allowed, read placeholders and hear of changes: [for developers](for-developers.md). One that sets blocks directly without asking cannot be held back by any protection.

## Other plugins that use plots

Plugins can read plots, claim them for players, change what they have and work on their ground. `[api]` in `config.toml` says what they may:

- **Switching it off:** `api.enabled = false` for all, `api.denied-plugins = ["some-plugin"]` for some.
- **Who does what:** `api.log-changes = true` writes each change a plugin makes into the server's log.
- **Works on the ground** (clear, move, paste and so on) run like those of players, with the same backups, one after the other on a plot. `api.max-open-orders` (64) says how many one plugin may have on its way.
- **Limit and price** hold for a claim, unless the plugin asks to leave both aside. A plugin needs no permission for a change, as the console needs none; shut out those you do not trust.
- **Plugins in the WASM build** need `/wasm grant <plugin> plugins.call.soulplots` first.

The [reference for authors](api.md) lists all functions.

## The WASM build

`soulplots.wasm` belongs into `plugins/wasm/` and keeps its files in `plugins/wasm/soulplots/`. Take the native package, `soulplots.soul`, unless you want the sandbox. Never use both at once. It needs Soulshale 0.1.0-beta.44 or newer.

**What is different:**

- **Worlds of plots are made by the server itself,** from a pattern SoulPlots describes once: one plot with its road, repeated for ever. It needs the grant `worlds.manage`.
- **A plot and its road can be at most 1,024 blocks wide together,** and very large schematics of plots can have too many different columns of blocks. `/plot setup` says so before anything is made.
- **New chunks stay as the world was made.** The server keeps the pattern for good. After `/plot createroadschematic`, or if you change what shapes the ground, roads and plots that are made anew follow it, new chunks do not, and the console says so at the start.
- **No roads or plots in a landscape** as a whole world (`type=augmented`). Parts of a world with a landscape work.
- **Worlds from PlotSquared** need the native package: `/plot import generator` cannot take them over here.
- **After making a world** you click to go there instead of being taken there.
- **Large works take longer,** since a sandbox has no threads.

**Its worlds without SoulPlots:** nothing in them is lost, but the server opens them only if `soulshale.toml` names each of them. With SoulPlots you do not need this:

```toml
[extra-worlds.plotworld]
```

**Changing the package:** stop the server, move the folder `soulplots` between `plugins/` and `plugins/wasm/` together with the package, and start again.

| World made by | With the native package | With the WASM package |
|---|---|---|
| WASM | works, and new chunks still come from the server | works |
| native | works | is not opened; the console says so, and nothing in it changes. Put the native package back |

The folder `patterns/` holds the pattern of each such world. Take it along, or SoulPlots no longer knows which blocks of a mixture lie where.

### Grants for the WASM build

It runs without any grant, but some of it does nothing until an operator types `/wasm grant soulplots <grant>`. `/wasm info soulplots` lists them, and the console names each one that something needs:

| Grant | Without it |
|---|---|
| `worlds.manage` | no worlds of plots, neither new ones nor those there are |
| `trim.manage`, `trim.delete` | `/plot trim` removes nothing, and says so |
| `services.provide` | other plugins, such as SoulEdit, do not hear what is protected |
| `commands.watch` | the flag `blocked-cmds` blocks nothing |
| `worldgen.areas` | `generator.restore_terrain` brings no landscape back |
| `server.lists` | `enabled-components.ban-deleter` finds no banned players |
| `files.read.PlotSquared` | `/plot import` cannot read `plugins/PlotSquared`, and says so. It only reads there. Take the grant back afterwards |

The pages of SoulPanel need none of them.

## In a browser

**This is a draft** and can still change. With [SoulPanel](https://github.com/hthoene/SoulPanel) SoulPlots has four pages there. Without it nothing runs.

| Page | What it does |
|---|---|
| Plots | all plots with an owner, with search by id, name, owner and member and filters by area, people, flags and state; changes trusted, added and denied players, flags and the name, and has a button for each work |
| Areas | what differs in single areas, from `worlds.toml`. Everything else is shown as it comes from `[area-defaults]` |
| Settings | everything in `config.toml` but the sections below `auto-clear` |
| Rules for plots that expire | these sections: one for each rule, made and removed there |

- **Who may change plots:** whoever may do it with commands. A player needs the same permissions as for `/plot trust`, `/plot flag set` and the others, on plots of others those for admins, and has to be in the game, since the server knows their permissions only then. The console may do everything. For AI agents the plugin that lets them in decides. Limits, prices and the flag `hide-info` count as in the game. **An operator sees no plots there either as long as nobody has given them the permissions,** which `op-permissions = true` does for all operators.
- **Work on the ground:** clear, join, take apart, fill a part, set the biome, paste a schematic, copy, move, swap, give away, take the owners away and delete. The page names plot and owner and asks before anything is lost, also players with `soulplots.confirm.bypass`. The work goes on if the browser is closed or the server crashes, and is called done once its end is in `plots.log`. It counts for `api.max-open-orders`.
- **Who may change settings:** SoulPanel decides that by how much power a setting gives. No command changes settings, so there is no permission of SoulPlots for it.
- **A change of a setting counts at once,** as after `/plot reload`, and what that would refuse is refused there. Some wait for the next start, and the page says so.
- **The ground of an area is shown, but locked:** size, heights, blocks and biome of a world that exists stay as they are. In the settings below `area-defaults` they can be changed, for areas that are made later.
- **Files edited by hand are not written over.** What you have written into `config.toml` or `worlds.toml` stays there, and the page shows it next to what is in force until `/plot reload`.
- **Not there:** claiming plots, making and removing areas, homes of plots, clusters, ratings, comments, backups, `components.toml`, the texts, and plots that were put aside.
- **To switch it off:** `denied-plugins = ["soulpanel"]` in the section `[api]` of `config.toml`.

## AI agents

A plugin that lets AI agents onto the server, such as [SoulMCP](https://github.com/hthoene/SoulMCP), finds functions of SoulPlots with which they look up plots, claim them for players, change who may build there, flags and names, and clear, delete, join and take apart plots. SoulPlots needs no setting for it; without such a plugin nothing runs.

- **Who may:** that plugin decides which agents may read, change and destroy. An agent that acts for nobody in particular may change any plot, as the console may.
- **Clearing, deleting and taking apart** cannot be undone by an agent, so a person has to agree first. If `automatic-backups` is on, there are backups as after the commands.
- **For a player** who has allowed it an agent does what they could do themself with `/plot`: with their permissions, how many plots they can have, and prices. **Rights of admins do not count,** and whoever is to be joined with somebody else's plot has to ask them in the game. With `op-permissions = true` nobody can tell what an operator has only as one, so an agent changes nothing for operators then.
- **Limits:** `api.max-open-orders`, together with everything else that plugin orders.
- **Switching it off:** `api.denied-plugins = ["soulmcp"]`. All other functions are closed to that plugin then as well.

## Stricter than PlotSquared

By default SoulPlots lets through what PlotSquared lets through, also where that is a gap. These close it, most of them as `flags` of an area for all of its plots:

| Setting or flag | Then |
|---|---|
| `kill-road-mobs`, `kill-road-items`, `kill-road-vehicles` in `enabled-components` | roads stay clean near players |
| `strict.pushing-vehicles = true` | only those who may use a boat or minecart move it by walking into it |
| `strict.double-chests = true` | chests on two plots are asked at both; matters only without a road in between |
| `strict.mace-pushes = true` | the smash of a mace pushes only those beside its target whom the player may hurt |
| `drop-protection`, `lectern-read-book`, `prevent-creative-copy` set to `true` | strangers take no items and books, and copy no chests with their contents |
| `untrusted-visit = false`, `deny-teleport` | strangers do not come by command |
| `deny-portals`, `deny-portal-travel` set to `true` | no portals |
| `block-ignition = false`, `redstone = false` | no fire, no machines |

All tricks we know, and what happens to each: [known tricks](known-tricks.md).

## Known limits

These lie in the server or wait for something in it.

| Limit | What you can do |
|---|---|
| **After a crash, plots that were cleared within the last half minute before it are cleared once more** where the world on the disk does not have it yet. If you put an older state of the same world in its place first, that holds for it, too | start and stop the server once before you put a backup in its place |
| **Copied, moved and swapped plots stay closed for up to a minute** after their ground is done, until the server has written it to the disk (every 30 seconds, `storage.commit-interval` in `soulshale.toml`) | after `/save-off` they stay closed until `/save-all`; the console names them after `queue.disk-warning` seconds (120) |

## After a crash

Works that were cut off go on by themselves. A copy, move or swap that is not completely on the disk yet is done once more, from the files in `works/`. For plots that had got their ground within the last 24 hours before the crash, by `copy`, `move`, `swap` or `backup load`, SoulPlots keeps that ground as it came (`backup.keep-arrived-hours`). After the crash it compares them, once their world is loaded, and names on the console what is missing, with the command that brings it back:

- **Beings are missing:** `/plot world;3;-2 backup load 1 missing` brings back those that are not there, and changes nothing else. SoulPlots does not do this by itself, because it cannot tell a being the crash has taken from one that somebody has taken away or killed since. That one would come back, with what it carried. Items that lay around, arrows and lit TNT are left out.
- **Chunks look as if nothing had come:** `/plot world;3;-2 backup load 1` brings back the whole plot as it came. What has been built there since is lost by that, so look at the plot first. In worlds with ground of their own and on single plots this cannot be told from what stood there before, and is not looked for.

These backups stand in `/plot backup list` as "as it came here" and do not count for `backup.backup-limit`. They go when the plot is cleared, given up or gets other ground. After a proper stop nothing is compared.

## When work on a plot fails

Clearing, joining, moving and the like can fail, for example because the disk is full. No plot stays closed until a restart because of that:

- **What has changed nothing yet is given up** after three attempts, and the plot is open again: clearing, `/plot set`, backups and schematics while the old ground is still being written down.
- **Everything else is tried again until it works,** after 5 seconds, then 10, 20 and so on, at most 10 minutes apart. Until then the plot is closed. Each attempt begins from what was written down first, so nothing is there twice.
- **The console says after each attempt** which plot it is, what was wrong and when the next one follows. The player hears of it once, after the third.
- **`/plot debug` shows the same at any time.** Once the cause is mended, `/plot reload` tries all of them at once.

## Switching things off, keeping an eye on it

- **Names another plugin needs:** `commands.familiar-names = false` gives up `/plots` and `/p` after a restart. `/plot` and `/soulplots` stay.
- **Commands nobody shall use:** do not give their permission.
- **What runs now:** `/plot debug` shows areas with their plots, works that wait, run or have failed, what is awake, how many plots are due, and whether everything is saved.
- **Old plots:** `enabled-components.plot-expiry = true` and `[auto-clear-defaults]`. By default staff decide about each one on entering it; `/plot list expired` shows all of them first. With `confirmation = false` they are deleted by themselves. `threshold` spares plots on which much was built: `/plot debugexec analyze` in some plots shows which number tells them from empty ones.
- **Many plots at once:** `/plot purge owner:Kim`, with `clear:true` also their ground. It names them and asks before.
- **A world that has become too large:** `/plot condense plotworld info 20` says how many plots lie outside of a radius of 20 plots around 0;0, `start` instead of `info` moves them to free places inside. Tell your players: a plot has another id afterwards.
- **Making its files smaller:** `/plot trim plotworld` removes all chunks no claimed plot needs, after a question. They are made again when somebody comes. **What was built on free plots and roads there is gone for good,** also what beings and chests held, and SoulPlots makes no backup of it: make one of the world before.
  - It needs a Soulshale that lets plugins remove chunks from worlds of their own (`soulshale.trim` 1.2), and the WASM build two [grants](#grants-for-the-wasm-build). On any other it says so and changes nothing. At least 1 GiB of the disk has to be free.
  - Chunks a claimed plot touches stay whole, also with the free ground in them, and so do loaded ones; the last message counts those. `/plot trim plotworld regenerate` makes that ground anew as well.
  - It goes on beside the game and slows down while ticks are slow; the command typed again shows how far it is. To end it, restart the server: what is removed stays removed, and the command goes on with the rest. The same after a crash.
  - After `condense` it is worth the most: the places the plots have left are then free.
  - In worlds with a landscape a chunk that is made again can have half a tree where it meets one that stayed.
- **Keeping its files small from the start:** `enabled-components.chunk-processor = true` and `auto-trim = true` in `[chunk-processor]`. Chunks that `/plot trim` would remove are then not written to the disk as long as they are as they were made: somebody can fly over a whole world, and none of its finished chunks is written. It works from new chunks on; `/plot trim` removes what is there already.
  - It needs a Soulshale with `soulshale.chunks` 1.16. On any other the console says once that the setting does nothing.
  - **What somebody changes there is saved** from the first change on, whoever makes it: players, commands, other plugins, SoulEdit, animals that walk in. The chunk is then written together with everything in it, like any other.
  - Worlds with a landscape (`augmented`) are saved as always.
- **Plot chat** is in the console, unless `chat.log-plotchat-to-console = false`.
