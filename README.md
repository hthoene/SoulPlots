<p align="center">
  <img src="docs/assets/logo.svg" width="112" alt="SoulPlots logo">
</p>

<h1 align="center">SoulPlots</h1>

<p align="center">
  <b>Plots for Soulshale servers.</b><br>
  Worlds in which every player gets a place of their own, in a native plugin written in Rust. Takes over existing plots.
</p>

<p align="center">
  <a href="https://github.com/hthoene/SoulPlots/releases"><img src="https://img.shields.io/github/v/release/hthoene/SoulPlots?sort=semver&label=release&color=e2ac3f" alt="Latest release"></a>
  <a href="https://github.com/hthoene/soulshale/releases"><img src="https://img.shields.io/badge/Soulshale-0.1.0--beta.42%20or%20newer-e2ac3f" alt="Needs Soulshale 0.1.0-beta.42 or newer"></a>
  <img src="https://img.shields.io/badge/Minecraft-26.4.1-62b47a" alt="Minecraft 26.4.1">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License: Apache 2.0"></a>
</p>

<p align="center">
  <a href="https://soulshale.org"><img src="https://img.shields.io/badge/website-soulshale.org-e2ac3f" alt="Website of Soulshale"></a>
  <a href="docs/reference.md"><img src="https://img.shields.io/badge/docs-in%20this%20repository-e2ac3f" alt="Documentation"></a>
  <a href="https://discord.soulshale.org"><img src="https://img.shields.io/badge/Discord-join-5865f2?logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <a href="#what-it-does">What it does</a> ·
  <a href="#install">Install</a> ·
  <a href="#first-steps">First steps</a> ·
  <a href="#speed">Speed</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#help">Help</a>
</p>

> [!WARNING]
> **SoulPlots is still very untested, and its further development is not guaranteed.** It was made so that Soulshale servers have a replacement for an important plugin, PlotSquared. If somebody makes a better fork, that fork could become the new standard.

> **Built with AI.** SoulPlots is developed with AI. A person decides what is built and what is released, and every change has to pass the automatic checks first.

## What it does

A plot world is divided into squares with roads between them. Players claim a square, build on it, and decide who else may. SoulPlots replaces PlotSquared with the commands, flags and settings its users know, but is not connected to it or to IntellectualSites.

```text
/plot auto
SoulPlots » Plot 3;-1 is yours now.
```

- **Plot worlds** with plots, roads and walls of any size and any blocks, or with roads from a schematic.
- **Players claim plots,** build alone or with friends, join plots, and keep out whom they do not want.
- **Nothing is protected by halves:** pistons, water, explosions, hoppers, mobs and players' edits with SoulEdit end at the edge of the plot.
- **Clear, copy, move, swap, merge** without holding up the server. A backup is made before anything is cleared, and work that a crash has cut off goes on by itself.
- **Flags** say for each plot what strangers may do and what happens there: doors and buttons, fighting, mobs, redstone, fluids, growth, game mode, time, weather, music, greetings and more.
- **Schematics, ratings, comments, plot chat, prices** and plots that expire when their owners stay away.

### Good to know

| What | How it is |
|---|---|
| **Not there yet** | some rare commands and settings: [the whole list](docs/from-plotsquared.md#not-there-yet) |
| **After a crash of the server** | part of a plot whose backup was just brought back can be missing: [known limits](docs/for-operators.md#known-limits) |
| **Java plugins that need PlotSquared** | do not find it with SoulPlots: [changing over](docs/from-plotsquared.md) |

## Install

1. Check that the server is [Soulshale](https://github.com/hthoene/soulshale/releases) 0.1.0-beta.42 or newer; SoulPlots does not start on 0.1.0-beta.41.
2. Download one package from the [releases](https://github.com/hthoene/SoulPlots/releases), copy it into its folder and restart the server.

| Package | Folder | What it is |
|---|---|---|
| `soulplots.soul` | `plugins/` | **The one to take.** Everything, at full speed |
| `soulplots.wasm` | `plugins/wasm/` | WebAssembly, in a sandbox. Slower, no roads in a landscape, and it needs [grants](docs/for-operators.md#the-wasm-build) before it makes worlds |

Both run on Linux and macOS (x86_64 and ARM64) and on Windows (x86_64). The WASM build needs Soulshale 0.1.0-beta.44 or newer, which installs the WebAssembly layer by itself. [Changing from one to the other](docs/for-operators.md#the-wasm-build)

## First steps

After the first start `plugins/soulplots` (`plugins/wasm/soulplots` with the WASM build) holds `config.toml` and `worlds.toml`.

1. **Make a plot world:** write this at the end of `worlds.toml`. A plot has 42 × 42 blocks then, a road 7.

   ```toml
   [worlds.plotworld]
   plot.size = 42
   road.width = 7
   ```

2. **Give yourself the permissions.** Operators have none by themselves, as with PlotSquared. Without a plugin for permissions set `op-permissions = true` in `config.toml`.
3. **Restart the server.** The world is made. The WASM build needs `/wasm grant soulplots worlds.manage` before.
4. **Claim a plot:** `/plot auto` finds a free one and takes you there. You arrive on the road in front of it; go south over the wall, or type `/plot middle` once you are on the plot.
5. **Let others in:** on your plot, `/plot trust Ben` lets Ben build at any time, `/plot add Ben` only while you are online. Everybody else can only look. `/plot deny Ben` keeps Ben out.
6. **Allow something:** `/plot flag set use #buttons` opens buttons to everybody, `/plot flag set greeting Welcome!` greets. `/plot flag list` shows all flags.
7. **Start over:** `/plot clear` puts the ground back, `/plot backup load 1` brings back what was there. Players are asked before and agree with `/plot confirm`; whoever has all permissions, as you now, is **not** asked.

Players need permissions, too, such as `soulplots.plot.2` for two plots: [a set for players](docs/for-operators.md#a-set-for-players). `/plot help` lists what you can do.

**More plot worlds:** `/plot setup` makes them without a restart, one question after the other. `/plot area create world:town` puts plots into a part of an ordinary world. `/plot area single shop` makes one plot of what you have selected with SoulEdit and leaves what stands there.

**Settings** are in `plugins/soulplots/config.toml`, those of single worlds in `worlds.toml`, each with its default and what it does. To change a text or add a language, put it into `plugins/soulplots/lang/<language>.json`. `/plot reload` reads all of it again.

## Speed

| What | Measured |
|---|---:|
| Clear a plot of 42 × 42, built 18 blocks high | **0.5 to 0.8 s** |
| Merge two plots | about 0.3 s |
| Memory for 100,000 plots with three members and three flags each | 25 MB |

<sub>24 Dec 2026, Soulshale 0.1.0-beta.38, on a busy machine, so the times are upper bounds. [All targets and conditions](docs/architecture.md#138-the-whole-server-pl18).</sub>

## Documentation

| Page | What is in it |
|---|---|
| [Reference](docs/reference.md) | All commands, permissions, flags, placeholders and settings |
| [Changing over from PlotSquared](docs/from-plotsquared.md) | Step by step, permissions, settings, what is different and what is missing |
| [For server operators](docs/for-operators.md) | Who may do what, storage, damaged files, backups, SoulEdit and SoulGuard, known limits |
| [Known tricks](docs/known-tricks.md) | How players got around protection, and what SoulPlots does about it |
| [For developers](docs/for-developers.md) | What other plugins can ask, read and hear |
| [For authors of other plugins](docs/api.md) | Reading, claiming, changing and working on plots, and flags of their own, from Rust, WASM or Java |
| [Changelog](CHANGELOG.md) | What each version has brought |

These pages describe `main`.

## More for your server

| | Plugin | What it brings |
|---|---|---|
| <img src="https://raw.githubusercontent.com/hthoene/SoulEdit/main/docs/assets/logo.svg" width="32" alt=""> | [SoulEdit](https://github.com/hthoene/SoulEdit) | World editing: selections, brushes, schematics and undo |
| <img src="https://raw.githubusercontent.com/hthoene/SoulGuard/main/docs/assets/logo.svg" width="32" alt=""> | [SoulGuard](https://github.com/hthoene/SoulGuard) | Region protection: who may build, use and fight where |
| <img src="https://raw.githubusercontent.com/hthoene/SoulWorlds/main/docs/assets/logo.svg" width="32" alt=""> | [SoulWorlds](https://github.com/hthoene/SoulWorlds) | Many worlds on one server, with portals and separate inventories |
| <img src="https://raw.githubusercontent.com/hthoene/SoulMCP/main/docs/assets/logo.svg" width="32" alt=""> | [SoulMCP](https://github.com/hthoene/SoulMCP) | AI agents such as Claude Code and Codex look after your server, on your terms |
| <img src="https://raw.githubusercontent.com/hthoene/SoulPanel/main/docs/assets/logo.svg" width="32" alt=""> | [SoulPanel](https://github.com/hthoene/SoulPanel) | Set up your plugins in the browser: type a command, open the link |

All of them work alone and know each other. More plugins: [soulshale.org/plugins](https://soulshale.org/plugins).

## Help

- [Report a problem](https://github.com/hthoene/SoulPlots/issues) or tell us what is missing
- [Discord](https://discord.soulshale.org): questions and news about Soulshale and its plugins

## Developing SoulPlots

[Building and changing SoulPlots](docs/building.md) has the commands, the crates, and how something new is added. The [specification](docs/specification.md) says what every command, flag and setting does, the [architecture](docs/architecture.md) how a decision is made, and the [conventions](docs/CONVENTIONS.md) hold the rules for code, texts and changes.

What protects places comes from [SoulKit](https://github.com/hthoene/SoulKit), the engine that changes the ground from [SoulEdit](https://github.com/hthoene/SoulEdit), as libraries: neither SoulGuard nor SoulEdit has to be on the server.

## Licence

[Apache License 2.0](LICENSE). SoulPlots is not affiliated with Mojang, Microsoft, IntellectualSites or any other plugin for plots.
