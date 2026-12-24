# Changelog

Versions follow [SemVer](https://semver.org); below 1.0 a breaking change raises the middle number.

## 0.1.0 (not released yet)

- `/plot plugin` (`version`) shows version, build, server and origin. `/plot` is also `/soulplots` and, unless `commands.familiar-names` is false, `/plots`, `/p`, `/plotsquared`, `/p2`, `/ps`, `/2` and `/plotme`.
- As in PlotSquared, operators have no permission by themselves; `op-permissions = true` changes that.
- Plot worlds: every section `[worlds.<name>]` in `worlds.toml` is a world of plots, roads and walls, made or loaded at the start. Size, heights, blocks and biome are settings with PlotSquared's defaults. A world can also name the generator itself, `plugin:soulplots` or `plugin:soulplots:<name>`.
- The colours of messages are PlotSquared's; the section `colors` in `config.toml` changes them.
