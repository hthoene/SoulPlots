# Changing over from PlotSquared

SoulPlots takes over areas, plots, settings and schematics from PlotSquared's folder. The commands, flags and settings have the names you know; permissions begin with `soulplots` instead of `plots`. Tried with PlotSquared 7.6.1.

**Stay with PlotSquared for now if** you

- have Java plugins that need it, such as HoloPlots or Plot2Dynmap: **they do not find PlotSquared with SoulPlots**, because it is not a Java plugin and does not imitate one,
- depend on something that is [not there yet](#not-there-yet).

- [Step by step](#step-by-step)
- [The ground](#the-ground)
- [What is not taken over](#what-is-not-taken-over)
- [Commands](#commands)
- [Flags](#flags)
- [Permissions](#permissions)
- [Settings](#settings)
- [What is different](#what-is-different)
- [Not there yet](#not-there-yet)
- [Left out for good](#left-out-for-good)

## Step by step

1. Make a backup of the server.
2. If your plots are in MySQL, let PlotSquared write them into a file first: `/plot database sqlite`. SoulPlots reads files only.
3. Stop the server in the ordinary way, and move it to Soulshale as [its guide](https://soulshale.org) says. Take `PlotSquared.jar` out of `plugins/`, but **leave the folder `plugins/PlotSquared`**. Put `soulplots.soul` into `plugins/`.
4. Start it and type `/plot import -n`. This only shows what would come over and what would not. Look at the plots it names with their members: do the right players have the right rights?
5. Type `/plot import`. It writes everything down, and the next start puts it into its place. The old folder is never changed. What is lost is named with area, plot and reason, in full in `plugins/soulplots/import-report.txt`.
6. Restart. The worlds are loaded, and each area is [compared](#the-ground) with its old roads.
7. Give the [permissions](#permissions). Then walk around as a player without them and try some plots.

If the server is killed in between, nothing is half there: the next start brings either nothing or everything.

| Situation | What to do |
|---|---|
| The console says that a world has another generator | allow the change for this world, `/soulshale config set worlds.minecraft:<world>.generation.switch true`, and start again |
| There are plots in SoulPlots already | the import refuses; `-f` adds the missing ones and replaces none |
| The old folder is somewhere else | name it: `/plot import <folder>` |
| The database "still has a file beside it" | PlotSquared was killed while it wrote. Start the old server once more and stop it |
| You only have a `worlds.yml`, such as one from a guide | put it into `plugins/soulplots` and type `/plot import areas <file>` |
| Something in the settings here differs from the default already | it stays, and the list says what PlotSquared had |

## The ground

What you and your players have built stays as it is. Areas inside of a world count only where they lie; that world keeps its generator. Only chunks nobody has visited, and plots that are cleared or given up, are made anew, and they have to fit. After the start SoulPlots compares some old roads and walls with what it would make. If they look different, the console says so, and **clearing, giving up, joining, unlinking and moving plots and making roads is refused in this area.** Mostly the settings in `worlds.toml` differ from those the world was made with: mend them and start again. If it is meant to be so, type `/plot import agree <area>`.

## What is not taken over

| What | Why |
|---|---|
| Plots in MySQL | see step 2 |
| Backups of plots | are in `/plot backup list` of the plots that come over, as long as they belong to the same player |
| Areas of the type `AUGMENTED`, and `PARTIAL` ones with the terrain `ORE` or `ROAD` | not there yet; their plots are left out and named |
| `components.yml` | not taken over: describe your blocks in `components.toml` |
| `templates/` | not taken over: how PlotSquared packs them is not documented. Export the areas here again |
| Rules of `auto-clear` with a `threshold` | SoulPlots counts blocks in its own way, so the same number can spare other plots. The rule keeps threshold and weights, but staff are asked about each plot. `/plot debugexec analyze` shows the numbers |
| Language files | the texts are SoulPlots' own |
| `user_cache.db` | names come from the server |

Flags SoulPlots does not know, such as those other plugins have added, are kept and do nothing. If the parts of a merged plot differ in members or flags, those of its first plot count. A player who was trusted and denied is denied. The server's own plots keep no owner with rights.

## Commands

`/plot`, `/plots` and `/p` work as before, and so do the short forms such as `/p h` or `/p v`. Only `/plotsquared`, `/p2`, `/ps`, `/2` and `/plotme` do not exist: type `/plot` or `/p`. The [reference](reference.md) has every command with its arguments and other names.

| PlotSquared | SoulPlots |
|---|---|
| `claim`, `auto`, `buy`, `delete`, `setowner`, `grant` | the same |
| `trust`, `add`, `deny`, `remove`, `kick`, `leave` | the same |
| `info`, `list`, `visit`, `home`, `middle`, `near`, `caps`, `help` | the same |
| `flag`, `alias`, `desc`, `sethome`, `setbiome`, `set`, `toggle`, `done`, `continue` | the same |
| `clear`, `copy`, `move`, `swap`, `merge`, `unlink`, `confirm` | the same |
| `rate`, `like`, `dislike`, `comment`, `inbox` | the same |
| `schematic`, `backup`, `createroadschematic`, `debugroadregen` | the same |
| `cluster` | the same commands; plots stay their owners', also of players who are kicked from the cluster. In a world without plots, make an area first: `/plot area create world:name` |
| `regenallroads` | the same, and `regenallroads stop` |
| `download` | writes a file into a folder of your server and uploads nothing; `world` as well |
| `setup`, `area create`, `single`, `list`, `info`, `tp`, `regen` | the same, without a restart |
| `components`, `music` | the same |
| `purge`, `reload`, `debugallowunsafe` | the same |
| `condense` | the same, also for merged plots, and it goes on after a restart |
| none | `import`, `import areas`, `import agree`: [step by step](#step-by-step) |
| `debug` | also shows works and what is awake |
| `database` | `export`, `backup` and `check` instead of `sqlite` and `mysql` |
| `template` | the same, but a template is a folder, and those of PlotSquared cannot be read |
| `trim` | asks before, goes on beside the game, and only for worlds that consist of plots. It needs `soulshale.trim` 1.2 and says so on a Soulshale without it |
| `target` | [not there yet](#not-there-yet) |
| `save`, `load`, scripts of `debugexec`, `debugpaste`, `uuidconvert` and other tools of its developers | [left out](#left-out-for-good) |

## Flags

All flags have the same names, values and defaults: [the list](reference.md#flags). Different are only these:

| Flag | Here |
|---|---|
| `use`, `break`, `place` | `*` is refused with a hint. PlotSquared stores it as `air`, which does nothing |
| `blocked-cmds` | knows all names of `/plot`, but of other plugins' commands only the one you write |
| `hanging-interact`, `sleep`, `fire-spread` | do not exist; PlotSquared has removed them, too |

Flags SoulPlots does not know are kept by the import and do nothing.

## Permissions

SoulPlots does not read `plots.*`. **Put `soulplots` in place of `plots`; the rest stays as it was.** In LuckPerms, for example, `/lp group default permission set soulplots.plot.5 true`.

| PlotSquared | SoulPlots |
|---|---|
| `plots.claim`, `plots.auto` and so on for each command | `soulplots.claim`, `soulplots.auto` |
| `plots.plot.<n>`, `plots.merge.<n>`, `plots.trust.<n>`, `plots.add.<n>`, `plots.deny.<n>` | `soulplots.plot.<n>` and so on; without a number the limit is 0, as before |
| `plots.set.<component>` | `soulplots.set.<component>` |
| `plots.set.flag.<flag>.<value>` | `soulplots.set.flag.<flag>.<value>` together with `soulplots.set.flag.<flag>` |
| `plots.visit.owned`, `.shared`, `.other`, `.unowned` | `soulplots.visit.owned` and so on |
| `plots.list.<filter>`, `plots.inbox.<right>.<box>` | `soulplots.list.<filter>`, `soulplots.inbox.<right>.<box>` |
| `plots.admin`, `plots.admin.command.<command>` | `soulplots.admin`, `soulplots.admin.command.<command>` |
| `plots.admin.build.<place>`, `.destroy.<place>`, `.interact.<place>` | the same behind `soulplots`; each works alone, while PlotSquared's `build.other` and `destroy.other` also need `interact.other` |
| `plots.worldedit.bypass`, `plots.gamemode.bypass` | `soulplots.worldedit.bypass`, `soulplots.gamemode.bypass` |
| `plots.set.owner` | `soulplots.admin.command.setowner`, also for one's own plot |
| `comments.notifications.enabled` | `soulplots.comments.notifications.enabled` |
| none: holders of `plots.*` are not asked and pay nothing | `soulplots.confirm.bypass`, `soulplots.admin.economy.bypass`; `soulplots.*` contains both |
| `plots.permpack.basic`, `.basicflags`, `.basicinbox` | not there yet: give the [list for players](for-operators.md#a-set-for-players) |

Operators have no permission by themselves, as with PlotSquared. `op-permissions = true` in `config.toml` changes that. All permissions with what they allow: [reference](reference.md#permissions).

## Settings

| PlotSquared | SoulPlots |
|---|---|
| `config/settings.yml` | `config.toml`, with the same sections and names |
| `config/worlds.yml` | `worlds.toml`, the same. A section needs only what differs from `[area-defaults]` in `config.toml`. An area inside of a world, `yard-1;1-6;6` below `world`, is `[worlds."world:yard"]` with `generator.min` and `generator.max` |
| `config/components.yml` | `components.toml`. Each entry gets a name from the one in the menu, with a number in front if the order needs it. Permissions that begin with `plots.` begin with `soulplots.` |
| `config/storage.yml`, `storage.db`, MySQL | none: plots are in [`plots.log`](for-operators.md#the-plots-plotslog) |
| `schematics/`, `GEN_ROAD_SCHEMATIC` | the same folder below `plugins/soulplots` |
| `timeformat.date-format` | `timeformat.time-format` |
| language files | `lang/<language>.json`, with texts of our own |

The import takes these files over. A setting that differs from the default and has no meaning here is named with the reason.

**Without a counterpart in `config.toml`:**

| Settings | Why |
|---|---|
| `platform`, `debug`, `updatechecker`, `update-notifications` | nothing to choose; versions come with Soulshale |
| `uuid.*`, `extended-username-completion` | the server knows its players |
| `fawe-components`, `queue.lighting-mode`, `queue.update-edges`, `queue.initial-batch-size` | there is one way of writing blocks, the quick one, and light is always right |
| `enabled-components.database`, `events`, `commands` | SoulPlots does not work without them |
| `use-mvdwapi`, `web`, `tab-completions`; in `paper-components`: `paper-listeners`, `player-projectile`, `async-tab-completion`, `tile-entity-check` | belong to other plugins, a service that has ended, or Paper |
| `database-purger` | the storage has no entries without a plot |
| `arkitektonika` | downloads stay on your server: `downloads.address` |
| `chat.click-event-actions-to-remove` | clicks in texts of players never work |

New here are `op-permissions`, `commands`, `messages`, `colors`, `comments`, `storage`, `paths.downloads`, `downloads`, `forcefield`, `backup.keep-deleted-hours`, `schematics.max-megabytes`, `schematics.upgrade-megabytes`, `enabled-components.kill-road-interval-ticks`, and `road.offset` and `strict` of an area: [reference](reference.md#settings).

## What is different

Everything else is meant to work as you know it. If something does not, please [tell us](https://github.com/hthoene/SoulPlots/issues).

**So that nothing gets lost**

| Difference | Reason |
|---|---|
| Plots that cannot be read close all areas | otherwise plots would look free, and strangers could claim and clear them |
| A copy of all plots every day, the last seven are kept | |
| Clearing, merging, copying, moving and swapping go on after a restart | no half plots |
| Merged plots have backups as well | |
| Admins can bring back a deleted plot for 24 hours | `backup.keep-deleted-hours` |
| `unlink` says how many blocks on the former road will go, and makes a backup | |
| Expiry leaves out plots whose owner's last visit nobody knows | after moving to another server every plot would count as expired |
| A mistake in `auto-clear` switches expiry off | plots would go that were meant to stay |
| `ban-deleter` asks staff on entering the plot | a ban can be a mistake and is often lifted |
| `purge` asks everybody, and leaves merged plots that also belong to somebody else | it is about many plots of others |
| With prices on and no plugin that keeps money, buying is refused | plots would be free whenever that plugin does not start |
| Payments are written down first, and the console names those a crash has interrupted | |
| The game mode of an area ends when one leaves it | nobody takes creative mode into another world |

**For speed**

| Difference | Reason |
|---|---|
| Nobody waits for a chunk: the plot is one's own at once, wall and sign follow | loading chunks within a tick can hold up the server for seconds |
| Works take at most 10 ms of a tick instead of 30 | a tick has 50 ms for everything; `queue.max-iteration-time` |
| Beings are counted for a cap when something new wants to appear, and the count holds for up to 30 seconds | beings that walk in can take a plot over its cap for that time |
| Mixtures of blocks depend on the place, not on chance | a chunk that is made anew looks the same |
| `regenallroads` asks first, goes region by region and survives a restart | |

**Other reasons**

| Difference | Reason |
|---|---|
| No `/plotsquared`, `/p2`, `/ps`, `/2` and `/plotme`: type `/plot`, `/p` or `/soulplots` | SoulPlots goes by its own name |
| Permissions are called `soulplots.*` | it is a plugin of its own |
| Settings in TOML instead of YAML | a mistake is named with its line, and all our plugins share one way |
| No MySQL, and no commands to convert databases | no server beside the server that can fail |
| Downloads are files on your server | the web service belongs to the makers of PlotSquared, and builds do not leave your server unasked |
| `auto` with several plots takes no schematic | none has their size |
| At most 100 comments in a box | anybody could fill the disk; `comments.max-per-box` |
| `soulplots.worldedit.bypass` lifts only what holds for SoulEdit and not by hand: being added, and `no-worldedit`. For plots of others and roads one needs `soulplots.admin.build.other`, `.road` and so on as well | Soulshale's contract lets no plugin permit tools more than hands |
| No WorldEdit command is forbidden, and no edit limited | SoulEdit has limits of its own |
| `%plotsquared_server_plot_count%` instead of `%server_plot_count%` | a name in front belongs to one plugin, and `server` would be taken from all others. All other placeholders keep their names |
| `deny-exit` does not hold back commands and other plugins | staff could not help otherwise |
| Forbidden blocks for `/plot set` are given as tags | the same effect, also for new versions of the game |
| `strict`: three switches for gaps PlotSquared leaves open, both off | [stricter than PlotSquared](for-operators.md#stricter-than-plotsquared) |

The [specification](specification.md#25-differences-from-the-original) has all of it in detail.

## Not there yet

| What | State |
|---|---|
| `chunk-processor` for edits with SoulEdit | later; until then `max-block-entities` of SoulEdit limits each edit |
| The settings `worldedit-restrictions`, `per-user-locale` and `default-locale` in `enabled-components`, `always-show-explosions` and `scientific` in `general`, `creature-spawn`, `spawner-spawn` and `cancel-chunk-spawn` in `paper-components` | later. Until then everybody reads the language of their client where there is a file for it |
| `soulplots.permpack.*` | wait for Soulshale: a permission that is denied cannot be told from one nobody has set |
| `/plot target` | waits for Soulshale: a compass for a single player |
| `auto-trim` | waits for Soulshale: keeping single chunks from being saved. `/plot trim` does the same afterwards |
| Plots laid over a world of another generator (`augmented`), terrain `road` and `ore` | wait for Soulshale: the untouched ground of such a world |
| A WASM package | waits for Soulshale: such plugins cannot make worlds |

What works only in part on the present Soulshale: [known limits](for-operators.md#known-limits).

## Left out for good

| What | Why |
|---|---|
| MySQL | see above |
| `/plot save`, `/plot load`, `web` | belong to a web interface PlotSquared has given up |
| `/plot debugexec` with scripts, `allcmd`, `addcmd`, `remove-flag` | run scripts inside of the plugin. `analyze` and `calibrate-analysis` are there |
| `/plot uuidconvert` | players are kept by the id the server gives them; the ids of another mode would have to be asked for at a foreign service |
| `/plot debugpaste` | sends settings to a foreign server |
| `debugsavetest`, `debugloadtest`, `debugimportworlds`, `relight`, `toggle debug` | tools for the developers of PlotSquared |
| Import from PlotMe | PlotSquared has dropped it, too |
