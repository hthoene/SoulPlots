# Changing over from PlotSquared

SoulPlots takes over areas, plots, settings and schematics from PlotSquared's folder. The commands, flags and settings have the names you know; permissions begin with `soulplots` instead of `plots`. Tried with PlotSquared 7.6.1.

**Stay with PlotSquared for now if** you

- have Java plugins that need it: **they do not find PlotSquared with SoulPlots**, because it is not a Java plugin and does not imitate one,
- depend on something that is [not there yet](#not-there-yet).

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
| Backups of plots | not there yet; the old folder keeps them |
| Areas of the type `AUGMENTED`, and `PARTIAL` ones with the terrain `ORE` or `ROAD` | not there yet; their plots are left out and named |
| `templates/` | not there yet |
| The home of a cluster | clusters have none here |
| Rules of `auto-clear` with a `threshold` | SoulPlots cannot tell how much was built. Without that condition the rule would clear all old plots, so it is left out |
| Language files | the texts are SoulPlots' own |
| `user_cache.db` | names come from the server |

Flags SoulPlots does not know, such as those other plugins have added, are kept and do nothing. If the parts of a merged plot differ in members or flags, those of its first plot count. A player who was trusted and denied is denied. The server's own plots keep no owner with rights.

## Permissions

SoulPlots does not read `plots.*`. **Put `soulplots` in place of `plots`; the rest stays as it was,** numbers such as `plots.plot.5` included. In LuckPerms, for example, `/lp group default permission set soulplots.plot.5 true`. All permissions with what they allow: [reference](reference.md#permissions).

Operators have no permission by themselves, as with PlotSquared; `op-permissions = true` in `config.toml` changes that.

## Settings

| PlotSquared | SoulPlots |
|---|---|
| `config/settings.yml` | `config.toml`, with the same sections and names |
| `config/worlds.yml` | `worlds.toml`, the same. An area inside of a world, `yard-1;1-6;6` below `world`, is `[worlds."world:yard"]` with `generator.min` and `generator.max` |
| `config/components.yml` | `components.toml`. Each entry gets a name from the one in the menu, with a number in front if the order needs it. Permissions that begin with `plots.` begin with `soulplots.` |
| `config/storage.yml`, `storage.db` | none: plots are in `plots.log`, with a copy for each of the last days in `copies/` |
| `schematics/` | the same folder below `plugins/soulplots` |
| `timeformat.date-format` | `timeformat.time-format` |

Settings that have no meaning here are named with the reason. The [specification](specification.md#203-not-taken-over) has them all.

## Not there yet

What comes later, and what is different on purpose, is in the [specification](specification.md#25-differences-from-the-original).
