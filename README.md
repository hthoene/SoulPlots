# SoulPlots

Plots for [Soulshale](https://soulshale.org) servers, as a native plugin written in Rust. It replaces PlotSquared with the commands, flags and settings its users know, and takes over existing plots. It is not connected to PlotSquared or IntellectualSites.

> [!WARNING]
> **SoulPlots is still very untested, and its further development is not guaranteed.** It was made so that Soulshale servers have a replacement for an important plugin, PlotSquared. If somebody makes a better fork, that fork could become the new standard.

- **Plot worlds** with plots, roads and walls of any size and any blocks, or with roads from a schematic.
- **Players claim plots,** build alone or with friends, join plots, and keep out whom they do not want.
- **Flags** say for each plot what strangers may do and what happens there: doors and buttons, fighting, mobs, redstone, fluids, growth, game mode, time, weather, music, greetings and more.
- **Clear, copy, move, swap, merge** without holding up the server. A backup is made before anything is cleared, and work that a crash has cut off goes on by itself.
- **Schematics, ratings, comments, plot chat, prices** and plots that expire when their owners stay away.
- **Nothing is protected by halves:** pistons, water, explosions, hoppers, mobs and players' edits with SoulEdit end at the edge of the plot.

**State:** getting ready for the first release, 0.1.0; there is none yet. [What is not there yet](docs/from-plotsquared.md#not-there-yet)

**Java plugins that need PlotSquared** do not find it with SoulPlots. More in [changing over from PlotSquared](docs/from-plotsquared.md).

## Install

This state of SoulPlots needs a build of [Soulshale's `dev` branch](https://github.com/hthoene/soulshale/tree/dev) from commit `7a8447e8f` (2026-12-24) on, until the next beta is out. **It does not start on 0.1.0-beta.38.** Of the [dev builds](https://github.com/hthoene/soulshale/releases) take one that is newer than `dev-20261224-0000`. It runs on Linux and macOS (x86_64 and ARM64) and on Windows (x86_64).

Copy `soulplots.soul` into `plugins/` and restart the server.

There is no WASM package: such plugins cannot make worlds yet. Read the [known limits](docs/for-operators.md#known-limits).

## First steps

After the first start `plugins/soulplots` holds `config.toml` and `worlds.toml`.

1. **Make a plot world:** write this at the end of `worlds.toml`. A plot has 42 × 42 blocks then, a road 7.

   ```toml
   [worlds.plotworld]
   plot.size = 42
   road.width = 7
   ```

2. **Give yourself the permissions.** Operators have none by themselves, as with PlotSquared. Without a plugin for permissions set `op-permissions = true` in `config.toml`.
3. **Restart the server.** The world is made.
4. **Claim a plot:** `/plot auto` finds a free one and takes you there. You arrive on the road in front of it; go south over the wall, or type `/plot middle` once you are on the plot.
5. **Let others in:** on your plot, `/plot trust Ben` lets Ben build at any time, `/plot add Ben` only while you are online. Everybody else can only look. `/plot deny Ben` keeps Ben out.
6. **Allow something:** `/plot flag set use #buttons` opens buttons to everybody, `/plot flag set greeting Welcome!` greets. `/plot flag list` shows all flags.
7. **Start over:** `/plot clear` puts the ground back, `/plot backup load 1` brings back what was there. Players are asked before and agree with `/plot confirm`; whoever has all permissions, as you now, is **not** asked.

`/plot setup` makes further plot worlds without a restart, one question after the other, and `/plot area create world:town` puts plots into a part of an ordinary world. `/plot area single shop` makes one plot of what you have selected with SoulEdit and leaves what stands there.

Players need permissions, too, such as `soulplots.plot.2` for two plots: [a set for players](docs/for-operators.md#a-set-for-players). `/plot help` lists what you can do.

## More

| | |
|---|---|
| [Reference](docs/reference.md) | all commands, permissions, flags, placeholders and settings |
| [Changing over from PlotSquared](docs/from-plotsquared.md) | step by step, permissions, settings, what is different and what is missing |
| [For server operators](docs/for-operators.md) | who may do what, storage, damaged files, backups, SoulEdit and SoulGuard, known limits |
| [For developers](docs/for-developers.md) | what other plugins can ask, read and hear |
| [For authors of other plugins](docs/api.md) | reading, claiming, changing and working on plots, and flags of their own, from Rust, WASM or Java |
| [Known tricks](docs/known-tricks.md) | how players got around protection, and what SoulPlots does about it |

Settings are in `plugins/soulplots/config.toml`, those of single worlds in `worlds.toml`, each with its default and what it does. To change a text or add a language, put it into `plugins/soulplots/lang/<language>.json`. `/plot reload` reads all of it again.

## Build

You need [Rust](https://rustup.rs) (the toolchain of `rust-toolchain.toml` installs itself), git, bash and Python 3.11 or newer.

```sh
scripts/package.sh --native   # dist/soulplots.soul for this system
scripts/release.sh            # dist/release/: for all systems, licences, checksums, notes (Linux)
scripts/server.py run         # a test server with the plugin
```

## Develop

```sh
scripts/quick-check.sh        # before every push; needs cargo-deny (cargo install --locked cargo-deny)
scripts/check.sh              # everything, with both packages
scripts/server.py test        # both builds on a real server
scripts/server.py tricks      # the known tricks one by one, on a real server
scripts/server.py costs       # what plots cost a server
scripts/interface.py          # the interface for other plugins, with examples/market
```

- [Conventions](docs/CONVENTIONS.md): the rules for code, texts and changes
- [Architecture](docs/architecture.md): crates, how a decision is made, how something new is added
- [Specification](docs/specification.md): what every command, flag and setting does

| Crate | Holds |
|---|---|
| `soulplots-core` | plots, rules, the ground, settings, files; knows no server |
| `soulplots-commands` | the commands; knows no server |
| `soulplots-api` | for other plugins: the functions and events of SoulPlots, and flags of their own |
| `soulplots` | the plugin |

What protects places comes from [SoulKit](https://github.com/hthoene/SoulKit), the engine that changes the ground from [SoulEdit](https://github.com/hthoene/SoulEdit), as libraries: neither SoulGuard nor SoulEdit has to be on the server.

A new command is one file in `crates/soulplots-commands/src/<area>/`, its name in the list of that folder, and its texts in `lang/<area>/en_us.json`. [How a flag, a setting or another part is added](docs/architecture.md#128-growing-how-something-new-is-added). `UPDATE_REFERENCE=1 cargo test --package=soulplots-commands reference` writes `docs/reference.md` again; the check fails while it is out of date.

## Licence

[Apache License 2.0](LICENSE). SoulPlots is not affiliated with Mojang, Microsoft, IntellectualSites or any other plugin for plots.
