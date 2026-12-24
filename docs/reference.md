<!-- Written from the code by a test, see its end for how. Do not edit. -->

# Reference

Every command, permission and setting of SoulPlots. How they work together is in the
[specification](specification.md).

`<name>` has to be typed, `[name]` can be left out, `[name=2]` counts as 2 then, and of `[name…]`
there can be several.

## Finding and visiting

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`, `/plotsquared`, `/p2`, `/ps`, `/2`, `/plotme`.

### `/plot plugin`

Shows version and origin of SoulPlots.

- Also: `/plot version`
- Permission: `soulplots.use`

## Permissions

As shipped nobody has any of them by themselves. "operators" holds only with
`op-permissions = true`.

| Permission | Default | Allows |
|---|---|---|
| `soulplots.use` | operators | `/plot plugin` |

## Settings

They are in `plugins/soulplots/config.toml`.

SoulPlots' settings. A wrong value is reported with its line, and its default stays in force.

| Setting | Default | What it does |
|---|---|---|
| `op-permissions` | `false` | Whether operators have all permissions of SoulPlots as long as a plugin for permissions says nothing about them. false: they need them like everybody else. Takes effect after a restart. |

### `[commands]`

| Setting | Default | What it does |
|---|---|---|
| `familiar-names` | `true` | Whether /plot also answers to the other names players know from elsewhere: /plots, /p, /plotsquared, /p2, /ps, /2 and /plotme. A name another plugin has already taken stays with it. Takes effect after a restart. |

### `[colors]`

The colours of messages: black, dark_blue, dark_green, dark_aqua, dark_red, dark_purple, gold, gray, dark_gray, blue, green, aqua, red, light_purple, yellow, white, any other as "#ffaa00", or "none" for the colour of the message around it. With " bold" behind it the text is bold, such as "red bold".

| Setting | Default | What it does |
|---|---|---|
| `text` | `"gray"` | Plain sentences. |
| `hint` | `"gray"` | Hints and explanations. |
| `done` | `"dark_aqua"` | What a command has changed, and the names of switches. |
| `error` | `"red"` | Refusals and mistakes. |
| `value` | `"gold"` | Values: plots, players, amounts, permissions. |
| `name` | `"gold"` | Names in lists, most of them to click on. |
| `command` | `"gold"` | Commands a message offers to type or click. |
| `heading` | `"gold"` | Titles of lists. |
| `frame` | `"dark_gray"` | Lines, dashes and brackets of lists and help. "none" leaves out the lines beside a title. |

---

Written with `UPDATE_REFERENCE=1 cargo test --package=soulplots-commands reference`.
