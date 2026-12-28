<!-- Written from the code by a test, see its end for how. Do not edit. -->

# The interface of SoulPlots

What other plugins can do with SoulPlots, for authors in any language. Plugins in Rust use the crate `soulplots-api`, whose documentation has an example; `examples/market` is a whole plugin. What works without these functions, such as asking whether a player may build, is in [SoulPlots for other plugins](for-developers.md).

Version 1.2. A plugin calls the functions of the interface `soulplots` as Soulshale's guide for calls between plugins describes it.

- **A plot is named by `area` and `plot`,** its id such as `3;-2`. Any part of a merged plot stands for the whole, and answers name the lowest one.
- **Everything answers at once,** from any thread, and what was changed is seen by the next call. Two things end later: a claim that costs money, which says so with `paying`, and [works](#works) on the ground.
- **A refusal** is an answer with the fields `refused` (a word), `text` (one sentence for a log) and sometimes more. Nothing has changed then. `not-found`: there is no such area, plot or flag, or nobody owns the plot that is to be changed. `not-loaded`: the world is not loaded. `closed`: the plots of the area are not read yet or have a mistake. `limit`: more than allowed. `offline`: the player is not in the game. `off`: the operator does not want it. For changes also `refused-by-plugin`: a handler of `soulplots:ask` has cancelled it; `exists`: the plot has an owner, or another plot has the name; `unreadable`: a value cannot be read; `busy`: work is running on the plot; `changed`: somebody else was faster, try again; `no-money`; `not-invited`: the plot lies in a closed cluster; `no-room`: no plot is free; `not-ready`: the server is still reading its blocks; `unfit`: it is not possible there; `failed`: something went wrong on the server; `conflict`: see [Changing only what you have seen](#changing-only-what-you-have-seen). If one field of a change is to blame, `field` names it, such as `flags.pvp`.
- **Unknown fields and wrong values** are mistakes in the calling plugin: the call fails, and its text names the field.
- **An answer has at most about 512 KiB.** `plots.list` has parts anyway.
- **A WASM plugin** needs the consent of the operator for the restricted functions: `/wasm grant <plugin> plugins.call.soulplots`.
- **A handler of `soulplots:ask`** can call the functions that change nothing, to look at the plot in question. Those that change something answer `BUSY` there, because SoulPlots is in the middle of a change. **If SoulPlots is the WASM build, all of them answer `BUSY` in such a handler:** the sandbox lets nobody in a second time. Use what the event says, or what was asked before.

## Questions about a place

### `plots.at`

Which plot a block belongs to. Open: every plugin may call it.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `world` | a text | not allowed | The id of the world, `minecraft:overworld`. |
| `at` | a block as `[x, y, z]` |  | One block. |
| `places` | a list, each a block as `[x, y, z]` |  | Up to 1000 blocks. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `place` | fields |  | With `at`: what is there. Missing outside of all areas. |
| `place.area` | a text | not allowed | The name of the area. |
| `place.on` | a word | not allowed | What is there. |
| `place.plot` | a text |  | The id of the plot, `3;-2`; the same one everywhere in a merged plot. Missing on the road. |
| `place.owned` | `true` or `false` | not allowed | Whether the plot belongs to somebody, or to the server. |
| `places` | a list, each fields |  | With `places`: the same for each of the blocks, `null` outside of all areas. |
| `places[].area` | a text | not allowed | The name of the area. |
| `places[].on` | a word | not allowed | What is there. |
| `places[].plot` | a text |  | The id of the plot, `3;-2`; the same one everywhere in a merged plot. Missing on the road. |
| `places[].owned` | `true` or `false` | not allowed | Whether the plot belongs to somebody, or to the server. |

Words of `place.on`; later versions may have more:

- `plot`: A plot, whether somebody owns it or not. The former road inside of a merged one is part of it.
- `road`: The road, with walls and crossings.

Words of `places[].on`; later versions may have more:

- `plot`: A plot, whether somebody owns it or not. The former road inside of a merged one is part of it.
- `road`: The road, with walls and crossings.

### `flags.at`

What flags come to at a place or on a plot. `not-found` if there is no such flag. Open: every plugin may call it.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `flags` | a list, each a text | not allowed | The names of the flags, such as `pvp`. |
| `world` | a text |  | The id of the world. |
| `at` | a block as `[x, y, z]` |  | One block. |
| `area` | a text |  | The name of the area. |
| `plot` | a text |  | The id of the plot. It need not have an owner. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `flags` | fields with names of any kind, each a text | not allowed | Each flag by its name, with its value as players type it: that of the plot, or else that of the area, or else the default of the flag. `null` if there is none of them, and everywhere outside of all areas. On roads the settings of the area for roads count. |

## Areas and plots

### `areas.list`

All areas, with their sizes and heights. Restricted.

Request: no fields.

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `areas` | a list, each fields | not allowed | All of them. |
| `areas[].area` | a text | not allowed | Its name: that of its world, or `world:name` for one of several there. |
| `areas[].world` | a text | not allowed | The name of its world. |
| `areas[].world-id` | a text |  | The id of the world, `minecraft:overworld`, which other functions take. Missing as long as the world is not loaded. |
| `areas[].kind` | a word | not allowed | What it is in its world. |
| `areas[].size-x` | a whole number | not allowed | Blocks of a plot in x. |
| `areas[].size-z` | a whole number | not allowed | Blocks of a plot in z. |
| `areas[].road` | a whole number | not allowed | Blocks of the road between two plots, walls included. |
| `areas[].first` | a text | not allowed | The plot with the lowest numbers there can be. |
| `areas[].last` | a text | not allowed | The plot with the highest numbers there can be. |
| `areas[].plots` | a whole number | not allowed | How many plots have an owner. A merged one counts once. |
| `areas[].heights` | fields |  | Heights of its ground. Missing if they are not known. |
| `areas[].heights.lowest` | a whole number | not allowed | The lowest layer that is not bedrock. |
| `areas[].heights.floor` | a whole number | not allowed | The floor of the plots. |
| `areas[].heights.wall` | a whole number | not allowed | The highest layer of the wall without its top. |
| `areas[].heights.build-from` | a whole number | not allowed | The lowest layer where players may build. |
| `areas[].heights.build-to` | a whole number | not allowed | The highest layer where players may build. |
| `areas[].open` | `true` or `false` | not allowed | Whether its plots are known. As long as they are not, everything is refused there. |

Words of `areas[].kind`; later versions may have more:

- `normal`: All of it.
- `augmented`: All of it, with a landscape.
- `partial`: Some plots in it.
- `single`: One plot in it, with the ground that was there.

### `plot.get`

A plot with everything it has, also one without an owner. `not-found` if the area has none with this id. Restricted.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `area` | a text | not allowed | The name of the area, or that of its world if there is no other area. |
| `plot` | a text | not allowed | The id of the plot or of any part of it. |
| `versions` | `true` or `false` | `false` | Whether the answer has the versions of its values. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `area` | a text | not allowed | The name of its area. |
| `world` | a text | not allowed | The name of its world. |
| `plot` | a text | not allowed | Its id, `3;-2`; the lowest one of a merged plot. |
| `plots` | a list, each a text | `[]` | The ids of all its parts. One that is not merged has only itself. |
| `boxes` | a list, each fields | not allowed | The blocks of each part, in the same order. The event does not say them. |
| `boxes[].min-x` | a whole number | not allowed | The lowest x. |
| `boxes[].min-z` | a whole number | not allowed | The lowest z. |
| `boxes[].max-x` | a whole number | not allowed | The highest x. |
| `boxes[].max-z` | a whole number | not allowed | The highest z. |
| `owned` | `true` or `false` | not allowed | Whether it belongs to somebody, or to the server. If not, it has nothing of what follows. |
| `owners` | a list, each a UUID as text | not allowed | Its owners. A plot of the server has none. |
| `trusted` | a list, each a UUID as text, or `*` for everybody | `[]` | Who can always build. |
| `added` | a list, each a UUID as text, or `*` for everybody | `[]` | Who can build while an owner is in the game. |
| `denied` | a list, each a UUID as text, or `*` for everybody | `[]` | Who has to stay outside. |
| `claimed` | a whole number |  | When it was claimed, in milliseconds since 1970. |
| `alias` | a text |  | Its name. |
| `home` | fields |  | Where one arrives, if somebody has chosen a place. The event does not say yaw and pitch. |
| `home.x` | a number | not allowed | x, counted from the lowest block of the plot whose id the merged plot has. |
| `home.y` | a number | not allowed | The height in the world. |
| `home.z` | a number | not allowed | z, counted like x. |
| `home.yaw` | a number | not allowed | The direction one looks, in degrees. |
| `home.pitch` | a number | not allowed | How far down one looks, in degrees. |
| `ratings` | a whole number | `0` | How many ratings it has. |
| `flags` | fields with names of any kind, each a text | `{ }` | The flags set on the plot itself: each by its name, with its value as players type it. What they come to with the area says `flags.at`. |
| `versions` | fields with names of any kind, each a version as text | `{ }` | Only in answers, if they were asked for: the versions of `owners`, `trusted`, `added`, `denied`, `alias` and `home`, of each flag that is set, `flags.pvp`, and of `flags`, which stands for all flags together. What is not in it is not there: its version is `none`. |

### `plots.list`

The plots that have an owner, in parts, the longest known first. One that is there all the time comes in some part, whatever is claimed or given up meanwhile; one that is merged or taken apart can come twice. Restricted.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `area` | a text |  | Only those of this area. |
| `owner` | a UUID as text |  | Only those this player owns or owns a part of. |
| `member` | a UUID as text |  | Only those this player is trusted on or added to by name. |
| `after` | a text |  | Where to go on: `next` of the part before. It counts until the plots are read again. |
| `count` | a whole number | `100` | How many at most, up to 1000. There can be fewer although others follow. |
| `only` | a list, each a word |  | Only these parts of each plot, besides its place, which saves time. What is left out looks as if the plot had none. Missing: everything. |
| `versions` | `true` or `false` | `false` | Whether each plot has the versions of these parts. |

Words of `only`; later versions may have more:

- `ground`: `plots` and `boxes`.
- `owners`: `owners`.
- `members`: `trusted`, `added` and `denied`.
- `flags`: `flags`.
- `rest`: `claimed`, `alias`, `home` and `ratings`.

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `entries` | a list, each fields | not allowed | The entries. |
| `entries[].area` | a text | not allowed | The name of its area. |
| `entries[].world` | a text | not allowed | The name of its world. |
| `entries[].plot` | a text | not allowed | Its id, `3;-2`; the lowest one of a merged plot. |
| `entries[].plots` | a list, each a text | `[]` | The ids of all its parts. One that is not merged has only itself. |
| `entries[].boxes` | a list, each fields | not allowed | The blocks of each part, in the same order. The event does not say them. |
| `entries[].boxes[].min-x` | a whole number | not allowed | The lowest x. |
| `entries[].boxes[].min-z` | a whole number | not allowed | The lowest z. |
| `entries[].boxes[].max-x` | a whole number | not allowed | The highest x. |
| `entries[].boxes[].max-z` | a whole number | not allowed | The highest z. |
| `entries[].owned` | `true` or `false` | not allowed | Whether it belongs to somebody, or to the server. If not, it has nothing of what follows. |
| `entries[].owners` | a list, each a UUID as text | not allowed | Its owners. A plot of the server has none. |
| `entries[].trusted` | a list, each a UUID as text, or `*` for everybody | `[]` | Who can always build. |
| `entries[].added` | a list, each a UUID as text, or `*` for everybody | `[]` | Who can build while an owner is in the game. |
| `entries[].denied` | a list, each a UUID as text, or `*` for everybody | `[]` | Who has to stay outside. |
| `entries[].claimed` | a whole number |  | When it was claimed, in milliseconds since 1970. |
| `entries[].alias` | a text |  | Its name. |
| `entries[].home` | fields |  | Where one arrives, if somebody has chosen a place. The event does not say yaw and pitch. |
| `entries[].home.x` | a number | not allowed | x, counted from the lowest block of the plot whose id the merged plot has. |
| `entries[].home.y` | a number | not allowed | The height in the world. |
| `entries[].home.z` | a number | not allowed | z, counted like x. |
| `entries[].home.yaw` | a number | not allowed | The direction one looks, in degrees. |
| `entries[].home.pitch` | a number | not allowed | How far down one looks, in degrees. |
| `entries[].ratings` | a whole number | `0` | How many ratings it has. |
| `entries[].flags` | fields with names of any kind, each a text | `{ }` | The flags set on the plot itself: each by its name, with its value as players type it. What they come to with the area says `flags.at`. |
| `entries[].versions` | fields with names of any kind, each a version as text | `{ }` | Only in answers, if they were asked for: the versions of `owners`, `trusted`, `added`, `denied`, `alias` and `home`, of each flag that is set, `flags.pvp`, and of `flags`, which stands for all flags together. What is not in it is not there: its version is `none`. |
| `next` | a text |  | Behind which entry the list goes on. Missing in the last part. |

### `player.limit`

How many plots a player has and may have. `offline` if they are not in the game, because the server knows permissions of nobody else. Restricted.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `player` | a UUID as text | not allowed | Who. They have to be in the game. |
| `area` | a text | not allowed | The name of the area. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `has` | a whole number | not allowed | How many count for them, in this area or in all of them, as the settings say. Each part of a merged plot counts. |
| `most` | a whole number |  | How many they may have. Missing without a limit. |
| `grants` | a whole number | not allowed | How many they can claim beyond that, because somebody has granted them. |

## Changes

### `plot.change`

Changes what a plot has besides its ground, all or nothing. Other plugins are asked about each thing that would be different, with `soulplots:ask`. It counts at once, and the file follows half a second later. A refusal says in `field` which field is to blame, if it is one. Restricted. It changes something.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `area` | a text | not allowed | The name of the area. |
| `plot` | a text | not allowed | The id of the plot or of any part of it. |
| `flags` | fields with names of any kind, each a text | `{ }` | Values of flags as players type them; `null` takes a flag away. |
| `remove` | a list, each a UUID as text, or `*` for everybody | `[]` | Who leaves all three lists, before anybody comes into one. Whoever is in none does not matter. |
| `trust` | a list, each a UUID as text, or `*` for everybody | `[]` | Who can always build from now on. |
| `add` | a list, each a UUID as text, or `*` for everybody | `[]` | Who can build while an owner is in the game. |
| `deny` | a list, each a UUID as text, or `*` for everybody | `[]` | Who has to stay outside. Whoever is on the plot is brought away. |
| `alias` | a text |  | Its name; `null` for none. |
| `home` | fields |  | Where one arrives; `null` for the usual place. |
| `home.x` | a number | not allowed | x, counted from the lowest block of the plot whose id the merged plot has. |
| `home.y` | a number | not allowed | The height in the world. |
| `home.z` | a number | not allowed | z, counted like x. |
| `home.yaw` | a number | not allowed | The direction one looks, in degrees. |
| `home.pitch` | a number | not allowed | How far down one looks, in degrees. |
| `owner` | a UUID as text |  | Who owns all parts of it from now on. |
| `expects` | fields with names of any kind, each a version as text | `{ }` | What the caller has seen: versions of values of this plot, by their names, as `plot.get` gives them; `none` for what was not there. If one is another by now, nothing changes, and the call is refused with `conflict`. Values that are not named here are not compared. |
| `versions` | `true` or `false` | `false` | Whether the answer has the versions of what was changed. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `differs` | a list, each a text | not allowed | What is different now, by the keys of the event `soulplots:plot`: `owners`, `trusted`, `alias`, `flag.pvp` and so on. Empty if everything was so already. |
| `plots` | a list, each fields |  | If versions were asked for: the plot, with the versions of what the call names, as they are after it. |
| `plots[].area` | a text | not allowed | The name of the area. |
| `plots[].plot` | a text | not allowed | The id of the plot or of any part of it. |
| `plots[].versions` | fields with names of any kind, each a version as text | not allowed | Versions of its values, by their names, `flags.pvp`. |

### `plot.claim`

Claims a plot for a player as `/plot claim` and `/plot auto` do, with limit and price, but teleports nobody. Restricted. It changes something.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `player` | a UUID as text | not allowed | Who gets it. |
| `area` | a text | not allowed | The name of the area. |
| `plot` | a text |  | The id of the plot, which nobody owns. |
| `auto` | fields |  | The next free place for so many plots, as `/plot auto` finds it; `{}` for one. Several are joined on their ground afterwards; until `soulplots:ground` tells that this is done, `plot.change` answers `busy`. |
| `auto.x` | a whole number | `1` | How many in x. |
| `auto.z` | a whole number | `1` | How many in z. |
| `free` | `true` or `false` | `false` | Leaves limit and price away. Without it the player has to be in the game. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `plot` | a text | not allowed | The id of the plot, of several the lowest one. |
| `paying` | `true` or `false` | not allowed | Whether it is being paid right now. A payment is written to the disk first, which no call waits for: limit, money and other plugins have allowed the claim, and a moment later the plot belongs to the player. `soulplots:plot` tells it, and `plot.get` says who owns it. In the rare case that it fails, such as when somebody else is faster, the money is given back. |

## Changing only what you have seen

Two plugins, or two people who use one, can change the same plot. So that none of them overwrites the other unnoticed, say what you have seen:

1. `plot.get` or `plots.list` with `versions: true` gives each value a version: `"versions": { "owners": "…", "flags": "…", "flags.pvp": "…" }`.
2. `plot.change` takes them back in `expects`, for the values that matter to you: `{ "area": "plots", "plot": "3;-2", "flags": { "pvp": "true" }, "expects": { "flags.pvp": "…" } }`. Somebody else may have changed another flag of the plot meanwhile: that is no conflict.
3. With `versions: true` the answer has the new versions in `plots`, which holds the one plot. Keep them for the next change, and for `plots.saved`.

- **Names of values:** `owners`, `trusted`, `added`, `denied`, `alias`, `home`, `flags` for all flags together as `plot.get` tells them, and `flags.<name>` for a single one, also for a hidden one.
- **Versions are only compared.** They are made of the content, so they stay the same after a restart, and a value that was changed and changed back has the version it had. `none` is the version of what is not there: a flag that is not set, or every value of a plot nobody owns.
- **Putting somebody into one list** takes them out of the others, and a new owner leaves all three. Expect the lists that matter to you.
- **They are compared right before the change,** and before `soulplots:ask` asks anybody.
- **The refusal `conflict`** has a list `conflicts`, with `field`, `value` (missing if there is none, or if it is too long to be told), `version` and `by` for each value that is another one. `by` says who has changed it last, if that is known: `kind` is `plugin`, `player` or `console`, and `id` the plugin or the UUID of the player. What SoulPlots does by itself, such as giving up plots nobody uses, is told as the plugin `soulplots`. `left-out` says how many more there are if they are too many for an answer.

A change counts at once, and the file follows half a second later. `plots.saved` says of the versions a change has answered whether they are on the disk: `saved`, `waiting`, `failed` or `different`. The event `soulplots:saved` tells when it is worth asking. After `failed` SoulPlots goes on trying. If SoulPlots was loaded anew or the server has crashed, ask again with the same versions: `different` means that the change is lost, or that somebody has changed the value since. Flags of plugins that are not on the server at that moment do not count for `flags`, so ask for single ones.

### `plots.saved`

Whether values are on the disk, by their versions. It waits for nothing, and knows it after SoulPlots was loaded anew or the server has crashed as well. Restricted.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `plots` | a list, each fields | not allowed | Up to 1000, each with the versions that are meant, as `plot.change` has answered them. Empty for the whole file alone. |
| `plots[].area` | a text | not allowed | The name of the area. |
| `plots[].plot` | a text | not allowed | The id of the plot or of any part of it. |
| `plots[].versions` | fields with names of any kind, each a version as text | not allowed | Versions of its values, by their names, `flags.pvp`. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `all` | `true` or `false` | not allowed | Whether all plots of all areas are on the disk as they are now. |
| `text` | a text |  | Why the last attempt to write the file has failed. Missing: it has not. |
| `plots` | a list, each a word | `[]` | For each of the plots, in the same order, what has become of those versions. |

Words of `plots`; later versions may have more:

- `saved`: They are on the disk.
- `waiting`: They count and will be written in a moment.
- `failed`: They count, but could not be written. It is tried again.
- `different`: They do not count any more: somebody has changed them since, or the server has crashed before they were written.

## Works

What changes the ground takes longer than a call. It is an **order**: the call answers at once, and the event `soulplots:done` tells the end.

- **The plugin that orders makes up the id,** a random UUID, and notes it if the end matters to it. The same id again begins nothing: the answer has `end` if the order is over, otherwise the event follows. So whoever does not know whether a call has arrived makes it once more.
- **The server may stop or crash at any time.** The work goes on after the start, nothing is there twice and nothing is lost, and the end is told once. A plugin that was not there when it was told asks `work.get` at its own start. If that answers `not-found`, the crash came before the order was on the disk, within about a second, and nothing has changed: order it once more with the same id.
- **How many orders of a plugin can be open** says `api.max-open-orders`; one more is refused with `limit`.

### `plot.work`

Orders a work on the ground of a plot, with the same locks and backups as the command. Whom it belongs to and what it is joined with counts at once, and the ground follows. Meanwhile the plot is closed to players, and everything else that would change it is refused with `busy`. The event `soulplots:done` tells the end. What cannot be done at all is refused at once, but for `paste`, whose file is read after the answer. If the server stops or crashes, the work goes on after the start. Restricted. It changes something.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `id` | a UUID as text | not allowed | The id of the order: a random UUID the caller makes up. The same one again does nothing. |
| `area` | a text | not allowed | The name of the area. |
| `plot` | a text | not allowed | The id of the plot or of any part of it. |
| `work` | a word | not allowed | What to do. |
| `way` | a word |  | With `merge`: which plots to join it with. |
| `to` | fields |  | With `copy`, `move` and `swap`: the other plot. |
| `to.area` | a text |  | The name of its area. Missing: the same area. |
| `to.plot` | a text | not allowed | Its id. |
| `schematic` | a text |  | With `paste`: the name of a file in the folder of schematics, as `/plot schematic paste` takes it. |
| `component` | a word |  | With `set`: which part. |
| `blocks` | a text |  | With `set`: the blocks as players type them, `stone` or `50%stone,dirt`. |
| `biome` | a text |  | With `biome`: the id of the biome, `minecraft:desert`. |

Words of `work`; later versions may have more:

- `clear`: Puts the untouched ground back.
- `delete`: Gives the plot up and puts the untouched ground back. Nobody gets money for it.
- `merge`: Joins it with the plots of the same owners that lie `way`.
- `unlink`: Makes plots of its parts again, with the roads between them.
- `copy`: Copies it to the plot `to`, which nobody owns. The copy gets the same owner.
- `move`: Brings it to the plot `to`, which nobody owns.
- `swap`: Exchanges it with the plot `to`.
- `paste`: Puts the `schematic` on it.
- `set`: Gives its `component` other `blocks`.
- `biome`: Gives it another `biome`.

Words of `way`; later versions may have more:

- `north`: Towards lower z.
- `east`: Towards higher x.
- `south`: Towards higher z.
- `west`: Towards lower x.
- `all`: All around.

Words of `component`; later versions may have more:

- `main`: Below the floor, without the bedrock.
- `floor`: The floor.
- `air`: Everything above the floor.
- `all`: Everything but the bedrock.
- `border`: The top of the wall.
- `wall`: The wall without its top.
- `outline`: The outermost blocks from the floor up, and the highest layer.
- `middle`: One block of the floor.

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `end` | fields |  | How the order has ended, as the event says it. Missing: not yet. |
| `end.id` | a UUID as text | not allowed | Its id. |
| `end.plugin` | a text | not allowed | The plugin that gave it. |
| `end.end` | a word | not allowed | How it has ended. |
| `end.text` | a text |  | What went wrong, one sentence for a log. |
| `end.work` | a word | not allowed | What it was about. |
| `end.area` | a text | not allowed | The name of the area. |
| `end.plot` | a text | not allowed | The plot, the lowest id of a merged one. |

Words of `end.end`; later versions may have more:

- `done`: The ground is as it should be, and the plot is open again.
- `failed`: It has come to nothing, as `text` says. The plot is as it was.

Words of `end.work`; later versions may have more:

- `clear`: Puts the untouched ground back.
- `delete`: Gives the plot up and puts the untouched ground back. Nobody gets money for it.
- `merge`: Joins it with the plots of the same owners that lie `way`.
- `unlink`: Makes plots of its parts again, with the roads between them.
- `copy`: Copies it to the plot `to`, which nobody owns. The copy gets the same owner.
- `move`: Brings it to the plot `to`, which nobody owns.
- `swap`: Exchanges it with the plot `to`.
- `paste`: Puts the `schematic` on it.
- `set`: Gives its `component` other `blocks`.
- `biome`: Gives it another `biome`.

### `work.get`

How far an order of the calling plugin is, or how it ended. The last 1,024 that are over are remembered for each plugin, also when the server is started anew. `not-found` for all others. Restricted.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `id` | a UUID as text | not allowed | Its id. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `state` | a word | not allowed | Whether it waits, runs, is failing or is over. |
| `text` | a text |  | With `failing`: what went wrong, one sentence for a log. |
| `next-ms` | a whole number |  | With `failing`: when it is tried again, in milliseconds from now. |
| `end` | fields |  | Once it is over: how it ended, as the event says it. |
| `end.id` | a UUID as text | not allowed | Its id. |
| `end.plugin` | a text | not allowed | The plugin that gave it. |
| `end.end` | a word | not allowed | How it has ended. |
| `end.text` | a text |  | What went wrong, one sentence for a log. |
| `end.work` | a word | not allowed | What it was about. |
| `end.area` | a text | not allowed | The name of the area. |
| `end.plot` | a text | not allowed | The plot, the lowest id of a merged one. |

Words of `state`; later versions may have more:

- `waiting`: It has not begun, or not gone on since the server has started. Others may be before it.
- `running`: It is under way.
- `failing`: It did not work, and is tried again until it does.
- `ended`: It is over.

Words of `end.end`; later versions may have more:

- `done`: The ground is as it should be, and the plot is open again.
- `failed`: It has come to nothing, as `text` says. The plot is as it was.

Words of `end.work`; later versions may have more:

- `clear`: Puts the untouched ground back.
- `delete`: Gives the plot up and puts the untouched ground back. Nobody gets money for it.
- `merge`: Joins it with the plots of the same owners that lie `way`.
- `unlink`: Makes plots of its parts again, with the roads between them.
- `copy`: Copies it to the plot `to`, which nobody owns. The copy gets the same owner.
- `move`: Brings it to the plot `to`, which nobody owns.
- `swap`: Exchanges it with the plot `to`.
- `paste`: Puts the `schematic` on it.
- `set`: Gives its `component` other `blocks`.
- `biome`: Gives it another `biome`.

### `soulplots:done`

An order of a plugin is over, and that is on the disk: it is told once, and the same id begins nothing any more. After a crash the plot can be in work again for a moment, for chunks the world had not saved. Works of players do not appear here; `soulplots:ground` tells of all works.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `id` | a UUID as text | not allowed | Its id. |
| `plugin` | a text | not allowed | The plugin that gave it. |
| `end` | a word | not allowed | How it has ended. |
| `text` | a text |  | What went wrong, one sentence for a log. |
| `work` | a word | not allowed | What it was about. |
| `area` | a text | not allowed | The name of the area. |
| `plot` | a text | not allowed | The plot, the lowest id of a merged one. |

Words of `end`; later versions may have more:

- `done`: The ground is as it should be, and the plot is open again.
- `failed`: It has come to nothing, as `text` says. The plot is as it was.

Words of `work`; later versions may have more:

- `clear`: Puts the untouched ground back.
- `delete`: Gives the plot up and puts the untouched ground back. Nobody gets money for it.
- `merge`: Joins it with the plots of the same owners that lie `way`.
- `unlink`: Makes plots of its parts again, with the roads between them.
- `copy`: Copies it to the plot `to`, which nobody owns. The copy gets the same owner.
- `move`: Brings it to the plot `to`, which nobody owns.
- `swap`: Exchanges it with the plot `to`.
- `paste`: Puts the `schematic` on it.
- `set`: Gives its `component` other `blocks`.
- `biome`: Gives it another `biome`.

## Flags of your own

A plugin adds flags by offering a small interface itself: `<its id>:soulplots`, version 1.0, with the one function below. SoulPlots finds it, whichever of the two starts first and whichever is loaded anew, and asks once each time. In Rust `add_flags` does that.

- **They are flags like all others:** `/plot flag` with suggestions, `/plot info`, the permissions `soulplots.set.flag.<flag>`, defaults of an area in `worlds.toml`, `soulplots:plot` and `%soulplots_currentplot_flag_<flag>%`.
- **SoulPlots does nothing with them.** Ask with `flags.at` when it matters.
- **`hidden` flags** only keep something for your plugin. `plot.change` sets them and `flags.at` reads them; they go with the plot when somebody gives it up.
- **All values of such flags of a plot** together have at most 32 KiB. More is refused.
- **What is wrong with a flag** is a line on the console, and the others count all the same: a name that is none, is one of SoulPlots' own or belongs to another plugin with another kind; a kind there is not; a default that does not fit.
- **Two plugins with the same flag** share it if the kind is the same. Default and help are those of whoever came first.
- **The function is open,** so no grant is needed. Only if both plugins are WASM builds and yours has the grant `plugins.call.soulplots`, SoulPlots needs one in return: `/wasm grant soulplots plugins.call.<plugin>`, and then `/plot reload`.

### `describe`

What the plugin adds. Open: every plugin may call it.

Request: no fields.

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `flags` | a list, each fields | not allowed | The flags, at most 256. |
| `flags[].name` | a text | not allowed | Its name: 1 to 64 small ASCII letters, digits, `-` and `_`. Begin it with the name of your plugin. |
| `flags[].kind` | a word | not allowed | What values it has. |
| `flags[].default` | a text |  | What holds where neither the plot nor its area says anything, as players type it. |
| `flags[].help` | a text | `""` | What it is about, in one sentence for players, at most 256 letters. |
| `flags[].hidden` | `true` or `false` | `false` | Whether your plugin only keeps something in it. Then no command shows or sets it and no event tells it; `flags.at` and `plot.change` know it by its name. |

Words of `flags[].kind`; later versions may have more:

- `switch`: `true` or `false`.
- `whole`: A whole number from 0 on.
- `decimal`: A number from 0 on, `0.5`.
- `text`: Any text.
- `words`: Words with commas between them, kept in lower case and each once. Those of two plots that are joined are taken together.
- `blocks`: Blocks, states of blocks and tags with commas between them: `stone,oak_door[open=true],#logs`. Those of two plots that are joined are taken together.

## Other events

Each of these events but `soulplots:saved` has two names, and a plugin listens to one of them. `soulplots:ask-fields`, `soulplots:plot-fields`, `soulplots:cluster-fields`, `soulplots:ground-fields` and `soulplots:crossed-fields` have the fields below, for every language. `soulplots:ask`, `soulplots:plot`, `soulplots:cluster`, `soulplots:ground` and `soulplots:crossed` say the same as lines of `key=value`; [SoulPlots for other plugins](for-developers.md#events) describes them. The crate `soulplots-api` reads the lines and hands over the same fields.

- **Only SoulPlots can publish them.** A plugin can still fire an event with such a name, so look at the source the server names, or subscribe with the flag `GENUINE`. The crate `soulplots-api` does it, and so does the library for Java.
- **SoulPlots prepares them only while somebody listens.**
- **Who listens to the lines comes first.** If one of them cancels `soulplots:ask`, it is decided, and those who listen to the fields do not hear of it.
- **`by` is the id of the plugin** whose call has caused it. A plugin hears of its own changes, too, but is not asked about them.
- **The interface has the names with fields since 1.1, and `soulplots:saved` since 1.2.** An older SoulPlots never tells them.

### `soulplots:ask-fields`

Something is about to happen to a plot. Cancelling keeps it from happening. The same as `soulplots:ask`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `what` | a text | not allowed | What: `claim`, `clear`, `flag`, `trust` and so on. |
| `player` | a UUID as text |  | The player who wants it, or whom a plugin claims a plot for. `None` for the console and for other calls. |
| `by` | a text |  | The id of the plugin that wants it. `None` for commands. |
| `area` | a text | not allowed | The name of the area. |
| `world` | a text | not allowed | The name of the world. |
| `plot` | a text |  | The plot, the lowest id of a merged one. `None` if it is about a cluster. |
| `owners` | a list, each a UUID as text | not allowed | Its owners. |
| `more` | fields with names of any kind, each a text | not allowed | What else there is to say, by its key: `flag` and `value`, `players`, `to`, `cluster`. |

### `soulplots:plot-fields`

Plots have changed. The same as `soulplots:plot`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `change` | a word | not allowed | What has become of it. |
| `area` | a text | not allowed | The name of the area. |
| `world` | a text | not allowed | The name of the world. |
| `differs` | a list, each a text | not allowed | With `changed`: what is different, by the keys `owners`, `trusted`, `alias`, `flag.pvp` and so on. |
| `by` | a text |  | The id of the plugin that has changed it. `None` for commands and files. |
| `other` | a text |  | With `joined`: the plot it is a part of now. With `parted`: the one it was a part of. |
| `plot` | fields |  | The plot, unless it is about all of them. |
| `plot.area` | a text | not allowed | The name of its area. |
| `plot.world` | a text | not allowed | The name of its world. |
| `plot.plot` | a text | not allowed | Its id, `3;-2`; the lowest one of a merged plot. |
| `plot.plots` | a list, each a text | `[]` | The ids of all its parts. One that is not merged has only itself. |
| `plot.boxes` | a list, each fields | not allowed | The blocks of each part, in the same order. The event does not say them. |
| `plot.boxes[].min-x` | a whole number | not allowed | The lowest x. |
| `plot.boxes[].min-z` | a whole number | not allowed | The lowest z. |
| `plot.boxes[].max-x` | a whole number | not allowed | The highest x. |
| `plot.boxes[].max-z` | a whole number | not allowed | The highest z. |
| `plot.owned` | `true` or `false` | not allowed | Whether it belongs to somebody, or to the server. If not, it has nothing of what follows. |
| `plot.owners` | a list, each a UUID as text | not allowed | Its owners. A plot of the server has none. |
| `plot.trusted` | a list, each a UUID as text, or `*` for everybody | `[]` | Who can always build. |
| `plot.added` | a list, each a UUID as text, or `*` for everybody | `[]` | Who can build while an owner is in the game. |
| `plot.denied` | a list, each a UUID as text, or `*` for everybody | `[]` | Who has to stay outside. |
| `plot.claimed` | a whole number |  | When it was claimed, in milliseconds since 1970. |
| `plot.alias` | a text |  | Its name. |
| `plot.home` | fields |  | Where one arrives, if somebody has chosen a place. The event does not say yaw and pitch. |
| `plot.home.x` | a number | not allowed | x, counted from the lowest block of the plot whose id the merged plot has. |
| `plot.home.y` | a number | not allowed | The height in the world. |
| `plot.home.z` | a number | not allowed | z, counted like x. |
| `plot.home.yaw` | a number | not allowed | The direction one looks, in degrees. |
| `plot.home.pitch` | a number | not allowed | How far down one looks, in degrees. |
| `plot.ratings` | a whole number | `0` | How many ratings it has. |
| `plot.flags` | fields with names of any kind, each a text | `{ }` | The flags set on the plot itself: each by its name, with its value as players type it. What they come to with the area says `flags.at`. |
| `plot.versions` | fields with names of any kind, each a version as text | `{ }` | Only in answers, if they were asked for: the versions of `owners`, `trusted`, `added`, `denied`, `alias` and `home`, of each flag that is set, `flags.pvp`, and of `flags`, which stands for all flags together. What is not in it is not there: its version is `none`. |

Words of `change`; later versions may have more:

- `made`: Somebody has claimed it.
- `changed`: Something about it is different.
- `removed`: Nobody owns it any more; what is told of it is the last there was.
- `joined`: It is a part of another one now.
- `parted`: It was a part of another one.
- `all`: The whole area was read or has gone, or very many plots have changed at once. No plot is named: ask for those that matter.

### `soulplots:cluster-fields`

Clusters have changed. The same as `soulplots:cluster`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `change` | a word | not allowed | What has become of it: `made`, `changed` or `removed`, with the last there was. |
| `area` | a text | not allowed | The name of the area. |
| `world` | a text | not allowed | The name of the world. |
| `cluster` | a text | not allowed | Its name. |
| `differs` | a list, each a text | not allowed | With `changed`: which of the fields below are different. |
| `owner` | a UUID as text | not allowed | Whose it is. |
| `from` | a text | not allowed | The plot at its lowest end. |
| `to` | a text | not allowed | The plot at its highest end. |
| `helpers` | a list, each a UUID as text | not allowed | Who helps the owner. |
| `invited` | a list, each a UUID as text | not allowed | Who may claim in it. |
| `home` | fields |  | Where one arrives, if somebody has chosen a place. |
| `home.x` | a number | not allowed | x, counted from the first block of the plot `from`. |
| `home.y` | a number | not allowed | The height in the world. |
| `home.z` | a number | not allowed | z, counted like x. |

Words of `change`; later versions may have more:

- `made`: Somebody has claimed it.
- `changed`: Something about it is different.
- `removed`: Nobody owns it any more; what is told of it is the last there was.
- `joined`: It is a part of another one now.
- `parted`: It was a part of another one.
- `all`: The whole area was read or has gone, or very many plots have changed at once. No plot is named: ask for those that matter.

### `soulplots:ground-fields`

A work on the ground of a plot is done. The same as `soulplots:ground`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `work` | a text | not allowed | Which: `clear`, `delete`, `merge`, `paste` and so on. |
| `player` | a UUID as text |  | The player who wanted it. |
| `by` | a text |  | The id of the plugin that has ordered it. |
| `area` | a text | not allowed | The name of the area. |
| `world` | a text | not allowed | The name of the world. |
| `plots` | a list, each a text | not allowed | The ids of all parts it was about. |
| `to-area` | a text |  | With `copy`, `move` and `swap`: the name of the other area. |
| `to-plots` | a list, each a text | not allowed | The ids of all parts there. |

### `soulplots:crossed-fields`

A player has come to a plot or left one. The same as `soulplots:crossed`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `player` | a UUID as text | not allowed | Who. |
| `way` | a word | not allowed | How. |
| `left` | fields |  | The plot they come from, if it has an owner. |
| `left.area` | a text | not allowed | The name of the area. |
| `left.world` | a text | not allowed | The name of the world. |
| `left.plot` | a text | not allowed | Its id, the lowest one of a merged plot. |
| `entered` | fields |  | The plot they are on now, if it has an owner. |
| `entered.area` | a text | not allowed | The name of the area. |
| `entered.world` | a text | not allowed | The name of the world. |
| `entered.plot` | a text | not allowed | Its id, the lowest one of a merged plot. |

Words of `way`; later versions may have more:

- `walk`: On foot, swimming, flying.
- `ride`: On or in something.
- `teleport`: By a teleport or a portal.
- `respawn`: After dying.

### `soulplots:saved`

The file with the plots of all areas was written, or could not be. The second is told once and not for each attempt.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `saved` | `true` or `false` | not allowed | Whether the plots of all areas are on the disk, as they were a moment ago. |
| `text` | a text |  | Why not. |

## For AI agents

The interface `soulplots:tools` has functions for AI agents, by the agreement `tools.md` of SoulKit: a plugin that lets agents onto the server finds them there with their descriptions and schemas. They do what the functions above do.

- **Only reading:** `areas`, `plot`, `plots` and `flags`. `plot` and `plots` name people, so they refuse with `not-allowed` if no agent is named in `_by.agent`.
- **Changing:** `claim`, `change` and `merge`. **What destroys something** is of the class `danger`: `clear`, `delete` and `unlink`. Without `_by.confirmed` they answer with a question for a person, and with `_by.preview` with the same as `text`.
- **`clear`, `delete`, `merge` and `unlink` are orders.** They count for `api.max-open-orders`, go on after a restart, and cannot be stopped. `soulplots:done` tells their end, too.
- **For a player** (`_by.player`) the command itself runs with their permissions, limits and prices. Permissions that begin with `soulplots.admin` or end with `.bypass` do not count, nor those for the plots of others; with `op-permissions = true` an operator is refused altogether. A change of several things is one command after the other: `failed` says what was refused.
- **Within an area** (`_by.area`) a plot is changed only if it lies in there with the roads around it, for works from the lowest to the highest block. `claim` and `merge` do not know this bound, and only `change` knows that of `_by.blocks`.

---

Written with `UPDATE_REFERENCE=1 cargo test --package=soulplots-api reference`.
