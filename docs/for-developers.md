# SoulPlots for other plugins

What a plugin on a Soulshale server can use of SoulPlots. Everything here goes through the server, so it needs no dependency (there is a crate that makes it easier), works with the native and the WASM build of either plugin, and does nothing if SoulPlots is not there. The names are those of the Rust SDK `soulshale-plugin`.

- [What plots protect by themselves](#what-plots-protect-by-themselves)
- [Asking whether something may be](#asking-whether-something-may-be)
- [Placeholders](#placeholders)
- [Events](#events)
- [Reading, claiming, changing and working on plots](#reading-claiming-changing-and-working-on-plots)
- [Flags of your own](#flags-of-your-own)
- [The WASM build](#the-wasm-build)

## What plots protect by themselves

SoulPlots hears what the server tells about players, beings and machines. What a plugin lets a player do (`Action::break_block` on the player) is refused as if the player had done it by hand.

**Whoever changes blocks directly** (setting, destroying, filling) **is not heard and cannot be stopped.** The server tells nobody about such a change. So a plugin that changes blocks for a player, such as a tree cutter, a drill or a spell, has to ask before each block, as the next section shows, and leave out what is refused.

SoulEdit asks before every edit, undo and redo included. One that reaches over several plots changes only those the player may edit.

## Asking whether something may be

```rust
use soulshale_plugin::services::{self, Action};

if services::may(Some(player), Action::Break, world, pos)? {
    // Break it.
}
```

**Name what it is about,** or nobody can tell a chest from a door, or a monster from a cow:

```rust
use soulshale_plugin::services::Subject;

let lever = Subject::new().state(state);
services::may_subject(Some(player), Action::Interact, lever, world, pos)?;
let cow = Subject::new().entity_type(Key::of("cow")?);
services::may_subject(Some(player), Action::Damage(uuid), cow, world, pos)?;
```

SoulPlots believes what is named and does not look at the world for it. So it does not know whether an animal is tame: it counts as wild.

This works from any thread. It asks whichever protection plugins there are, and without any the answer is yes.

| Question | Answer |
|---|---|
| `Break`, `Place` | as if the player broke or placed a block there: who belongs to the plot, its flags, the heights of the area |
| `Interact` | with a block named, as if the player used it with an empty hand: the flag `use` with this block in it, who belongs to the plot; of doors and beds both halves count. With a being named, as if the player used that: `vehicle-use` for a minecart with a chest, `villager-interact` for a villager. Without either, the block counts as one that no flag names |
| `Damage` | as if the player hit this being at this place: `pvp` for a player who is online; with the kind named `animal-attack`, `hostile-attack` and `pve` for beings, `vehicle-break` for boats and minecarts, `hanging-break` for frames and paintings. Everything else counts as an animal |
| `Enter` | whether the plot lets the player in, by whichever way: `denied` and the border of the area |

**A tool that changes many blocks for a player** asks for a whole box with `services::may_area`, also when an edit is small. The answer comes much sooner than block by block, and only there SoulPlots can tell a tool from hands:

- Added players may not edit, whether an owner is online or not.
- With the flag `no-worldedit` nobody may.
- A player with `soulplots.worldedit.bypass` who has typed `/plot toggle worldedit` is asked about neither.

For all questions:

- **Without a player** (`None`) the question is about nobody known, who is a stranger on every plot.
- **Permissions count,** such as `soulplots.admin.build.other`.
- **SoulPlots says no or nothing.** Where it has no objection it answers `Abstain`, and the next protection plugin is asked, so that a region of SoulGuard inside a plot world is heard, too. It has the priority `Highest`.
- **Added players** may build only while an owner is online, and that is the answer they get here as well.
- **In a closed area,** one whose files have a mistake, everything is refused.
- **Without any area** SoulPlots is not registered at all, so nobody has to ask.

## Placeholders

`services::resolve_placeholders` replaces them in a text, `services::placeholder("soulplots", "currentplot_xy", Some(player))` reads one. [The reference](reference.md#placeholders) lists all of them.

- They have the names they have in PlotSquared, behind `soulplots_`. **Behind `plotsquared_` they are there, too,** unless another plugin offers this namespace, so texts written for the original stay as they are.
- `%soulplots_currentplot_…%` is about the plot the player is in. It is empty on roads and outside of areas; on a plot without an owner only what needs none is there, such as the id.
- `%soulplots_plot_count%` and the others that count can end in `_this` for the area the player is in, or in `_` and the name of an area or a world: `%soulplots_plot_count_plotworld%`.
- **What the original calls `%server_plot_count%` is `%soulplots_server_plot_count%`** and `%plotsquared_server_plot_count%` here: a namespace `server` would take that name away from every other plugin.
- In the name of a flag `_` and `-` are the same: `%soulplots_currentplot_flag_guest_gamemode%`.
- Reading one never waits for a file or a chunk. `%soulplots_currentplot_biome%` therefore is empty at first and can be a few seconds old.
- `enabled-components.external-placeholders = false` in `config.toml` turns them off.

## Events

Each event has two names. `soulplots:plot` has lines of text, and `soulplots:plot-fields` says the same with fields, as functions answer. **Listen to one of the two,** or you hear everything twice.

| You write in | Listen to |
|---|---|
| Rust | the crate's `ASK`, `PLOT`, `CLUSTER`, `GROUND` and `CROSSED`, which read either one: `PLOT.listen(load, …)` |
| Java | the names with `-fields`. The library [Open Bukkit Plugin APIs](https://central.sonatype.com/artifact/org.openbukkit/openbukkit-plugin-apis) passes on no others |
| another language | either one; [the reference](api.md#other-events) lists the fields |

```java
PluginApis.of(this).on("soulplots:ask-fields", event -> {
    if (event.data().text("what").equals("claim")) {
        event.setCancelled(true);
    }
});
```

If somebody cancels `soulplots:ask`, that is decided, and the listeners of `soulplots:ask-fields`, who come second, are not asked. `examples/market/java` is a whole plugin in Java.

The tables below are about the lines. The fields have the same names and hold numbers, lists and records instead of text; what `soulplots:ask` says beyond its first table stands in the field `more`.

The bytes of the names without `-fields` are UTF-8, a line `key=value` for each value. In a value `\n` stands for the end of a line and `\\` for `\`. Players are UUIDs, plots their ids such as `3;-2`. Skip keys you do not know, since later versions can add some.

```rust
load.on_custom("soulplots:ask")?.handle(|_, _, event| {
    // The server says who fired it.
    if event.source() != "soulplots" {
        return Ok(());
    }
    let text = String::from_utf8_lossy(event.data());
    if text.lines().any(|line| line == "what=claim") {
        event.cancel();
    }
    Ok(())
})?;
```

| Event | When | Cancelling it |
|---|---|---|
| `soulplots:ask` | somebody wants to change a plot or a cluster, or go to a plot, and SoulPlots permits it | **keeps it from happening**; the player reads that another plugin does not allow it |
| `soulplots:plot` | plots have changed | changes nothing |
| `soulplots:cluster` | clusters have changed | changes nothing |
| `soulplots:ground` | a work on the ground of a plot is done | changes nothing |
| `soulplots:crossed` | a player has come to a plot or left one | changes nothing |

**Only SoulPlots can publish these events,** but any plugin can fire one with the same name. So look at the source, as above, or subscribe with the flag `GENUINE`. The crate `soulplots-api` does it by itself. SoulPlots prepares an event only while somebody listens to it.

### `soulplots:ask`

It comes before the change and before any payment, once all of SoulPlots' own rules are met. Your handler holds up the command, so it should not take long. It can still come to nothing afterwards, for instance if somebody else is faster; `soulplots:plot` tells what has really changed.

| Key | Value |
|---|---|
| `what` | what is about to happen, see below |
| `player` | who wants it; empty for the console |
| `area`, `world` | names of the area and its world |
| `plot` | id of the plot, the lowest one of a merged plot |
| `owners` | with commas between them; empty if nobody owns it |

| `what` | More keys |
|---|---|
| `claim` | `schematic`: what is laid on the plot; missing if nothing is |
| `auto` | `plots`: all that are claimed, with spaces between them; `schematic` as for `claim` |
| `buy` | `price` |
| `merge` | `way` (`north`, `east`, `south`, `west`, `all`, `auto`), `with`: the plots it is joined with, `removes-roads`. Also asked, with `auto`, right after a claim that joins by `plot.auto_merge`; refusing it leaves the claimed plot as it is |
| `unlink` | `creates-roads` |
| `owner` | `owner`: the new one, or empty |
| `delete`, `clear` | |
| `component` | `component`, `blocks` |
| `biome` | `biome` |
| `copy`, `move`, `swap` | `to`, `to-area`, `to-world`: the other plot |
| `paste` | `schematic` |
| `save`, `load` | a backup is made or brought back |
| `trust`, `add`, `deny`, `remove` | `players`, `*` for everybody. `remove` is also asked for whoever leaves a plot |
| `flag` | `flag`, and `value`: what it will be; missing if the flag is removed. `/plot desc` is the flag `description` |
| `done`, `continue` | |
| `rate` | `points` |
| `teleport` | `cause`: `command`, `claim`, `auto`, `login` or `death`. For a cluster it is about the plot in its middle |

**If `what` begins with `cluster-`** it is about a rectangle of plots in which only invited players claim. Instead of `plot` and `owners` there are `cluster`, its name, `owner`, and `from` and `to`, the plots at its ends:

| `what` | More |
|---|---|
| `cluster-create`, `cluster-resize` | `from` and `to` are those it will have |
| `cluster-delete` | |
| `cluster-invite`, `cluster-kick`, `cluster-leave`, `cluster-helpers-add`, `cluster-helpers-remove` | `players`: who is named |

### `soulplots:plot`

It comes a moment after the change, on the server's global thread, whichever command, plugin or file has made it.

| Key | Value |
|---|---|
| `change` | `made`, `changed`, `removed`, `joined`, `parted` or `all` |
| `area`, `world` | names of the area and its world |
| `plot` | id of the plot |
| `differs` | only with `changed`: which of the keys below are different, with spaces between them |
| `into` | only with `joined`: the plot this one is a part of now |
| `from` | only with `parted`: the plot this one was a part of |
| `plots` | the ids of all its parts, with spaces between them |
| `owners`, `trusted`, `added`, `denied` | with commas between them, `*` for everybody |
| `claimed` | when, in milliseconds since 1970 |
| `alias`, `home`, `ratings` | name, block `x,y,z`, number of ratings; each missing if there is none |
| `flag.<flag>` | value of a flag, for each one that is set on the plot |
| `by` | id of the plugin that has changed it with a call; missing for commands and files. If a plugin and a player have changed it at the same moment, the plugin is named |

For `removed` and `joined` the values are the last ones. With `all` there is only the area, and no `by`: it was read from the files, has gone, or very many of its plots have changed at once.

### `soulplots:cluster`

It comes like `soulplots:plot`, whose `all` stands for the clusters of the area as well.

| Key | Value |
|---|---|
| `change` | `made`, `changed` or `removed` |
| `area`, `world`, `cluster` | names of the area, its world and the cluster |
| `differs` | only with `changed`: which of the keys below are different, with spaces between them |
| `owner` | who |
| `from`, `to` | ids of the plots at its ends, the lowest and the highest one |
| `helpers`, `invited` | with commas between them |
| `home` | the place `x,y,z` where one arrives, x and z from the first block of the plot `from`; empty if there is none |

### `soulplots:ground`

| Key | Value |
|---|---|
| `work` | `clear`, `delete`, `merge`, `unlink`, `release` (given up without clearing), `set`, `biome`, `copy`, `move`, `swap`, `paste`, `save`, `load`, `note` (the ground of a single plot is written down for later), `frame` (only the wall), `signs`, `ground` (the whole area; `plots` is empty) |
| `player` | who wanted it, or empty |
| `by` | id of the plugin that has ordered it with `plot.work`; missing otherwise |
| `area`, `world`, `plots` | where |
| `to-area`, `to-world`, `to-plots` | only with `copy`, `move` and `swap`: the other place |

The plots are free for players again by then. For `copy`, `move` and `swap` that is once the server has the ground on the disk, up to a minute after it can be seen. After a crash a work can be told twice.

### `soulplots:crossed`

A player has come to another plot, or to none. Players are followed for it only while another plugin has a handler for it.

| Key | Value |
|---|---|
| `player` | who |
| `way` | `walk`, `ride`, `teleport` or `respawn` |
| `left`, `left-area`, `left-world` | the plot they come from; missing if it was none with an owner |
| `entered`, `entered-area`, `entered-world` | the plot they are on now; missing likewise |

Joining and leaving the server is no crossing. Read `%soulplots_currentplot_xy%` for a player who joins. To keep somebody out, deny them on the plot.

## Reading, claiming, changing and working on plots

SoulPlots answers functions that other plugins call: which plot is at a place, everything a plot has, all plots of a player, how many somebody may still claim. Plugins can claim plots for players, with limit and price or without, and change flags, members, name, home and owner. They can order the works on the ground that commands do: `clear`, `delete`, `merge`, `unlink`, `copy`, `move`, `swap`, `paste`, `set` and `biome`. The [reference for authors](api.md) lists them all.

```rust
let world = "minecraft:plotworld";
if let Some(place) = soulplots_api::plot_at(ctx, world, pos)? {
    let shop = Change::of(place.area, place.plot.unwrap_or_default()).flag("pvp", "false");
    soulplots_api::change(ctx, shop)?;
}
```

This is Rust with the crate `soulplots-api` of this repository, which has the events above as types, too. `examples/market` is a whole plugin that uses it, and `examples/market/java` one in Java, where `PluginApis.of(this).find("soulplots", 1).call("plot.change", …)` does the same.

If somebody decides by what they see, such as an admin in a menu, say what they have seen: read with versions, and change only what is still so. If somebody else was faster, the call is refused with `conflict`, which names the value there is now and who has changed it. [The reference](api.md#changing-only-what-you-have-seen) has the steps.

```rust
use soulplots_api::{CHANGE, Change, GET, SOULPLOTS, Which};

let plot = SOULPLOTS.call(ctx, &GET, Which::of("plotworld", "3;-2").with_versions())?;
// … somebody looks at it and decides …
let change = Change::of("plotworld", "3;-2").flag("pvp", "true").expect("flags.pvp", plot.version("flags.pvp"));
match SOULPLOTS.call(ctx, &CHANGE, change.with_versions()) {
    // `plots` has the new versions, for the next change and for `plots.saved`.
    Ok(changed) => keep(changed.plots),
    Err(fault) => {
        for conflict in fault.refused().map(|no| no.conflicts()).unwrap_or_default() {
            tell(conflict.field, conflict.value, conflict.by);
        }
    }
}
```

Saving happens by itself half a second later, once for many changes. Whoever has to know it listens to `soulplots:saved` and asks `plots.saved`.

A work on the ground answers at once and ends later:

```rust
// Once, in `load`: hears how orders end.
soulplots_api::WORKS.listen(load)?;

let id = Work::clear("plotworld", "3;-2").start(ctx, |ctx, outcome| match outcome {
    Outcome::Ended(done) => open_again(ctx, &done),
    // SoulPlots was switched off. The work goes on when it is back: `progress(ctx, id)` tells how far.
    Outcome::Lost => Ok(()),
})?;
```

- **Keep the id** if the end matters after a restart. `progress` answers for orders that are open and for the last 1,024 of your plugin that are over.
- **A work that cannot write its files goes on trying,** as one of a player does. `progress` calls it `failing`, with the reason and the time of the next try.
- **Nothing has to be undone:** what `failed` has changed nothing.

## Flags of your own

A plugin can add flags: what a sale costs on this plot, whether pets may roam, what is sold here. Players set them like all others, with `/plot flag`, suggestions and permissions, and see them in `/plot info`; admins give them a default for an area in `worlds.toml`. SoulPlots only keeps them. What they do is up to your plugin, which asks when it matters.

```rust
use soulplots_api::{Change, Flag, add_flags, change};

const TAX: Flag<u32> = Flag::new("shops-tax", "What a sale on this plot costs.").default("5");
const SOLD: Flag<u32> = Flag::new("shops-sold", "How much was sold here.").hidden();

// In `load`; works without SoulPlots as well.
add_flags(load, "shops", [TAX.describe(), SOLD.describe()])?;

// Later, at a block or for a plot:
let tax = TAX.at(ctx, "minecraft:plotworld", at)?.unwrap_or(0);
let sold = SOLD.of(ctx, "plotworld", "3;-2")?.unwrap_or(0);
change(ctx, Change::of("plotworld", "3;-2").flag(SOLD.name(), (sold + 1).to_string()))?;
```

**In another language** offer the interface `<your id>:soulplots`, version 1.0, with the open function `describe`, whose answer [the reference](api.md#flags-of-your-own) describes, and ask with `flags.at`.

- **Kinds of values:** `switch` (true, false), `whole`, `decimal`, `text`, `words` and `blocks`. In Rust the type says which: `bool`, `u32`, `f64`, `String`, `Vec<String>`, `Blocks`.
- **Begin the name with that of your plugin,** in small letters. Two plugins with the same name and kind share a flag, with the default and help of whoever came first. Another kind, or a name of SoulPlots' own, is refused with a line on the console.
- **`hidden` flags keep something with a plot** that only your plugin needs. No command shows or sets them, no event tells them, and they go with the plot when somebody gives it up. All values of other plugins' flags on a plot together have at most 32 KiB.
- **When two plots become one,** `words` and `blocks` of both are taken together. Of other kinds the value of the plot that takes in the other one stays.
- **It does not matter which plugin starts first,** and either can be loaded anew at any time.
- **Without your plugin** its flags are there until the server stops. After the next start nobody knows them: the console names those in `worlds.toml`, and all values stay in the files for the day your plugin comes back.
- **The operator** shuts a plugin out with `denied-plugins` in the section `[api]`; flags it has added already stay until the next start.

## The WASM build

SoulPlots' WASM build answers `services::may`, `may_area` and placeholders only with the grant `services.provide` in `plugins/wasm/permissions.toml`:

```toml
[grants]
soulplots = ["services.provide", "commands.watch"]
```

Without it plots are protected as before, but nobody who asks gets an answer, SoulEdit included.

**A handler of `soulplots:ask` cannot call functions of this build.** They answer `BUSY`, since Soulshale lets nobody into a sandbox that is running already. The native build answers those that change nothing.

**This build does not ask in commands that work beside the tick,** since a sandbox cannot wait there for an answer: making a cluster, putting back a backup, and a new owner or names on the lists of a plot if a player has to be looked up. `soulplots:ask` and `soulplots:ask-fields` stay silent then, and the change happens. The events that tell of it come as always.
