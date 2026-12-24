# SoulPlots

Plots for [Soulshale](https://soulshale.org) servers, as a native plugin written in Rust. It is meant to replace PlotSquared with the commands, flags and settings its users know; it is not connected to PlotSquared or IntellectualSites.

**State:** begun. The plugin makes plot worlds, protects plots, and has the commands to claim, find and share them and to set their flags. Claimed plots are not saved yet, and nothing changes their ground.

## Try a plot world

Write into `plugins/soulplots/worlds.toml`, start the server, and go there with `/execute in minecraft:plotworld run tp @s 0 64 0`:

```toml
[worlds.plotworld]
plot.size = 42
road.width = 7
```

## Build

You need [Rust](https://rustup.rs) (the toolchain of `rust-toolchain.toml` installs itself), git, bash and Python 3.11 or newer.

```sh
scripts/package.sh --native   # dist/soulplots.soul for this system
scripts/server.py run         # a test server with the plugin
```

## Develop

```sh
scripts/quick-check.sh        # before every push; needs cargo-deny (cargo install --locked cargo-deny)
scripts/check.sh              # everything, with both packages
scripts/server.py test        # both builds on a real server
```

- [Changing over from PlotSquared](docs/from-plotsquared.md): step by step, and what is different
- [Conventions](docs/CONVENTIONS.md): the rules for code, texts and changes
- [Architecture](docs/architecture.md): crates, how a decision is made, how something new is added
- [Specification](docs/specification.md): what every command, flag and setting does
- [Reference](docs/reference.md): the commands, permissions and settings there are
- [For developers](docs/for-developers.md): what other plugins can ask, read and hear
- [Known tricks](docs/known-tricks.md): how players got around protection, and what SoulPlots does about it

| Crate | Holds |
|---|---|
| `soulplots-core` | plots, rules, the ground, settings, files; knows no server |
| `soulplots-commands` | the commands; knows no server |
| `soulplots` | the plugin |

What protects places comes from [SoulKit](https://github.com/hthoene/SoulKit), the engine that changes the ground from [SoulEdit](https://github.com/hthoene/SoulEdit), as libraries: neither SoulGuard nor SoulEdit has to be on the server.

## Licence

[Apache License 2.0](LICENSE). SoulPlots is not affiliated with Mojang, Microsoft or IntellectualSites.
