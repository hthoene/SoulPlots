# Changelog

Versions follow [SemVer](https://semver.org); below 1.0 a breaking change raises the middle number.

## 0.1.0 (not released yet)

- `/plot plugin` (`version`) shows version, build, server and origin. `/plot` is also `/soulplots` and, unless `commands.familiar-names` is false, `/plots`, `/p`, `/plotsquared`, `/p2`, `/ps`, `/2` and `/plotme`.
- As in PlotSquared, operators have no permission by themselves; `op-permissions = true` changes that.
- Plot worlds: every section `[worlds.<name>]` in `worlds.toml` is a world of plots, roads and walls, made or loaded at the start. Size, heights, blocks and biome are settings with PlotSquared's defaults. A world can also name the generator itself, `plugin:soulplots` or `plugin:soulplots:<name>`.
- The colours of messages are PlotSquared's; the section `colors` in `config.toml` changes them.
- Plots are protected: whoever breaks, places or uses something needs a right to the plot, a flag that permits it, or a permission such as `soulplots.admin.build.other`. A refusal names the missing permission in the chat; the same text comes again after `messages.repeat-after-ms` at the earliest.
- SoulEdit and other plugins that ask the server learn where plots refuse something.
