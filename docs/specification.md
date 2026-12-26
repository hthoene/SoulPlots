# SoulPlots: behaviour specification

This document says **what** SoulPlots does, not how; that is in the [architecture plan](architecture.md). SoulPlots replaces PlotSquared ("the original") on Soulshale servers. Command names, flags, defaults and effects follow what its users know; every description, algorithm and text here is our own. SoulPlots deviates only for a compelling reason: licence, Soulshale, clearly better speed, or loss of data. Section 25 lists every such difference with its reason.

State of the original: version 7.6.1 of 2026-11-21. Only public documentation, release notes, API documentation and issue descriptions were read, never its source. On 2026-12-23 and 24 the original ran on a test server and was watched from outside with scripted players; section 26.2 lists what was seen.

## Contents

1. How to read the entries
2. Common rules
3. Areas, plots and roads
4. Who may do what
5. What counts as which action
6. Edge cases at plot borders
7. Flags
8. Entering, leaving, flying
9. Getting and giving up plots
10. Members
11. Finding and visiting plots
12. Changing a plot
13. Merging
14. Chat, comments, ratings
15. Schematics, downloads, backups
16. Plot worlds: setting up and generating
17. Administration
18. Clusters
19. Economy
20. Settings
21. Storage and moving over from PlotSquared
22. What SoulPlots offers other plugins
23. SoulKit, SoulEdit, SoulGuard and the WASM build
24. Goals
25. Differences from the original
26. Where the public documentation is silent or contradicts itself
27. The first version and what can come later
28. Licence
29. Decisions on the scope
30. Commands and permissions at a glance
31. Sources

---

## 1. How to read the entries

Commands look like this:

> **`/plot visit <player> [#]`** (`v`, `tp`, `teleport`, `goto`, `warp`) · `soulplots.visit` · common · player

- `<x>` is required, `[x]` optional, `a | b` a choice.
- **`[plot]` in front:** the command takes a plot before its name, `/plot 3;-2 info` (2.3). Section 30 marks these commands.
- **Importance:** `common` (most servers use it), `rare` (specialists).
- **Sender:** `any` (also the console), `plot` (the console too, if it names a plot), `player` (needs a body).
- **First version:** everything is meant for the first version unless it is marked *later*; section 27 gives the reasons.
- ***Proposal*** marks what is not decided yet. The text describes the proposed answer.
- **[A]** marks an assumption: the public documentation is silent or unclear there. The text states what users expect.
- **[O1]**, **[O2]** … mark behaviour that was **observed** on a server with the original; section 26.2 lists the observations. Where they contradict the documentation, what was observed counts.
- Letters in brackets such as [F] name the public page, see section 31. `[RN 7.3.6]` is the release note of that version, `[IS 4923]` an issue description.

Words used throughout: a **plot area** is a grid of plots in a world. An **unowned** plot has no owner; a **road** is everything in an area that belongs to no plot, walls included. An **admin permission** is one with `.admin.` in its name.

## 2. Common rules

### 2.1 Names of commands

- One main command, `/plot`, with the aliases `plots` and `p` [C, O16]. Our own name `/soulplots` is added. The original's `plotsquared`, `p2`, `ps`, `2` and `plotme` are left out (section 25). `plot2`, `plotz` and `ap` stand only in the original's settings for suggestions [S]; they run nothing there, so we leave them out **[O16]**.
- If a plugin that loaded earlier owns one of these names, it keeps it (Soulshale skips the later one), and the console says which.
- Most subcommands have a second path, and both do the same: `/plot sethome` and `/plot set home`, `/plot setbiome` and `/plot set biome`, `/plot alias set` and `/plot set alias`.

### 2.2 Arguments

- Arguments are separated by spaces. The last text argument (comment, description, greeting) takes the rest of the line.
- A missing, surplus or unknown argument is an error that names it and shows the usage. Nothing is changed then.
- Every argument has suggestions: subcommands the sender may use, plots, online and known players, flags with fitting values, areas, worlds, block patterns, saved schematics. Players who are vanished for the sender are not suggested **[A]**.
- An unknown subcommand or flag gets up to three similar names.

### 2.3 Which plot is meant

- **Plot ids** are two whole numbers, `X;Z`, both may be negative [C]. In front may stand the world or area: `plotworld;3;-2`.
- Without a plot, the command means the plot at the sender's position. On a road or outside every area it is an error that says so.
- `/plot 3;-2 clear` acts on that plot from anywhere [C]. The same rights hold as when standing there. The console must name a plot with its world unless there is only one area.
- **Merged plots are one plot** for every command: naming any of the ids inside means the whole. Its first id, called the **base plot**, stands for all of them: the lowest id **[O5]**. In an L of 1;1, 2;1 and 2;2 it is 1;1.
- Ids outside the area's limits (minimum and maximum id) do not exist and are refused [RN 7.5.5].

### 2.4 Players in commands

- By name or UUID; several with commas, `/plot trust Kim,Lee` [RN 3.4.1]; `*` means everybody, where the command allows it.
- Names are turned into UUIDs in the background: online players first, then the server's list of known players, then Mojang's profile service. A command answers at once if it can, and otherwise reports as soon as the names are known. An unknown name is an error and changes nothing, also for the other names in the list.
- A UUID whose name cannot be found is shown as "unknown" with its first characters. The original shows "Unknown".

### 2.5 Confirming

- These commands ask first, and `/plot confirm` runs them: `clear`, `delete`, `unlink`, `setowner` **[O7]**; also `purge`, `trim`, `condense`, `regenallroads` and `area regen` **[A]**. A click on the question does the same.
- **Not asked, as in the original:** `claim`, `auto`, `merge` with one's own plots and `buy`, even when they cost money, and `copy`, `move`, `swap`, `set`, `done` **[O7, O12]**. Nothing is lost by them for good: `copy` and `move` need a free goal, `set` makes a backup first (15.3).
- Whoever has `soulplots.confirm.bypass` is not asked at all, except about `purge` (17.1). In the original holders of `plots.*` are not asked **[O7]**; the name of the single permission is not documented, so ours is our own. `soulplots.*` contains it. Only `setup`, `area create` and `area regen` ask in spite of it when they make new ground in a world, because nothing brings back what stood there.
- The question holds for `confirmation.confirmation-timeout-seconds` (20) [S]. One question per player is open; a new one replaces the old one.
- **The answer runs what was asked:** if the plot changed its owner, was merged or was unlinked in between, the question no longer holds and the player is told so.
- Another player's consent (merging with a neighbour, 13.1) works the same way: the question goes to the neighbour.
- Without the permission `soulplots.confirm` the original asks, but does not let anybody confirm [C, O7]. It is the same here, so whoever may clear or delete needs it, too.
- The console confirms, too.

### 2.6 Permissions and operators

- All permissions start with `soulplots.`; behind it stands the original's name: `plots.claim` is `soulplots.claim` (difference, section 25; decision 1).
- **Being an operator gives nothing,** unless the setting `op-permissions` (false) says so. So it is in the original since version 6 [CL]; its idea is a permission plugin. `soulplots.*` gives everything, `soulplots.admin` all admin permissions [BP]. An operator who types an admin command without the permission is told exactly this, because "my commands do not work" often means just that.
- **Numbered permissions** (`soulplots.plot.5`): the highest number a player has counts. Asked are the numbers up to `limit.max-plots` (127) [S]. **Without any number the limit is 0**, for plots, members and merging alike **[O10]**. `soulplots.plot.*` and `soulplots.admin` mean without limit [PH].
- **Packs** [PP]: `soulplots.permpack.basic`, `.basicflags` and `.basicinbox` contain the same permissions as in the original; the reference [lists them](reference.md#permission-packs).
  - **What somebody has denied stays denied,** each value of a flag too. Only what nobody has set is given. A pack can hold in one world only.
  - **A number somebody has set stays the limit:** the 4 plots of `soulplots.merge.4` in `basic`, and any amount for `feed` and `heal` in `basicflags`, count only without a number of the operator. As in the original, no pack has a number for plots or members: `soulplots.plot.<n>`, `.trust.<n>`, `.add.<n>` and `.deny.<n>` come besides.
  - **Every value** of the flags in `basicflags` is included, but only three of `gamemode`: not `spectator`. The original's list has no `.*` for `description`, `greeting`, `farewell`, `time` and `price`; without values these permissions would be of no use here, so the pack has them **[A]**.
  - Left out are permissions for which SoulPlots has no function of that name: `chat` (`toggle.chat` is there), `alias`, `description`, `set.description` (`set.desc`), `denied`, `untrust`, `undeny` (`remove`), `save` (`schematic.save` is not in the pack) and the flag `titleflag` (`titles`).

### 2.7 Messages

- All texts are ours, in language files with MiniMessage markup, English by default, the client's language with `enabled-components.per-user-locale` (off by default, as in the original [S]). Placeholders stand in braces.
- Texts players write themselves (greeting, farewell, description, plot title, alias, comments) may use colours; clicks never work, as with the original's default for `chat.click-event-actions-to-remove` [S].
- When an action is refused, the player gets a message in the chat that names the missing permission. **The same text as the one before is not repeated for 5 seconds; another text comes at once [O8].** This holds for every message of the plugin, answers to commands included. Refusals for things a player does not start knowingly (pressure plates, picking up items) are silent.
- **One look with all our plugins** instead of the original's colours (difference, section 25), described in SoulKit's `docs/chat-design.md`. Colours and name can be changed in one place, and each single text by its markup:

| What | Colour |
|---|---|
| Name in front of messages, `SoulPlots »` | gold of Soulshale, `#e6b04a`; the sign dark grey. The name is a setting; empty means none |
| Text | grey |
| Values: plot ids, names, amounts, permissions; titles of lists | white |
| What can be clicked or typed: commands, entries of lists, pages | gold of Soulshale |
| Refusals and mistakes | the reason red, the faulty word underlined; the way out behind it grey |
| Dots between parts of a line, arrows beside pages | dark grey |

- Lists have the name only in front of their title; the lines below are indented. A click that changes something only writes the command into the chat field.
- Greetings, farewells and the plot chat have the plot in front, not the plugin's name.
- Messages about entering and leaving go to the action bar with `chat.notification-as-actionbar` [S].

### 2.8 Long work

- Clearing, copying, merging, pasting and regenerating run in the background within a time budget per tick. The player hears at once that it began and, for long work, how far it is: first after 5 seconds, then every 5 seconds (`queue.notify-wait`, `queue.notify-interval`) [S].
- **One piece of work per plot at a time.** A second command for the same plot is refused with the name of the running one. While a plot is being cleared, moved, swapped, merged or unlinked, nobody may build on it, and pistons, fluids, falling blocks and explosions change nothing there.
- **Stopping the server** finishes the chunk at hand and remembers the rest; the work goes on after the start. A cleared or merged plot is therefore never left half done (difference, section 25). The original has a comparable setting only for roads, `persistent-road-regen` [S].
- **Copied, moved and swapped plots stay closed until the server has written their ground to the disk** (difference, section 25), usually for less than a minute after the ground is done. The player reads both: that the ground is done, and then that the plot is moved. Until then the plot is kept in files of its own, so a crash at any moment costs nothing: the work is done once more. If the server does not write, after `/save-off` for example, the console names the plots after `queue.disk-warning` seconds (120) and again each time that has doubled.

### 2.9 When something fails

- **Plot data cannot be read at the start:** all areas are closed. Nobody may build or claim, admins neither, because nobody can say whose the plots are; a message says so, and the damaged file is not written over. The original starts with what it could load **[A]**; then plots look unowned and can be claimed by strangers. That is loss of data, so we deviate.
- **An area's settings are faulty:** that area is closed the same way; the console names file, key and line. Its world still generates only if everything that shapes the ground could be read; otherwise the world is not started, so that no wrong chunks are written.
- **An unknown flag** in the data is kept. In the settings of an area it is kept, too, without effect, and named on the console; it closes nothing, because it may be that of another plugin.
- **`/plot reload` with a faulty file:** the old settings stay in force.
- **An error inside SoulPlots while deciding** means "refused", as Soulshale treats a failed handler.

## 3. Areas, plots and roads

### 3.1 Kinds of areas

| Kind | What it is | First version |
|---|---|---|
| `normal` | a whole world made of plots, without end | yes |
| `partial` | a rectangle of plots inside an ordinary world, or several of them | yes; terrain `none` and `all` in 0.1.0, `ore` and `road` after it |
| `augmented` | a whole world of another generator, with plots laid over it | after 0.1.0, for the server's own generators |
| single plot | one box in an ordinary world is one plot, made from a selection (`type = "single"`) | yes |
| worlds as plots | each plot is a world of its own (16.6) | *later* |

The first three names are the original's area types [JD]. Its **terrain** says what lies inside: `none` (only what the settings say), `ore` (the same with Vanilla's ores), `road` (Vanilla's landscape with roads through it), `all` (Vanilla's landscape, plots are only borders) [JD].

- A world can hold several `partial` areas. Each has a name, an own set of settings, and a lowest and highest plot id. Areas in one world must not overlap **[A]**.
- An area has a full name: the world, or `world:id` for areas inside a world [C]. Whoever names `world:id` in `/plot area create` means `partial`. With `type=augmented` the name may be a world that is there already.
- **Nothing outside of a partial area changes,** neither blocks nor beings nor biomes. Its box ends with its outermost cells, each with its half of the road.
- **Terrain `ore`** has the blocks of the settings, and in the filling of its plots, below the floor, the ores the world has at the same places: blocks whose names end in `_ore`, ancient debris and the blocks of raw ore in veins **[A]**. Roads, walls and what a schematic has laid stay without them **[A]**.
- **Terrain `road`** leaves the plots as the world makes them. Roads and walls are whole columns of the settings, so a road cuts through a mountain and crosses a sea at its height; what the landscape has in these columns is gone **[A]**. The road between merged plots becomes landscape, and `unlink` brings it back. `plot.schem` is not laid **[A]**.
- **Terrain `all`:** there are no walls, roads and signs, `merge` and `unlink` change only the data, and the commands for roads are refused.
- **What comes back on `clear` and `delete`** in an area with a landscape is what the generator of the world makes there, without what was built before the area existed. For the terrain `all` the setting `generator.restore_terrain` decides. It is on for areas made by command, whose question says so, and off for those in files, so that an area of 0.1.0 or one taken over never loses its ground without a word: then `clear`, `move` and `regen` are refused as before, and `delete` leaves everything on the plot (difference, section 25).
- **Chests and other containers of the landscape come back empty,** and the villagers and animals of structures do not come back: clearing a plot again and again would give things each time (difference, section 25).
- **An `augmented` area** is a world of the server's own generator. Roads are put into new chunks. **Chunks that were made before the area existed stay as they are,** without roads, until `/plot regenallroads` lays them there; a world that is loaded while it becomes an area gets roads in new chunks from the next time on that it is loaded. Biomes are those of the world, except in partial areas with the terrain `none` and `ore`, which have `plot.biome`.
- **A partial area with the terrain `road`** gets only its roads and walls when it is made; its plots stay as they are. `/plot area regen` makes its plots anew as well.

### 3.2 The grid

An area with plot size `s` (42) and road width `r` (7) repeats every `s + r` blocks in both directions. Each cell holds one plot and its share of the road.

```
          r          s = 42            r
      +------+----------------------+------+
      | road |  road (wall at edge) | road |
      +------+----------------------+------+
      | road |                      | road |
      |      |      plot 1;1        |      |
      |      |                      |      |
      +------+----------------------+------+
```

- A plot reaches from the lowest to the highest block of the world; only its ground plan is limited.
- **The wall** is the outermost line of road blocks around a plot. It belongs to the road: owners cannot break it, but may change it with `/plot set wall` and `border` (12.2). With road width 0 there is neither road nor wall **[O1]**.
- **Position, to the block [O1]:** with cell size `c = s + r`, plot `X;Z` lies in the cell that starts at block `(X - 1) · c`, `(Z - 1) · c`. So the cell of 1;1 starts at block 0, that of 0;0 at `-c`; negative ids go on in the same way. Inside a cell, along each axis:

| Blocks of the cell | What |
|---|---|
| 0 to `ceil(r/2) - 1` | road; the last of them is the wall |
| `ceil(r/2)` to `ceil(r/2) + s - 1` | plot |
| the remaining `floor(r/2)` | road; the first of them is the wall |

- So an odd road has its extra block on the low side (north and west of the plot). Examples: 42/7 has the plot at 4 to 45 and walls at 3 and 46; 20/6 has it at 3 to 22, walls at 2 and 23. Width 2 is only two walls, width 1 one wall shared by both neighbours, width 0 nothing.
- **Heights [O1]:** bedrock at -64, `plot.filling` up to 61, `plot.floor` at 62; the wall's body reaches 62, its top lies at 63 (all with the default heights).
- **The sign** of a claimed plot hangs outside on the north wall at its west end: one block west and two blocks north of the plot's first block, in the layer above the floor (63), facing north **[O1]**. Its four lines, on the front only, are `ID: ` in gold with the id in gray, `Owner:` in gold, the owner's name in gray, and `Claimed` in dark gray; nothing is bold and the text does not glow **[O18]**. The colours are settings of ours (`colors.sign-label`, `sign-id`, `sign-owner`, `sign-claimed`).
- `X` grows to the east, `Z` to the south **[O1]**.

**Finding the plot at a block** is arithmetic plus one look into a table (section 24). It never depends on how many plots exist.

### 3.3 What a plot has

| Part | Notes |
|---|---|
| id | the pair of numbers inside its area |
| owner | a player's UUID, or the server (`server-plot` flag) |
| added, trusted, denied | lists of UUIDs; `*` stands for everybody |
| alias | a name, unique in its area **[O9]** |
| description | the flag `description` |
| home | a position in the plot, or the area's default |
| merged directions | which of the four neighbours it is joined with |
| flags | only those set on this plot |
| ratings, comments | section 14 |
| time of claiming | shown by `info` and a placeholder |
| marked as done | since when |

A plot without an owner has nothing: it is not stored. **Merged plots may have several owners** [PH, RN]; members, flags, home and alias are those of the whole.

### 3.4 Heights

- `world.min_height` and `max_height` limit where players may build. The defaults are -63 and 320, while blocks are generated from -64 to 319 [W]. The effect is that the lowest layer cannot be touched. Going past it needs `soulplots.admin.build.heightlimit` [BP].
- With `plot.bedrock` the lowest layer is bedrock. Nobody breaks it without `soulplots.admin.destroy.groundlevel` [C, BP].

## 4. Who may do what

### 4.1 Tiers

| Tier | How one gets it | Enter | Build and use | Edit with SoulEdit, `/plot set`, manage |
|---|---|---|---|---|
| Owner | claiming, buying, `setowner` | yes | yes | yes |
| Trusted | `/plot trust` | yes | always | edit with SoulEdit: yes; manage: no |
| Added ("member") | `/plot add` | yes | **only while an owner is online** | no |
| Guest | everybody else | yes | no | no |
| Denied | `/plot deny` | no | no | no |

Source: [M]. More exactly:

- **Added players** may build while at least one owner of the (merged) plot is online anywhere on the server; one owner is enough for all its parts. On a plot of the server they may always build **[O2]**.
- **Every owner of a merged plot** has all rights on the whole of it, also to set flags, add members and unlink **[O2]**.
- **A plot of the server** has no other owner: whoever owned it before can neither build nor manage it any more **[O2]**.
- `*` in a list gives everybody that tier. Who is named in one list counts as named there, whatever `*` says elsewhere: with `*` trusted, a denied player stays out; with `*` denied, a trusted player comes in and builds **[O3]**.
- An owner cannot be added, trusted or denied. A player stands in at most one of the three lists: `add`, `trust` and `deny` move the player there. `*` is an entry of its own and stays when names come and go **[O3]**.
- Management commands (members, flags, home, alias, clear …) belong to owners. Everyone else needs the command's admin permission.

### 4.2 The decision

Whoever asks "may this player do this to this block" gets the answer in this order:

1. **Not in a plot area:** SoulPlots has no opinion. **Work is running on the plot** (2.8): refused, also for owners and admins and for everything that moves items, because blocks and items would be lost or doubled; only `/plot debugallowunsafe` (17.6) gets past it.
2. **Admin:** the player has the bypass permission for this kind of action and place (4.3): permitted.
3. The plot is **done** and `done.restrict-building` is on: refused for building.
4. **Road:** the road's flags decide (`road.flags` of the area); without one, refused.
5. **Unowned plot:** refused.
6. **Owned plot:** the player is owner, trusted, or added with an owner online: permitted. Otherwise the flags of this action decide (section 5); without one, refused.

A flag's value is the plot's own, else the area's default (`flags` in `worlds.toml`), else the flag's built-in default (section 7).

**Things that act without a player** (pistons, water, dispensers, explosions) belong to the plot or road they stand on. They may act inside the same (merged) plot and nowhere else (section 6).

### 4.3 Bypass

| Permission (behind `soulplots.admin.`) | Effect |
|---|---|
| `build.<place>`, `destroy.<place>`, `interact.<place>`, `projectile.<place>`, `pve.<place>`, `vehicle.break.<place>` | does this action at this place; `<place>` is `road`, `unowned` or `other` (a stranger's plot) |
| `pvp` | hits players where PvP is off |
| `entry.denied`, `entry.forcefield`, `exit.denied` | enters although denied, is not pushed by `forcefield`, leaves in spite of `deny-exit` |
| `build.heightlimit`, `destroy.groundlevel` | 3.4 |
| `interact.blockedcommands` | uses commands that `blocked-cmds` forbids |
| `flight` | keeps flying where `fly` forbids it |

The original documents that `build.other` and `destroy.other` work only together with `interact.other` [BP]. We keep the names and drop this trap: each works alone (difference, section 25).

`/plot info` and refusals tell admins when only a bypass lets them act, so that "protection does not work" is quickly explained.

## 5. What counts as which action

The catalogue of actions (what is a door, a container, a vehicle, an animal; who stands behind an arrow, a potion or a burning TNT) is the same as in [SoulGuard's specification, sections 4.1, 5 and 6](https://github.com/hthoene/SoulGuard/blob/main/docs/specification.md#5-what-counts-as-which-action), which was observed in detail. SoulPlots must not build it a second time (23.3). What differs is only which flag of the plot lets a stranger do it.

**Blocks**

| What a stranger does | Permitted by |
|---|---|
| break a block, fill a bucket | `break` with this block in its list |
| place a block, empty a bucket | `place` with this block; for a bucket the fluid **[A]**, never `use` with the clicked block [IS 4851] |
| put out one's own fire in a cauldron or in powder snow | `use` with the cauldron, `break` with the snow **[A]**; refused silently [IS 3034] |
| use a spawn egg, on a block or on water | needs building rights **[A]** [IS 2245]; for members only if the area allows `event.spawn.egg` (16.4) |
| use a door, button, lever, container, bed, anvil … | `use` with this block |
| step on a pressure plate | `use` with this block, or `device-interact`; refused silently **[O4]** |
| walk through a tripwire | always permitted **[O4]** |
| set off a sculk sensor | `sculk-sensor-interact` [RN 7.0.0]; refused silently |
| fill or empty a cauldron, put food on a campfire, put out a candle, light TNT, shear a pumpkin, bone meal on a crop | `use` with this block **[O4]** |
| change a block with what one holds: tools on earth, grass and logs, bone meal on earth, wax on copper, an ender eye into its frame, lighting a candle or campfire | *not* by `use`; needs building rights **[O4]**. A campfire is lit like a fire, so `place` with `fire` permits it, too **[A]** |
| edit or colour a sign | `edit-sign`; `use` with the sign is not enough [RN 7.2.1] |
| take a book from a lectern | `use` with the lectern, but not if `lectern-read-book` is true |
| light a fire | `place` with `fire` in its list, whatever block is clicked **[A]**; `block-ignition` false stops everybody |

`use '#signs'` lets strangers use shops made of signs, the original's own advice [CS].

**`use` opens everything one right-clicks [O4]:** doors, trapdoors, gates, levers, buttons, repeaters, comparators, daylight detectors, note blocks, jukeboxes, cakes, cauldrons, composters, flower pots, lecterns, bookshelves, decorated pots, respawn anchors, dragon eggs, hives, berry bushes, redstone ore and wire, beacons, and all containers and work tables. `device-interact` sounds as if it did the same, but concerns pressure plates only: none of 57 kinds of blocks tried reacted to it.

**Beings and things**

| What a stranger does | Permitted by |
|---|---|
| hurt an animal, an iron golem | `animal-attack`, or `pve` **[O4]** |
| hurt a tamed animal | `tamed-attack`, or `pve`; `animal-attack` is not enough **[O4]** |
| hurt a villager or an allay, break an end crystal, hit an interaction entity | `pve` only **[O4]** |
| hurt a monster | `hostile-attack`, or `pve` |
| hurt another player | `pvp`: for everybody, members too |
| feed, breed, shear, milk an animal | `animal-interact`; it covers tamed ones, too **[O4]** |
| the same with a tamed one | `tamed-interact` |
| use a monster (name, lead) | `hostile-interact` |
| trade with a villager | `villager-interact` |
| right click on a player | `player-interact`; refused without a message, because the click does nothing by itself |
| place, break paintings, frames, leash knots | `hanging-place`, `hanging-break`; turning what is in a frame: `misc-interact` **[O4]** |
| place, use, break armour stands and similar, cushions among them **[A]** | `misc-place`, `misc-interact`, `misc-break` |
| light the TNT inside a sulfur cube, give the cube a block or take it | `hostile-interact` **[A]** |
| use interaction entities | `interaction-interact` [JD] |
| place, ride, break a boat or minecart | `vehicle-place`, `vehicle-use`, `vehicle-break` |
| shoot, throw | `projectiles` for guests; on other people's plots without the flag: `soulplots.projectile.other`, on unowned ones `soulplots.projectile.unowned` [C] |
| throw a wind charge | `wind-charge` **and** `projectiles` [RN 7.6.0] |
| fish | `fishing` [RN 7.3.6] |
| pick up items | permitted, unless `drop-protection` |

- **Owner, trusted and (with an owner online) added players** may do all of this, except hurting players without `pvp`.
- **Things with two halves** (doors, beds, tall plants) ask at both halves: neither may lie on the wall or beyond [IS 3483]. A double chest is asked at both halves when it is opened.
- **A bucket** is asked at the block that gets or loses the fluid, not at the one clicked: a slab or fence in the wall belongs to the road [IS 4639].
- **What one holds is a question of its own:** a block that `use` opens permits no bucket, block or being at that place, also while sneaking; and food or a book in the hand opens no container [IS 945].
- **Animals and monsters that hurt a member** are not a matter of protection; `invincible` stops all damage.
- **Members and PvE:** members may hurt animals and monsters on their plot without any flag **[A]**.
- Where a being fits several categories, attacking asks for the narrowest one (tamed before animal); using a tamed animal is permitted by either of `animal-interact` and `tamed-interact` **[O4]**.

## 6. Edge cases at plot borders

The rule behind all rows: a thing belongs to the plot it is in; the road, walls included, belongs to nobody. A merged plot is one plot, with its former road inside.

| Case | What happens |
|---|---|
| **Piston** at the edge | Moves only blocks whose old and new place are in its own plot. One block beyond, the wall included, stops the whole movement **[O6]**. Slime and honey machines, extended pistons that are placed, and pistons without a head are the same case [IS 1484, 2729]. In a merged plot the former road is inside, so pistons work there [IS 4232]. |
| Pistons placed over the edge by an edit | Stopped the same way. In the original only with `redstone.detect-invalid-edge-pistons` [S]; for us it costs nothing extra, because every piston is asked anyway. |
| **Water and lava** | Flow only inside their plot, never over the wall, on the road or into a neighbour **[O6]**. `liquid-flow` disabled stops them inside, too; enabled lets them flow where the area forbids it. On the road they stand still; also as wall or border, for which `/plot set border water` may choose them [IS 4925]. Flowing water carries no being out of the plot past a cap **[A]**. Below the lowest and above the highest height to build at, the same holds [IS 3582]. |
| **Dispenser** | May place, light or empty only inside its plot, whatever the item is: buckets, boats, armour stands, spawn eggs (only with `event.spawn.egg`), TNT, and items whose data (`dispense_behavior`, since 26.4) makes the dispenser do something. Arrows from it carry its plot. |
| **Hopper** | Pulls and pushes only inside its plot; on refusal nothing moves, and nothing breaks **[A]**. A minecart with a hopper takes items as long as it and the container are well inside one plot, whoever pushed it there **[A]**. |
| **Explosion** | Destroys blocks only with `explosion` true, and only in the (merged) plot where it started: the road, the wall and other plots stay, even if `explosion` is on there, too. Beings and players are hurt only with `pve` true, whoever is behind it, the owner as well, and only in this plot **[O6]**, **[O19]**; with `pve` alone it breaks nothing and hurts all the same. TNT, a minecart or a sulfur cube with TNT that moved into another plot after it was lit or put down breaks nothing there **[A]**; a wither breaks no wall [IS 4049]. With `general.always-show-explosions` the effect is seen even if nothing breaks [S]. |
| **Falling sand, anvils, dripstone, sulfur spikes, icicles** | Fall inside their plot, over a merged plot's former road too. Over the wall, the road or another plot they disappear, without an item **[O6]**; also when they come through a portal. |
| **Trees, huge mushrooms** | Only the blocks inside the plot of the sapling grow, also if the next plot has the same owner; a sapling on the road stays one. With bone meal the player also has to be allowed to build there. |
| **Bone meal** | Lets something grow only inside the plot, however narrow the road is, each block on its own. Both halves of a tall plant grow or none. If nothing may grow, a player keeps the bone meal. |
| **Grass, vines, mycelium, sculk, fire, melons and pumpkins** | Spread only inside the plot, each with its own flag (7.3); a melon is where its stem is. |
| **Arrow, potion, trident** | The shooter counts at the place of the hit; a cloud belongs to whoever threw it, so it harms nobody whom they may not hurt there **[A]**. |
| **Mob that walks out** | With `paper-components.entity-pathing` (on by default) mobs plan no way out of their plot [S]. That holds most animals and monsters, not those that fly or drift freely, such as ghasts, bats and squids, nor endermen (tried, section 13.1 of the plan). A mob that gets out in spite of that is removed on the road only if the area says so (17.7). |
| **Copper golem, jukebox under a chest** | As a hopper. A golem belongs to the plot where it was built: led to another one it carries nothing there **[A]**. Of a jukebox both discs stay |
| **Boat, minecart** | May not leave the plot with nobody in it **[A]** [IS 1633]. Guests can push them by walking into them, as in the original [IS 3552]; `strict.pushing-vehicles` closes that (20.4). With a rider: the rider's rights at the new place count. |
| **Leashed or ridden animals on the road** | Stay, unless `kill-owned-road-mobs`. |
| **Pushes** | As in the original **[O19]**. Owner, members and guests are the same here. **Explosions** push players in survival mode and beings with `pve`, players in creative mode with `pve` and `explosion`; whoever flies is never pushed. A **player's wind charge** pushes players, also the one who has thrown it, only with `explosion` and `pvp`, and beings where the thrower may hurt them; that of a breeze needs `explosion` and `pve`. The **smash of a mace** pushes everybody beside a target that may be hit; `strict.mace-pushes` closes that (20.4). The gust of the enchantment "wind burst" pushes players with `explosion`. |
| **Lit creeper** | Breaks something only where whoever lit it may light one (`hostile-interact` for guests), so nobody brings one from outside **[A]**. One that explodes by itself counts as a being of the plot it is in. |
| **Beacon** | Acts only on players in its own plot (`disable-beacon-effect-overflow`, on by default) [S]; `beacon-effects` false switches it off in this plot. |
| **Ender pearl, chorus fruit** | As going there on foot: refused where the player is denied. |
| **Portal** | With `deny-portals` none can be made. A nether portal that would place blocks outside its plot is refused. |
| **Player pushed over the border** | Entry rules hold for every way of getting there: walking, riding, gliding, flying as a spectator, pistons, teleports also from another world, getting onto a boat, animal or cushion beyond the border and getting off there [IS 3008, 861, 3782]. |
| **Sponge, wind charge, dragon egg** | A sponge dries only its plot; a wind charge moves doors and buttons only where its thrower may use them; the dragon egg jumps only inside the plot. |

In partial areas inside an ordinary world the same holds at the outer edge. The wilderness outside is not protected; things from outside may not act inwards.

## 7. Flags

### 7.1 How flags work

- Types: yes/no; number; choice; list of blocks (names, states, tags like `#signs` [VT]); list of words; text; an interval with an amount.
- `/plot flag set` replaces the value, `add` (which begins with the area's list if the plot has none **[A]**) and `remove <value>` change lists; for all other types `add` is the same as `set`. `remove` without a value deletes the flag from the plot, and the area's default holds again.
- Each flag needs `soulplots.set.flag.<flag>`, and each value `soulplots.set.flag.<flag>.<value>`; `.*` covers all values [F]. For numbers, `soulplots.set.flag.mob-cap.20` allows values up to 20 **[O10]**. For lists each value needs its own permission: `use` with `stone,dirt` fails if only `.stone` is granted **[O10]**.
- Names have at most 64 characters **[A]**. A flag of another plugin is registered while plugins load (22.4).
- Flags of the road stand in the area's `road.flags`, defaults for all plots of an area in `flags` [F]. A default counts like a value of the plot, but `info` shows it separately.
- Merged plots: when two plots are joined, flags, name and description of the **base plot** win, whichever plot the command was given from; flags only the other one has are added; lists of the same flag are **not** joined. Added, trusted and denied players of both are joined **[O5]**. Whoever then stands in two lists counts as denied **[A]**.
- **Values:** unknown blocks and tags are refused; tags work with and without `minecraft:`. `true` and `false` are accepted for `fly` and `liquid-flow`. Tags follow the data packs: after `/reload` each list has the blocks its tags have now, without a restart and without a change of the plot. A tag that is gone stays in the list, stands for no block until it is back, and is named once on the console **[A]**. Negative prices are refused **[O11]**. `use *` is stored as `air` by the original, which helps nobody; we refuse it with a hint (difference, section 25).

In the tables, "default" is the built-in value. "Who" says whom the flag concerns: **guests** (everybody without building rights) or **all**.

### 7.2 Building and using (guests)

| Flag | Type | Default | Effect |
|---|---|---|---|
| `break`, `place`, `use` | blocks | empty | strangers may break, place, use these blocks |
| `edit-sign` | yes/no | no | strangers may write on and dye signs, on the road too |
| `device-interact`, `sculk-sensor-interact`, `interaction-interact` | yes/no | no | step on pressure plates (5), set off sculk sensors, use interaction entities |
| `lectern-read-book` | yes/no | no | *true* keeps strangers from taking books, reading stays possible |
| `hanging-place`, `hanging-break` | yes/no | no | paintings, frames, leash knots |
| `misc-place`, `misc-interact`, `misc-break` | yes/no | no | armour stands and other things |
| `vehicle-place`, `vehicle-use`, `vehicle-break` | yes/no | no | boats and minecarts |
| `animal-attack`, `animal-interact` | yes/no | no | animals |
| `tamed-attack`, `tamed-interact` | yes/no | no | tamed animals |
| `hostile-attack`, `hostile-interact` | yes/no | no | monsters |
| `villager-interact`, `player-interact` | yes/no | no | villagers, other players |
| `projectiles` | yes/no | no | shoot and throw |
| `wind-charge` | yes/no | no | wind charges, together with `projectiles` |
| `fishing` | yes/no | no | fishing rods |
| `prevent-creative-copy` | yes/no | no | *true* keeps strangers from copying a block with its contents (pick block with data) |
| `drop-protection` | yes/no | no | *true* keeps strangers from picking up items |

### 7.3 Fighting, beings and nature (all)

| Flag | Default | Effect |
|---|---|---|
| `pvp`, `pve` | no | players may hurt players; strangers may hurt beings |
| `invincible` | no | players take no damage |
| `keep-inventory` | no | nothing is lost on dying |
| `explosion` | no | explosions break blocks |
| `block-burn`, `block-ignition` | no, yes | fire destroys blocks; fire can be lit |
| `mob-break`, `mob-place`, `entity-change-block` | no | beings break, place or change blocks; trampling farmland is a change **[A]** |
| `projectile-change-block` | no | projectiles change blocks (light TNT, break pots) [RN 7.3.0] |
| `tile-drop` | yes | broken blocks drop items [RN 7.3.7] |
| `item-drop` | yes | players may drop items |
| `instabreak` | no | blocks break at once in survival |
| `beacon-effects` | yes | beacons act |
| `weaving-death-place` | no | cobwebs from the "weaving" effect [RN 7.4.0] |
| `redstone` | yes | redstone works |
| `disable-physics` | no | *true*: blocks are not updated by their neighbours |
| `liquid-flow` | `default`: they flow **[O11]** | `enabled`, `disabled`: fluids flow |
| `crop-grow`, `grass-grow`, `kelp-grow`, `mycel-grow`, `vine-grow` | yes | grow and spread |
| `concrete-harden` | yes | powder becomes concrete in water |
| `leaf-decay` | yes | leaves decay |
| `copper-oxide`, `coral-dry`, `soil-dry` | no | copper weathers, coral dies, farmland dries |
| `ice-form`, `ice-melt` | no | ice forms, melts |
| `snow-form`, `snow-melt` | no, yes **[O11]** | snow forms, melts |

**Caps:** `entity-cap` (all beings and things), `mob-cap` (animals, villagers, tamed, monsters), `animal-cap` (animals, villagers, tamed), `hostile-cap`, `misc-cap` (projectiles, hanging and other things), `vehicle-cap`: whole numbers, unlimited by default [F]. A new being above the cap does not appear; existing ones stay. `/plot caps` shows used and allowed numbers. The whole merged plot counts as one, its former road included [IS 4338], and so do things on the inner side of the wall [IS 870]. A being that comes in from outside, by water, on a lead or in a vehicle, counts from then on, so that a cap reached that way lets nothing new appear [IS 2063]. Counting is described in section 24, because the original's way is a known cost.

- What a player puts up or shoots above a cap is refused before the item is used up, with a message that names the flag **[A]**.
- Dropped items, experience, falling blocks and lit TNT count nowhere: one that does not appear would be lost **[A]**. Neither is a being kept away that turns into another one or comes through a portal; it counts afterwards **[A]**.

**Details:**

- `redstone` false also stops pistons that need no wire, beside a block of redstone for example **[A]**.
- `invincible` keeps nobody from dying in the void or by `/kill`, or they would fall for ever **[A]**.
- `tile-drop`, `instabreak`, `beacon-effects` and `disable-physics` hold where the block is; a beacon acts only if both its own plot and that of the player have it on **[A]**.

### 7.4 Entering and being there

| Flag | Type, default | Effect |
|---|---|---|
| `greeting`, `farewell` | text | message on entering, leaving, with the name of the plot in front; colours and placeholders of other plugins work [PH] |
| `plot-title` | two texts in quotes | title and subtitle on entering instead of the usual ones |
| `titles` | `true`, `false`, none | show the title; none follows `titles.display-titles` |
| `notify-enter`, `notify-leave` | no | owners online are told who comes, goes; not for players with `soulplots.flag.notify-enter.bypass` or `-leave.bypass` |
| `gamemode`, `guest-gamemode` | game mode | for everybody; for guests only, which wins over `gamemode` for them. Not for `soulplots.gamemode.bypass` |
| `fly` | `enabled`, `disabled`, `default` | flying. The flags page calls it yes/no; `true` and `false` are accepted |
| `time` | number | the time of day players see |
| `weather` | `rain`, `clear` | the weather players see |
| `music` | item name of a disc | plays the disc |
| `feed`, `heal` | seconds, amount | food, health at this interval; amount missing: 1 point **[O11]**; interval 0 is refused |
| `deny-exit` | no | nobody can leave on foot, riding, with a pearl or through a portal, except owners and `soulplots.admin.exit.denied` **[A]**. Commands and other plugins do get players out, or nobody could help them **[A]** |
| `forcefield` | no | strangers near an owner or member are pushed away, by default within 5 blocks (`forcefield.radius`, `forcefield.strength`) **[A]**; not with `soulplots.admin.entry.forcefield` |
| `untrusted-visit` | yes | *false*: only trusted players may visit by command [RN 6.1.0] |
| `deny-teleport` | `members`, `nonmembers`, `trusted`, `nontrusted`, `nonowners` | this group cannot teleport here; pearls and chorus fruit count as walking in **[A]** |
| `deny-portals`, `deny-portal-travel` | no | no portals made; no travel through portals |
| `blocked-cmds` | list | commands strangers cannot use here, also with the plugin's name in front. Of `/plot` all names count; the other names of other commands not yet, since Soulshale does not say which belong together |
| `chat` | yes **[O11]** | *false*: no plot chat here |

### 7.5 About the plot

| Flag | Type, default | Effect |
|---|---|---|
| `description` | text | shown by `info` |
| `price` | number | the plot is for sale (19.2) |
| `hide-info` | no | *true*: `info` tells strangers nothing; `-f` with `soulplots.admin.info.force` does |
| `no-worldedit` | no | *true*: no edits with SoulEdit, not even by the owner |
| `server-plot` | no | the server owns the plot; expiry leaves it alone |
| `keep` | time or `true` | expiry leaves the plot alone, for ever or until then [JD]; entered as a span (`1d`, `5w3h`) **[O11]** |
| `done`, `analysis` | internal | set only by `/plot done` and the analysis of plots |

**Removed in the original** and therefore not here: `hanging-interact`, `sleep`, `fire-spread` [RN 6.1.0]. The import names them.

## 8. Entering, leaving, flying

- **Entering** means that the feet reach a block of another (merged) plot. Everything in this section happens once per change of plot, not per step.
- **Order on entering:** denied? then the player goes back to the last allowed place. Otherwise: farewell and restored settings of the old plot, then game mode, flying, time, weather, music, title, greeting and notices of the new one.
- **Told once:** `greeting`, `farewell` and the notices come in the chat, or above the hotbar with `chat.notification-as-actionbar`. Nobody is greeted for joining on a plot **[A]**.
- **Taking back:** on leaving, game mode, flying, time, weather and music return to what the world gives. The original stores a flight state for players who leave the server [JD]; we do the same for flight and game mode, so nobody comes back in creative mode after a crash.
- **Title:** plot id or alias and owner, for `titles-fade-in`, `-stay`, `-fade-out` ticks (10, 50, 20) [S]; as action bar with `titles-as-actionbar`. Not on unowned plots; on plots of the server only with `display-default-on-server-plot`. A plot's own `plot-title` is shown in any case. `/plot toggle titles` switches it off for oneself.
- **Denied while standing there** (`/plot deny`, `*`): the player is brought out at once. So is everybody who is online in the plot and denied by `*`. Who was denied while away is brought out on joining, and nobody respawns in a plot that denies them [IS 3070]: they appear at the spawn of the world instead. The way out leads to the road north of the plot.
- **Kick:** `/plot kick` sends a player to the road beside the plot or, if that is not possible, to the world's spawn **[A]**.
- **Riders** are asked like walking players, on boats and minecarts, horses and all other animals, whether they steer or sit behind. Whoever may not go on gets off, but not over more than three blocks of air: there the mount just stops.
- **On joining and after death:** with `teleport.on-login` and `teleport.on-death` (both off) players come to their oldest plot, without `teleport.delay`. Whoever has none stays.
- **Closed areas** (2.9) let nobody in from outside; who is there can move and leave.
- **World border:** with `world.border` the border follows the plot claimed farthest from the centre, plus `border_size` plots [WR, RN 7.2.0]. It grows with claims and shrinks on a restart **[A]**. Players see it as Minecraft's border, each for themselves, and no step, vehicle or teleport leads across; whoever is outside already can come back. Claiming is not limited by it: `/plot auto` makes it grow. Permission to pass it: `soulplots.admin.border.bypass`; the original has one, too [RN 6.1.4], but its pages do not name it.

## 9. Getting and giving up plots

> **`/plot claim [schematic]`** (`c`) · `[plot]` · `soulplots.claim` · common · player

- Takes the unowned plot. Conditions: below the player's limit or a grant is left (9.1), no work running on it, inside the world border, money if the area asks for it.
- **Inside the world border** means the whole plot without its walls; `auto` passes over the others. While a border moves, the smaller size counts, because the plot has to be inside afterwards, too **[A]**.
- With `schematic.specify_on_claim` the player may name one of the area's `schematic.schematics`; each needs `soulplots.claim.<schematic>`, or `soulplots.admin.command.schematic`. Without a name and with `schematic.on_claim`, the area's `schematic.file` is pasted [SC]. The plot belongs to the player at once, the schematic follows. If its file is missing or damaged, nothing is claimed.
- `auto` takes a schematic in the same way, but only for a single plot: several that are joined at once have the size of no schematic, so naming one for them is an error and `schematic.on_claim` does not apply to them **[A]**.
- Afterwards: the wall's top changes to `wall.block_claimed`, a sign appears (`plot.create_signs`), the player is brought to the plot with `teleport.on-claim` (on), and neighbours with the same owner are joined if `plot.auto_merge` is on, within the limits and for the price of merging [RN 7.0.0].
- **Joining on claiming** is `/plot merge auto` as a second step, with a payment of its own. It needs `soulplots.merge.<n>` for all of them together, but not `soulplots.merge`, as for a square of `auto`. If limit, money, running work or another plugin is against it, the claim stays and the player reads why. A schematic is laid first, then the roads go. Buying a plot joins nothing **[A]**.

> **`/plot auto [length,width] [schematic]`** (`a`) · `soulplots.auto` · common · player

- Finds the first free plot in rings around 0;0, claims it and brings the player there (`teleport.on-auto`, on). The order is 0;0, 0;1, -1;1, -1;0, -1;-1, 0;-1, 1;-1, 1;0, 1;1, then 1;2, 0;2 and so on around the next ring **[O5]**. Plots given up get used again. Outside an area it uses the server's only area, or asks for a world **[A]**.
- `2,2` claims a square of plots and joins them: `soulplots.auto.mega`, at most `claim.max-auto-area` (4) plots [S], and within `soulplots.merge.<n>`. Each plot counts for the limit and costs the price of claiming; joining them costs nothing more **[A]**, because one asks for one thing.
- Two players at the same moment never get the same plot.

> **`/plot delete`** (`dispose`, `del`) · `[plot]` · `soulplots.delete` · `…admin.command.delete` · common · plot

- After confirmation: the plot is cleared, owner, members, flags, name, home, ratings and comments are gone, the roads of a merged plot come back, the wall's top changes back, the sign goes. The area's `economy.prices.sell` is paid out, for a merged plot once per plot in it **[O12]**. A used grant does not come back [C].
- Before that, a backup is made if backups on destructive commands are on, and deleted again at once with `backup.delete-on-unclaim` (15.3). We keep it for 24 hours, **for admins only** (difference, section 25), because a deleted plot cannot be brought back otherwise.

> **`/plot setowner <player | none>`** (`owner`, `so`, `seto`) · `[plot]` · `soulplots.admin.command.setowner` · common · plot

- **Needs the admin permission even for one's own plot:** in the original `plots.set.owner` alone is refused **[O13]**. The new owner is told, not asked. `none` takes the owner away without clearing; the plot is free afterwards.
- For merged plots, the whole gets the new owner; it stays merged **[O5]**.

### 9.1 Limits and grants

- **Limit:** `soulplots.plot.<n>` per area, or over all areas with `limit.global` (off) [S]. Without any number a player cannot claim. Each plot inside a merged one counts [PH]; plots marked done count with `done.counts-towards-limit` (on).
- **Grants:** `/plot grant add <player>` gives one plot beyond the limit; it is used up when claiming above the limit. `/plot grant check [player]` shows how many are left [C]. A square of `auto` takes as many grants as it goes beyond the limit. A claim that fails gives them back, and buying a plot uses them up in the same way.

> **`/plot grant <check | add> [player]`** · `soulplots.grant`, `.check`, `.add` · rare · any

> **`/plot buy`** · `[plot]` · `soulplots.buy` · rare · player: section 19.2.

## 10. Members

> **`/plot trust <player,… | *>`** (`t`) · `soulplots.trust` · common · plot
>
> **`/plot add <player,… | *>`** · `soulplots.add` · common · plot
>
> **`/plot deny <player,… | *>`** (`d`, `ban`) · `soulplots.deny` · common · plot
>
> **`/plot remove <player,… | *>`** (`r`, `untrust`, `ut`, `undeny`, `ud`, `unban`) · `soulplots.remove` · common · plot
>
> **`/plot kick <player | *>`** (`k`) · `soulplots.kick` · common · plot
>
> **`/plot leave`** · `[plot]` · `soulplots.leave` **[A]** · rare · player

All take `[plot]` in front. For other people's plots: `soulplots.admin.command.<command>`.

- `soulplots.trust.<n>`, `.add.<n>`, `.deny.<n>` limit how many entries a list may have; `.everyone` is needed for `*` [C]. **Without a number nobody can be added [O10]**, `soulplots.trust` alone is not enough; the packs do not contain the numbers either. Because this is easy to miss, the refusal names the permission.
- `remove` takes the player out of all three lists at once [RN 7.2.1], whichever alias is used. `remove *` takes out only the entry `*`; those who are named stay **[O3]**.
- `deny` brings the player out if online. Players with `soulplots.admin.entry.denied` cannot be kept out; the answer says so.
- `kick` brings out neither owners nor players with `soulplots.admin.entry.denied`, and `kick *` spares the one who types it **[A]**. Whoever is brought out arrives on the road before the plot, without roads where one appears in the world **[A]**.
- `leave` takes oneself off the plot of somebody else [RN 6.1.0]. It does not undo a denial.

## 11. Finding and visiting plots

> **`/plot info [category] [-f]`** (`i`) · `[plot]` · `soulplots.info` · common · plot

- Shows id, alias, owner, biome, size, whether one may build, last time an owner was seen, flags, members, denied players, rating, description, time of claiming. A category shows only that part: `members`, `alias`, `biome`, `seen`, `denied`, `flags`, `id`, `size`, `trusted`, `owner`, `rating` [C].
- `/plot info 3;-2` works too. The biome is asked only where the chunk is loaded.
- Strangers learn nothing about plots with the flag `hide-info`, except with `-f` and `soulplots.admin.info.force`.

> **`/plot list <filter> [page]`** (`l`, `find`, `search`) · `soulplots.list` and `soulplots.list.<filter>` · common · any

- Filters [C]: `mine`, `shared` (added or trusted), `world`, `area`, `all`, `top` (by rating), `forsale`, `unowned`, `unknown` (owner's name not known), `done`, `expired`, a player's name, a world's name (`soulplots.list.world.<world>`), `fuzzy <text>` (alias, owner, id).
- The names of players need `soulplots.list.player`. Plots stand by age, the oldest first, those of `top` by their rating, the best first **[A]**.
- Each entry can be clicked: visit. Lists over 100,000 plots are put together in the background and paged (24).

> **`/plot visit <player | alias | X;Z | area;X;Z> [area] [#]`** (`v`, `tp`, `teleport`, `goto`, `warp`) · `soulplots.visit` · common · player
>
> **`/plot home [area] [# | alias | X;Z]`** (`h`) · `soulplots.home` · common · player

- `#` counts a player's plots: 1 is the oldest and the default; `-1`, `last` or `n` the newest [C]. A merged plot counts once. With `teleport.per-world-visit` plots are ordered by world first; `teleport.visit-merged-owners` (on) finds merged plots for all their owners [S].
- A text is read as an id, then as the name of a plot, first in the area one is in, then as the name of a player **[A]**.
- Permissions for the goal: `soulplots.visit.owned` (one's own), `.shared` (added or trusted), `.other` (strangers'), `.unowned`; `soulplots.admin.visit.untrusted` in spite of `untrusted-visit false` [C].
- **Where one arrives:** the plot's home, else the area's `home.default`, for strangers `home.nonmembers` [W]. `side` is on the road before the plot, to its north, `center`/`middle` its middle at the highest block, or `x,z` / `x,y,z` from the plot's corner. If the place is not safe (in a block, over the void), the nearest safe height is taken.
- `teleport.delay` seconds of waiting, cancelled by moving **[A]**; not with `soulplots.teleport.delay.bypass`. `teleport.on-login`, `on-death`: to the own first plot.

> **`/plot middle`** (`center`, `centre`) · `[plot]` · `soulplots.middle` · common · player: to the plot's middle.
>
> **`/plot near`** · `soulplots.near` **[A]** · rare · player: who is in this plot; vanished players are not shown [RN 6.10.1]. Vanished is whom a plugin hides from everybody by default; hiding from single players does not count **[A]**.
>
> **`/plot target <X;Z | nearest>`** · `soulplots.target` · rare · player: the compass points to the middle of the plot, which has to lie in the world one is in. `nearest` is the nearest plot with an owner besides the one one stands on **[A]**: the documentation does not say which it means, and a free one is always a few steps away. It ends when the player respawns or changes the world, or with `/setworldspawn`. If another plugin points the compass elsewhere, the last one counts.
>
> **`/plot caps`** · `[plot]` · `soulplots.caps`, others' plots `soulplots.admin.caps.other` · rare · plot: 7.3.
>
> **`/plot help [category | page]`** (`?`) · `soulplots.use` · common · any: categories with commands one may use [RN 6.5.0]. `/plot` alone shows the same. Our categories follow the sections of the [reference](reference.md): `claiming`, `finding`, `members`, `settings`, `flags`, `blocks`, `backups`, `merging`, `social`, `administration`; the original's names that differ work, too **[A]**.
>
> **`/plot plugin`** (`version`) · `soulplots.use` · rare · any: version, link, what we are.

## 12. Changing a plot

### 12.1 Name, home, description

> **`/plot alias set <name>`**, **`/plot alias remove`** (`setalias`, `sa`, `name`, `rename`, `setname`, `seta`, `nameplot`) · `[plot]` · `soulplots.alias.set`, `.remove`; `soulplots.admin.alias.set`, `.remove` · common · plot

- `/plot alias <name>` without `set` works as well, as the original's short forms do **[A]**.
- 1 to 49 characters, no spaces; other signs are allowed. Unique in its area, upper and lower case being the same; other areas may use it again. Refused are pure numbers, `*` and names of known players **[O9]**. Something like `3;4` is allowed; `visit` then reads it as a plot id.

> **`/plot sethome [none]`** (`sh`, `seth`, `set home`) · `[plot]` · `soulplots.set.home` · common · player: `none`, `unset`, `reset`, `remove` give back the default [PC]. The player has to stand on the plot; place, height and the direction one looks are kept. For other people's plots `soulplots.admin.command.sethome` **[A]**.
>
> **`/plot desc <text>`** (`setdescription`, `setdesc`, `setd`, `description`) · `[plot]` · `soulplots.set.desc` · common · plot: writes the flag `description`; without a text it goes. For other people's plots `soulplots.set.flag.other`, as for the flag **[A]**.

### 12.2 Blocks

> **`/plot set <component> <pattern>`** (`s`) · `[plot]` · `soulplots.set`, `soulplots.set.<component>` · common · plot

| Component | Blocks |
|---|---|
| `main` | below the floor, down to the bedrock |
| `floor` | the floor's layer |
| `air` | everything above the floor |
| `all` | the whole plot |
| `middle` | one block of the floor; with an even plot size the lower of the two middle ones (block 9 of 0 to 19) **[O14]** |
| `outline` | the outermost blocks of the plot itself from the floor up, **and the whole top layer** as a lid; nothing below the floor **[O14]** |
| `wall` | the body of the wall in the road, -63 up to the floor's height **[O14]** |
| `border` | the wall's top layer |

- **Patterns** are "block buckets": `stone,grass_block` in equal parts, `stone:50,grass_block:30` by weight, with states [BB]. If an entry is written with WorldEdit's syntax (`50%stone,30%dirt`, `##wool`), SoulEdit's pattern reader takes it, without SoulEdit being installed (23.2).
- `general.invalid-blocks` lists blocks that may not be used, because they fall off, open something or break machines [S]. We keep the list as a setting and ship it as groups of tags (`#doors`, `#beds`, `#flowers` …) instead of almost 300 names; `soulplots.admin.unsafe` ignores it [PC].
- On merged plots everything holds for the whole, inner roads included.

> **`/plot components`** · `soulplots.components`, others' plots `soulplots.admin.components.other` · common · player

- A menu with presets from `components.toml`: component, pattern, name, icon, description, price, permission [CP]. **A preset needs no permission for its component:** offering what players may not do freely is its purpose. Not visible without its own permission. The entries stand in the order of their names, at most 54.
- `/plot components <preset>` does the same as a click **(addition)**: a menu has to type something, and so does the console of a client without one.

> **`/plot setbiome [biome]`** (`biome`, `sb`, `setb`, `b`) · `[plot]` · `soulplots.set.biome` · common · plot: without a name, a list. Clearing gives the area's biome back [C].
>
> **`/plot music`** · `[plot]` · `soulplots.music`, `soulplots.admin.music.other` · rare · player: a menu of discs; sets the flag `music`, without the permission for the flag. `/plot music <disc | none>` does the same as a click **(addition)**.
>
> **`/plot flag [list | info <flag> | set <flag> <value> | add <flag> <value> | remove <flag> [value]]`** (`setflag`, `f`) · `[plot]` · `soulplots.flag`, `.list`, `.info`, `.add`, `.remove`, `soulplots.set.flag` · common · plot: section 7. Other people's plots: `soulplots.set.flag.other`.

### 12.3 Clearing, copying, moving

> **`/plot clear`** (`reset`) · `[plot]` · `soulplots.clear`, `soulplots.admin.command.clear` · common · plot

- The plot looks as it did when the world was generated, or as its schematic on generation. Beings and things in it are removed, players stay (`teleport.on-clear` brings them out, `on-delete` when deleting). Members, flags, name and home stay, the biome does not [C]. If it was done, it is no longer.
- The wall gets its default filling back [RN 6.9.1].

> **`/plot copy <X;Z>`** (`copypaste`), **`/plot move <X;Z>`**, **`/plot swap <X;Z>`** (`switch`) · `[plot]` in front is the source · `soulplots.copy`, `.move`, `.swap`; `soulplots.admin.command.<command>` · common · plot

| | Goal must be | What goes along | Source afterwards |
|---|---|---|---|
| copy | unowned; the player then owns it **[O7]** | blocks with contents, biomes, beings; flags, members, description | unchanged |
| move | unowned | everything, owner included | cleared and free |
| swap | owned by the same person, or admin | everything both ways | the other plot |

- **Merged plots can be copied, but neither moved nor swapped [O7];** the answer says to unlink them first. Between areas only if size, road and heights are the same.
- Ratings, comments and backups go along with `move` and `swap`, not with `copy` **[A]**. Players inside stay where they stand.
- A copy counts as claimed: each part of a merged one needs room within `soulplots.plot.<n>`. A copy made from the console keeps the owners of its source. **[A]**
- A goal without the name of an area lies in the area of the source.
- Beings get new unique ids at the goal, also when they move. Nobody sees that, except datapacks and plugins that remember single beings by their id.
- During a swap, both plots are locked; a crash in between is repaired at the next start (2.8). They open when the server has both on the disk; so do those of `copy` and `move`.

> **`/plot done`** (`submit`), **`/plot continue`** · `[plot]` · `soulplots.done`, `.continue`; `soulplots.admin.command.done`, `.continue` · common · plot

- Marks the plot as finished, for competitions. The commands page says nobody can build then [C]; the setting for it, `done.restrict-building`, is off by default [S]. The setting decides: with it off, building goes on **[O13]**. A second `done` is an error. `required-for-ratings` and `required-for-download` make "done" a condition for these.
- With the analysis of plots (*later*), a minimum of complexity may be required for `done` **[A]**.

> **`/plot toggle <chat | chatspy | clear-confirmation | time | titles | worldedit>`** · `soulplots.toggle` with `.chat`, `.time`, `.titles`; `soulplots.admin.command.chat`, `soulplots.admin.command.autoclear`, `soulplots.worldedit.bypass` · common · player

- Personal switches, kept over restarts (`persistent-meta`). `/plot chat` and `/plot wea` are short forms. `time` ignores the time and weather of plots; `clear-confirmation` hides the questions of expiry (17.2); `worldedit` is in 23.2. The `debug` switch is not taken over (section 27).

## 13. Merging

> **`/plot merge <all | n | e | s | w | auto> [removeroads]`** (`m`) · `[plot]` · `soulplots.merge` · common · plot
>
> **`/plot unlink [createroads]`** (`u`, `unmerge`) · `[plot]` · `soulplots.unlink` · common · plot

- `removeroads` is true by default; false keeps the road blocks but gives them to the plot. It needs `soulplots.merge.keeproad` [C]. `createroads` false leaves the ground as it is after unlinking.
- Without a direction the player's view decides **[A]**. `all` and `auto` join every neighbour of the same owner; `soulplots.merge.all` for `all` [RN 7.0.0].
- `soulplots.merge.<n>` is the greatest number of plots in one merged plot; without a number nobody can merge **[O10]**. The price of the area is taken once per plot joined and not given back when unlinking **[O12]**; if the merge fails, no money is taken [RN 7.6.0].

### 13.1 With somebody else's plot

- Needs `soulplots.merge.other`. The neighbour is asked and confirms with `/plot confirm`; then both are owners [C, RN, O7]. If the neighbour is offline, only an admin permission helps, `soulplots.admin.command.merge.other.offline` [RN 6.10.5].

### 13.2 What it does to the ground

- **Merging:** the road between two joined plots becomes plot: floor, filling, air as in a fresh plot, walls gone. Where four plots meet and all are joined, the crossing goes, too. The outer wall is closed with the claimed top; `general.merge-replace-wall` (on) uses the plot's present wall blocks for it [S].
- Merged plots need not form a rectangle [JD]. Two plots are one if they are joined directly or through others.
- **Unlinking:** all plots of the whole become single plots again. Each gets back its own owner, but **keeps the flags, members and description of the whole [O5]**; roads and walls come back from the settings or the road schematic. **What was built on the former road is lost:** the question says how many blocks that are, and a backup is made (difference, section 25).
- Unlinking also happens on deletion, on a new owner of a part, and on expiry [JD].

## 14. Chat, comments, ratings

### 14.1 Plot chat

- `/plot toggle chat`, or `chat.forced` of the area: messages go only to players in the same plot, with its name in front. Plugins that mute somebody are asked first. Links and clicks in what players write never work, so there is nothing like the original's `chat.click-event-actions-to-remove` to set. `chat.enabled` of the area allows it at all, `chat` false on the plot forbids it.
- `/plot toggle chatspy` lets staff read along. `chat.log-plotchat-to-console` (on). `soulplots.admin.chat.bypass` writes to everybody in spite of `forced` **[A]**.

### 14.2 Comments

> **`/plot comment <owner | public | report> <text>`** (`msg`) · `[plot]` · `soulplots.comment` · rare · plot
>
> **`/plot inbox [owner | public | report] [page | delete <#> | clear]`** · `[plot]` · `soulplots.inbox` · rare · plot

- Three boxes per plot: for the owner, for everybody, for the staff. Reading, writing and deleting each need `soulplots.inbox.<read | write | modify>.<box>` [PP]. The owner's box is only for owners and admins, with `soulplots.inbox.read.owner` alone one reads only one's own **[A]**. Deleting from the public box is for owners and admins, too. The admins' permission is `soulplots.admin.inbox.other` **[A]**, since the documentation names none.
- `/plot inbox` alone lists the boxes one may read, with their numbers of comments and of new ones. The newest comment stands first; the number before it is the one `delete` takes.
- With `comment-notifier` (on) owners hear on entering how many new ones there are, if they have `soulplots.comments.notifications.enabled` (in the original without `plots.` in front [PP]).
- At most `comments.max-per-box` (100) comments per box; the oldest goes **[A]**. Without a limit anybody could fill the storage.

### 14.3 Ratings

> **`/plot rate [# | next | purge]`** (`rt`) · `[plot]` · `soulplots.rate`; `purge`: `soulplots.admin.command.rate` · rare · player
>
> **`/plot like`, `/plot dislike` `[next | purge]`** · `[plot]` · `soulplots.like`, `.dislike` · rare · player

- One rating per player and plot, not for one's own. It cannot be changed afterwards. Without categories a number from 1 to 10, no menu **[O13]**; with `ratings.categories` one after the other in a menu with the blocks `block-0` to `block-8` [S], and the result is shown out of 8. The menu types `/plot rate 5,3` for the player, which also works in the chat **[A]**.
- `next` leads to a plot one has not rated yet, better ones first [AN]; whoever stands on one of them is led to the one behind it, so that `next` again goes on **[A]**. `ratings.use-likes` replaces the rating by likes; then `rate` does not exist.
- `purge` deletes all ratings of the plot. `/plot list top` orders by average, weighted so that one single 10 does not win over many 9s **[A]**: each plot counts as if it had three more ratings, all of them the average of all plots. Plots without a rating stand there with the average.
- Whether a plot has to be done before, `done.required-for-ratings` (off) says [S].

## 15. Schematics, downloads, backups

### 15.1 Schematics

> **`/plot schematic <save | paste <name> | list | saveall <area>>`** (`sch`, `schem`; `exportall` = `saveall`) · `[plot]` · `soulplots.schematic`, `.save`, `.paste`, `.list`; `soulplots.admin.command.schematic.save`, `.paste` · common · plot; `saveall` console, *player too*

- Files lie in the folder `paths.schematics`. Written is Sponge's format `.schem`; read are `.schem` and the old `.schematic`, with the same code and limits as in SoulEdit (23.2). Files of older versions, from Minecraft 1.13 on, are upgraded while they are read, also those of roads and backups; older ones wait for Soulshale. `schematics.max-megabytes` limits what one may take in the memory, `schematics.upgrade-megabytes` (200) what the server may need for upgrades.
- `save` writes `<area>-<X;Z>-<owner>.schem`, a merged plot as one file. Files are complete or not there: they are written beside their name first.
- A file as large as the plot is pasted from the lowest block or on top of the floor, as `schematics.paste-on-top` says. Others only with `paste-mismatches` (on): cut off at the plot's edge [S]. What the plot had is gone, as in the original; it is not asked before, but a backup is made if the settings for backups say so (15.3).
- Names of files never lead out of the folder.

### 15.2 Downloads

> **`/plot download [schematic | world]`** (`dl`) · `[plot]` · `soulplots.download`, `.world`; `soulplots.admin.command.download` · common · plot

- The original uploads the plot to a web service of its makers and gives the player two links, to download and to delete [S]. That service is theirs, and a build leaves the server without the admin having chosen it.
- The same command writes the file to the folder `paths.downloads` on the server, under a name nobody can guess (decision 5). `downloads.address` is where a web server offers that folder; the answer is then address and name, else the name alone. Files older than `downloads.keep-days` (30) are deleted. The original's protocol for uploads is not spoken: nothing leaves the server, and any web server can offer a folder.
- `world` packs the plot as a small world for the game at home, a `.zip` to unpack into the folder `saves`: creative mode, commands allowed, void around the plot. All blocks keep their coordinates, and one arrives on the highest block in the middle **[A]**. It is written for the version of Minecraft the server runs. A plot with blocks above 319 or below -64, where the game's overworld ends, is refused **[A]**.
- `/plot save` and `/plot load` belonged to a web interface that the original has given up; not taken over (section 27). 

### 15.3 Backups

> **`/plot backup <save | list | load <#> [missing]>`** · `[plot]` · `soulplots.backup`, `.save`, `.list`, `.load`; `soulplots.admin.backup.other` · common · plot

- Blocks with contents, biomes and beings of a plot; not flags or members [BK]. At most `backup.backup-limit` (3) per plot, the oldest goes. With `automatic-backups` (on [S]) one is made before clearing, deleting, unlinking and before `/plot set <component>`.
- The list has the newest one first, with time, reason, player and size; its number is the one for `load`. `load` asks first, because what is on the plot now is lost; whoever wants to keep it types `backup save` before. **[A]**
- `backup.most-days` deletes backups by age as well; as in the original, 0 by default: never.
- The original cannot do this for merged plots [BK]. Ours can: stored is the whole with its shape. It can be brought back as long as the plot has the same shape (difference, section 25).
- Unchanged parts are left out, so the backup of an untouched plot is almost empty.
- `delete-on-unclaim` (on) deletes them with the plot; for the 24 hours of grace (`keep-deleted-hours`) see section 9. During this time admins with `soulplots.admin.backup.other` find them in the list of the plot, whether somebody owns it again or not, and can bring them back; on a plot without an owner only the ground returns.
- **As it came** (difference, section 25): what `copy`, `move`, `swap` and `backup load` bring to a plot stays as a backup for `keep-arrived-hours` (24), the newest of each plot, all of them together at most `arrived-megabytes` (1024). It does not count for `backup-limit` and goes when the plot is cleared, given up or gets other ground. After a crash of the server it is compared with the plot, and the console names missing beings and chunks. `load <#> missing` brings back only the beings that are not there and asks nothing; it needs a backup of this kind.

## 16. Plot worlds: setting up and generating

### 16.1 Setting up

> **`/plot setup`** (`create`) · `soulplots.admin.command.setup` · common · player

- A guided setup: kind of area, for partial areas its name and lowest and highest plot id, for these and augmented ones the terrain, then the values of 16.2 one after the other, at last the world's name. Each step shows the default and takes `/plot setup <value>`; `back` and `cancel` are possible. At the end the world exists and the player stands in it [I]. The original asks for the generator first [I]; there is only ours, so this question is left out.
- An answer that does not fit is explained, and the question stays open. The answers of a player are kept until they leave the game.
- For a partial area the last step asks whether everything between its ends may give way; then its ground is made as a work in the background (2.8). It goes on after a crash.
- **Refused:** an area whose name exists, one that overlaps another, heights the world does not have, and a new world whose folder exists already. A name whose plots are still in the storage, because its section was taken out of `worlds.toml`, is refused, too: the old plots would come back at the next start.
- **Our addition:** a click on "use all defaults" after the choice of the kind, because most servers change only size and road.
- A world made by other means (Soulshale's settings, a multi-world plugin) with SoulPlots as its generator gets the default values, as in the original.
- **As the server's first world:** the generator is named in Soulshale's settings before the world is made; the documentation shows the lines. The original needs the same step in `bukkit.yml` [I].

> **`/plot area create [world[:id]] [key=value …]`** (`world`) · `soulplots.area.create` · rare · player for partial areas, otherwise any

- Keys: `size`, `gap`, `height`, `type`, `terrain`, `restore` (an addition: whether clearing brings back the landscape with `terrain=all`), `main`, `floor`, `wall`, `border`; for `type` and `terrain` also the numbers older guides show [FO]. For partial areas the command then asks for two corners (`/plot area create pos1`, `pos2`) and a confirmation [FO]. The rectangle is widened to whole plots: plot 1;1 begins at the lowest corner, which `road.offset` keeps, and the road before it lies outside of the corners. `height` holds for plot, wall and road. `/plot area create selection` takes the corners from SoulEdit's selection **(addition)**.
- `/plot area` alone lists these commands **(`soulplots.area`, [A])**.

> **`/plot area <list [page] | info [area] | tp <area> | regen>`** · `soulplots.area.list`, `.info`, `.tp`, `.regen` · rare · any, `tp` and `regen` player

- `regen` makes the ground of the partial area one stands in anew, after confirmation. Plots keep owner, members and flags. `info` shows number of plots, share of claimed ones, and settings.

> **`/plot area single <name>`** · `soulplots.area.single` **[A]** · rare · player

- The selection of SoulEdit becomes one plot in an ordinary world. Its lowest layer is the plot's height; a schematic of the original state is saved and comes back on `clear` and `delete` [SA]. Ours is a file of its own kind in `originals/`, with beings and biomes, and `regen` brings it back, too **[A]**.
- The plot is as long and as wide as the box and as high as the world. It has no wall and no road, so `merge`, `auto`, `set wall`, `set border` and the commands for roads say that there is nothing for them. The ground stays as it is **[A]**.
- Until the ground is written down, `clear`, `delete` and `regen` are refused. If the file is lost, they stay refused until an admin puts it back or types `/plot import agree <area>`, which takes the ground as it is **[A]**.
- Only a box counts, with at most `single-plots.max-size` (1000) blocks along each side **[A]**.

### 16.2 What a plot world looks like

Settings of the area in `worlds.toml`, with the original's names and defaults [W]:

| Key | Default | Meaning |
|---|---|---|
| `plot.size` | 42 | side of a plot |
| `plot.height` | 62 | height of the floor layer |
| `plot.filling`, `plot.floor` | `stone`, `grass_block` | below the floor; the floor |
| `plot.bedrock` | true | lowest layer of bedrock |
| `plot.biome` | `forest` | biome of the whole world |
| `plot.create_signs`, `plot.sign_material` | true, `oak_wall_sign` | sign at the corner of a claimed plot. It hangs on the wall over the road, so there is none if the road is narrower than 3 |
| `plot.auto_merge` | false | join neighbours of the same owner on claiming |
| `wall.filling`, `wall.height` | `stone`, 62 | body of the wall |
| `wall.block`, `wall.block_claimed` | `stone_slab`, `sandstone_slab` | its top, unowned and claimed |
| `wall.place_top_block` | true | whether there is a top at all |
| `road.block`, `road.height`, `road.width` | `quartz_block`, 62, 7 | the road; width 0: no road |
| `world.min_gen_height`, `max_gen_height` | -64, 319 | lowest and highest block generated |

- Every block value is a block bucket. **Which block of a mixture comes where is ours:** fixed by the position, so a chunk that is generated again looks the same. The original's choice cannot be repeated; this shows only where new ground meets old (section 25).
- A bucket names blocks, their states and tags (`##wool`). Other patterns of SoulEdit, which look at the world or a player, are refused, and so is data of blocks.
- **Chests, signs and other blocks with data** in a bucket have only what is usual in new chunks: a chest is empty, a sign has no text.
- A mistake in an area's settings keeps its world from being loaded: wrong ground would stay for good.
- Structures, caves, ores and trees do not appear with terrain `none`; with `ore` only the ores do.
- **Generating must not slow the server down:** section 24.
- **Heights other than Vanilla's** need a data pack for the world, on Soulshale as on Paper.

### 16.3 Roads and plots from schematics

> **`/plot createroadschematic`** (`crs`) · `soulplots.createroadschematic` · rare · player
>
> **`/plot debugroadregen <plot | region [height]>`** · `soulplots.debugroadregen` · rare · player
>
> **`/plot regenallroads <area> [height]`** (`rgar`) · `soulplots.regenallroads` · rare · console, *player too*

- `crs` saves two schematics in `schematics/GEN_ROAD_SCHEMATIC/<area>/`: `sideroad`, the road on the **west** side of the plot one stands in, and `intersection`, the crossing at its **north-west** corner [RS, O14]. Both include the walls as they are at that moment, so one should stand in an unclaimed plot: otherwise the claimed top and the sign are copied to every road.
- **Size:** `sideroad` is `r` wide (x) and `s` long (z), `intersection` `r` by `r`, both from the floor's height up to the highest block that is not air **[O14]**.
- **Turning:** `sideroad` stands unchanged on the west and east side. On the north and south side it is turned by 90° counterclockwise seen from above, never mirrored: a block at `(x, z)` in the file comes to `z` along the road and `r - 1 - x` across it, from the north. Block states such as the axis of a log turn, too **[O14]**.
- New chunks use the files at once, for every plot id. Below the floor they come from the settings. A `plot.schem`, and road schematics put into the folder by hand, count from the next start of the server or loading of the world.
- `debugroadregen plot` makes the roads **east and south** of one plot anew **[O14]**, `region` that of the region file, to try it out; `regenallroads` all of them. `height` is the air cleared above. It may be stopped with `/plot regenallroads stop` *(ours)* and goes on after a restart. One region file is made after another, only those the world has, and works on plots go first. In a partial area only roads inside of it count, and `createroadschematic` needs a road that lies in it with its whole width.
- Roads that belong to a merged plot are left alone.
- A file `plot.schem` in the same folder is placed in every plot on generation [SG]; clearing gives it back.
- **Height [S, O14]:** with `schematics.paste-road-on-top` (on) the file starts at the floor's height. Off, it starts just above the bedrock and replaces the whole column, so it must contain the road's whole height. `paste-on-top` does the same for plots. `use-wall-in-road-schem-height` counts the wall when the road's height is determined.
- Contents of blocks (signs, chests) and beings in these schematics are placed too.

### 16.4 Rules of an area

| Key | Default | Meaning |
|---|---|---|
| `natural_mob_spawning`, `mob_spawner_spawning` | false | mobs appear by themselves; from spawners |
| `misc_spawn_unowned` | false | things (frames, armour stands) may appear on unowned plots |
| `new_world_starts_empty` | false | another world under a known name begins without plots (21.1); our own addition |
| `event.spawn.egg`, `.breeding`, `.custom` | false, false, true | spawn eggs, breeding, beings made by plugins |
| `world.gamemode` | creative | game mode of the area; `none` leaves everybody their own |
| `world.border`, `border_size` | false, 1 | section 8 |
| `flags`, `road.flags` | none | 7.1 |
| `home.default`, `home.nonmembers` | `side` | section 11 |
| `chat.enabled`, `chat.forced` | true, false | 14.1 |
| `schematic.*` | off | section 9 |
| `economy.*` | off, 100 each | section 19 |

- `gamemode` holds as long as a player is in the area, except with `soulplots.gamemode.bypass`. On leaving, on quitting and after a crash the own one is back, as with the flag. In a world of plots only, this is what the original does; where an area is a part of a world, nobody takes creative mode out of it. Whoever changes a player's mode in the area by command changes it for the time there.

### 16.5 Templates

> **`/plot template export <area>`, `import <area> <template>`** · `soulplots.admin` · rare · any

- `export` writes a folder below `paths.templates` that is called like the area: its settings as `worlds.toml`, and the schematics of its roads and plots. It replaces an earlier one. The folder can be copied to other servers.
- `import` sets up a new area with these settings and schematics, as `/plot area create` does: a world of its own, or for a template of an area inside of a world `<world>:<name>`, at the same coordinates and after the same question.
- The form of the original's packages is not documented, so they cannot be read, and what else is in them is not known **[A]**. Entries of `/plot components` belong to the whole server and do not go along. A single plot is nothing but its place and cannot be exported.

### 16.6 Each plot a world of its own

*Later; not decided yet whether it is built. How: section 15 of the plan.*

The original can let players claim whole worlds: `enabled-components.worlds`, off by default [S]. That sentence is all its documentation says about it. What follows was observed **[O17]** or comes from descriptions of issues.

**In the original**

- With the setting on there is an area with the name `*`, without anybody setting it up. Its section `'*'` in `worlds.yml` has the rules of 16.4, `plot.biome`, `plot.create_signs` (false), `plot.auto_merge` and one key of its own, `void` (false); no size, wall, road or heights **[O17]**. The setup offers it as a generator, `PlotSquared:single` **[O17]** [IS 3903].
- `/plot auto` takes the next free id in the order of section 9 and makes a world for it, called `X_Z`, such as `0_0` or `-1_1`; versions of 2021 wrote `X.Z` [IS 3046]. The world has no end and no road: every place in it is the plot. Its ground is flat, bedrock at 0, two layers of dirt, grass at 3, biome plains; with `void` there is only bedrock under the place where one arrives **[O17]**.
- Such worlds are not loaded at the start, but when somebody goes there, and unloaded about 15 seconds after the last player has left **[O17]**.
- Limits, prices, members and flags are those of all other plots. The name of a plot is `*;0;0`.

**What does not work there in 7.6.1 [O17]**

| | Seen |
|---|---|
| `schematic save`; a backup, and so `clear` with the default settings | the whole server ends with an error, because it looks for the corners of a plot without end |
| `merge` | says it is done; after that `/plot info` answers with an error |
| `copy`, `swap`, `move`; `setbiome` | an error, or nothing happens |
| `kick`, `deny` for somebody inside | with nothing else set up, the player is thrown off the server; earlier versions did nothing [IS 3057] |
| Whoever leaves the game in a plot, once its world is unloaded | comes back in the main world at the same coordinates, there inside the ground |
| `setowner` for a world copied into place, the way admins bring worlds in [IS 3046] | an error |

**In SoulPlots**

| | |
|---|---|
| **Setup** | `enabled-components.worlds` as in the original. The area `*` then stands in `worlds.toml` as `[worlds."*"]`. `/plot setup` offers it as a kind of area and switches the setting on. |
| **Ground** | as observed, and changeable: `void`, `plot.biome` (here `plains`), and as elsewhere `plot.filling` (`dirt`), `plot.floor`, `plot.height` (here 3), `plot.bedrock` (at 0). `schematic.on_claim` works. |
| **End of the world** | `plot.size`, here 0: none, as in the original. A number is the side of a square around the middle, with a world border; nobody builds beyond it. |
| **Loading** | when somebody goes there, or when a command has work in it. The player waits where they are, as for a chunk. |
| **Unloading** | `own-worlds.unload-after` (15 seconds) after the last player, never while work runs in it or an edit of SoulEdit. |
| **Bounds** | `own-worlds.most-loaded` (0: no limit) worlds at once. Beyond it the longest empty one goes first; if there are players in all of them, the one who wants to come reads that and stays. `own-worlds.view-distance` (0: that of the server) keeps small what a player alone in a world costs. |
| **Joining the game** | in the plot one has left. The world is loaded before the player appears, for which the login waits at most `own-worlds.wait-on-join` (5) seconds; otherwise at the spawn of the main world. Never at the coordinates of another world. |
| **Sent out** (`kick`, `deny`, `clear`, `delete`) | to the spawn of the main world; `own-worlds.send-out = "kick"` does as the original does. |
| **Worlds brought in** | a folder with the name `X_Z` among the server's worlds, then `/plot *;X;Z setowner <player>`. The world keeps its ground; `clear` says before that it will be replaced by ours. |

**Commands**

| | |
|---|---|
| **The same as everywhere** | `auto`, `home`, `visit`, `middle`, `info`, `list`, `near`, `caps`, `trust`, `add`, `deny`, `remove`, `kick`, `leave`, `flag`, `music`, `alias`, `desc`, `sethome`, `done`, `continue`, `rate`, `like`, `comment`, `inbox`, `toggle`, `grant`, `buy`, `setowner`, `confirm`, `purge`, `database`, `reload`; expiry; placeholders and events |
| **The same for the player, done with the folder of the world** | `clear`, `delete`, `copy`, `move`, `swap`, `backup`. Quick however much was built, because nothing is read or written block by block. The backup is the old folder itself. |
| **Only with an id** | `claim`: `/plot *;8;8 claim`. One cannot stand in a world that does not exist. `auto 2,2` claims four plots without joining them, as in the original **[O17]**. |
| **Only with `plot.size`** | `schematic save` and `saveall`, `download`: they need a box. Without one the answer says so. `schematic paste` goes to the middle. |
| **Whole world or a box** | `setbiome` changes the chunks that exist and what is made later. |
| **Refused, with the reason** | `merge`, `unlink`, `set wall`, `set border`, `components` for these parts, the commands for roads, `cluster`, `area regen`, `condense`, `target` |

- **`set floor`, `main`, `all`** and the other parts that exist need a `plot.size` too.
- **Limits:** `limit.global` false counts per area, so here all plots of `*` together, not per world.
- **`/plot list world`** and `visit` with a world mean the area `*`.
- **Import (21):** plots of the area `*` come over like others, with their settings; the worlds stay where they are if the server's folder moves over as a whole. Folders called `X.Z` are found, too, and renamed.

## 17. Administration

### 17.1 Purging

> **`/plot purge <key:value …>`** · `soulplots.admin` · rare · any

- `world:`, `area:`, `id:`, `owner:`, `shared:` (a player among the members), `unknown:true` (owner not known), `clear:true` (also clear the ground) [C]. All conditions must hold, each can stand there once; at least one that leaves out plots is required. Before the confirmation, the number of plots and the first ten are shown.
- **Everybody is asked,** also with `soulplots.confirm.bypass`: this is about many plots of other players. If other plots fulfil the conditions by the time of the answer, the question comes again.
- `owner:` and `unknown:true` mean plots of which **all** owners match. A merged plot that belongs to somebody else as well stays, and the answer counts such plots. `unknown:true` means owners whose name the server does not know.
- Without `clear:true` plots only lose their owner, and what is built on them stays; with it they go as with `/plot delete`. Nobody is paid anything for them **[A]**.
- All plots change at once and are written down as one step. Their ground follows as works, which go on after a crash. With `backup.automatic-backups` each plot gets a backup first, as with `/plot delete` (15.3). Plots on which work is running and those of closed areas stay, and the answer says so.

### 17.2 Expiry

- With `enabled-components.plot-expiry` (off). Any number of tasks under `auto-clear.<name>`, each with: `days` (90) since an owner was last online, `worlds`, `skip-account-age-days` (-1), `delete-if-owner-is-unknown` (false), `required-plots` (-1: always; otherwise only while an area has more plots than this, oldest first), `confirmation` (true), `threshold` and `calibration` (17.3) [S].
- A plot is expired when **all** its owners were away long enough and no flag `keep` holds. Plots of the server never expire. Whether members count is not documented; we do not count them **[A]**.
- `worlds` takes worlds and areas, `*` means all. `skip-account-age-days` leaves out owners who came for the first time at least so many days ago **[A]**. Without a task of its own, the settings in `auto-clear-defaults` hold for all worlds; with several, a plot that is due by one of them is due.
- With `confirmation`, staff with `soulplots.admin.command.autoclear` are asked when they enter an expired plot: delete, keep, or later (the flag `keep` for a day). Without it, plots are deleted one after the other, at low priority. If a plot is due by several tasks, it goes by itself as soon as one of them does not want to be asked. A plot that expires gets a backup first, as with `/plot delete` (15.3).
- **What never expires:** plots of somebody who is online or was within these days, whatever their file says otherwise; plots with `keep`; plots on which work is running; plots of closed areas and of worlds that are not loaded. Before a plot is deleted, its owners are looked up once more.
- A round looks at all plots in the background: half a minute after the start, then every hour. It reads the data of 50 owners per second and waits while plots are being changed. `/plot list expired` and `/plot debug` say what it has found.
- **A mistake in `auto-clear` or `auto-clear-defaults` switches expiry off** until it is mended, also when the rest of the file holds: with a wrong number or a mistyped name more would go than was meant.
- **Never on unsure ground:** if the last time online is unknown (data of players lost, first start after moving over), the plot is not expired; the console counts such cases. The same goes for data that cannot be read. `delete-if-owner-is-unknown` concerns only owners of whom the server has neither data nor a name. Difference, section 25.
- `ban-deleter` (off): banning a player deletes the player's plots. We ask staff first, whatever `confirmation` says **[A]**, in the same way as about an expired plot. All owners have to be banned; once a ban is lifted, nobody asks any more. The list of bans is read once a minute.

### 17.3 Analysing plots

> **`/plot debugexec <analyze | calibrate-analysis <percent>>`** (`exec`, `$`) · `soulplots.admin` · rare · any. The scripts of the original's command are left out (27.3).

- Five things are counted in each column of a plot [AN]: `changes`, blocks that untouched ground does not have there; `faces`, sides of blocks that air touches; `data`, different states of blocks; `variety`, different blocks; `air`. Of each, a hundred times the mean over all columns counts, and with `-sd` a hundred times the standard deviation: seven changed blocks in each column are 700. Only the changes are documented that exactly; the others follow them **[A]**. Sides at the border of a chunk are left out **[A]**.
- The ten values with the weights in `calibration` (only `changes-sd`, 1) add up to the plot's complexity. Expired plots **below** `threshold` go; with -1, the default, all go and nothing is ever measured.
- Measured are only plots that are due otherwise, at most eight at a time and behind everything else; the values count for a day. Right before a plot is deleted it is measured once more. If that is not possible, it stays.
- `analyze` shows the values of the plot one is in, or of the one in front of the command, and what each rule makes of them. `/plot debugexec remove-flag analysis` has no counterpart: the values are not kept with the plot, so they never get old.
- `calibrate-analysis` measures plots with ratings, at least 10 and at most 500, and answers with weights and a threshold below which about so many percent of them lie. A value weighs the more, the better it goes along with the ratings **[A]**. The original writes them into its settings; we show them to be copied (difference, section 25).

### 17.4 Condensing and trimming

> **`/plot condense <area> <info | start | stop> [radius]`** · `soulplots.admin` · rare · any: moves plots from outside the radius to free places inside [WR].
>
> **`/plot trim <world> [regenerate]`** · `soulplots.admin` · rare · any: removes chunks without claimed plots from the disk; they are generated again when needed [WR]. Needs a Soulshale with `soulshale.trim` 1.2.

- The radius counts ids from 0;0 on both axes: 2 means `-2;-2` to `2;2` **[A]**. `info` says how many plots lie outside and what the smallest radius is, which is where all plots that can move have a place; `start` with a smaller one is refused. Before it begins it asks, as each plot gets another id.
- The largest plots go first, then those nearest to the middle; each takes the first place in the order of `/plot auto` that has its shape. Merged plots move, too, with their former roads: they would otherwise keep the world as large as it was. `/plot move` leaves them alone, as in the original. What finds no place of its shape stays, and the last message counts it.
- Plots in clusters stay, and nothing moves into a cluster **[A]**: both belong to its owner. The same for areas on the world's own ground: there the command is refused, like `/plot move`.
- Four plots move at a time, as works, so everything belongs to them afterwards as after `/plot move`. After a crash it goes on by itself. After `stop` those on their way still arrive. Other plugins are not asked about each plot; they hear the changes.
- With `world.border` the world ends nearer to the middle from the next start on.
- **What stays when trimming** **[A]**: each chunk that touches a claimed plot, its walls and the road around it, or a plot on which work is running or waiting, also in part; so do free plots in the same chunks. Loaded chunks and those near players stay, too. Backups, plots brought elsewhere and everything else SoulPlots keeps lie in its own folder and are not touched. What was built on free plots and roads elsewhere is gone for good, with beings and contents: hence the question. Homes and beds on free ground are not looked for.
- **`regenerate`** also makes the free ground anew that has to stay because it shares a chunk with a claimed plot, or is loaded **[A]**. Claimed plots, their walls, signs and joined roads stay as they are. It goes on region by region after the chunks are removed.
- **Only whole worlds of plots** whose ground comes from SoulPlots with the settings of this area can be trimmed. Areas inside of a world, single plots and worlds with several areas are refused: the ground around them could not be made again.
- **It goes region by region beside the tick,** and pauses while ticks are slow. Nobody can claim a plot in the region that is worked on; this takes moments. One world at a time; typing the command again shows how far it is. It ends with a restart and is then typed again **[A]**: what is removed already stays removed, and after a crash each chunk is there or gone as a whole.
- **At least 1 GiB of the disk has to be free** **[A]**: a region is written down before its chunks are removed. Otherwise it stops and says so.
- **Where Soulshale cannot do it,** below `soulshale.trim` 1.2, the command says so and changes nothing.
- **`chunk-processor.auto-trim`** (off, and only with `enabled-components.chunk-processor`) leaves chunks out of the saves that `/plot trim` would remove, as long as they are as they were made [CH]. They are made again when somebody comes, so files of plot worlds stay small from the start. Needs a Soulshale with `soulshale.chunks` 1.16, and plot worlds, so the native build; on an older one the console says once that the setting does nothing.
  - **Whatever is changed is saved** **[A]**: blocks, biomes, contents, beings and items, whoever changes them, from the first change on and also after a crash.
  - **What is on the disk stays there,** as with the original: `/plot trim` removes it.

### 17.5 Limits per chunk

- `enabled-components.chunk-processor` (off), `max-tiles` (4096), `max-entities` (512): beyond these numbers players cannot place further blocks with contents or data, and beings do not appear [CH]. That holds in plots and on roads of every area; nobody is exempt **[A]**.
- `/plot set` takes no such blocks while it is on [CH], except from somebody with `soulplots.admin.unsafe`.
- Beings are what `entity-cap` counts (7.3): neither players nor what lies around **[A]**.
- The original also deletes surplus ones when a chunk is saved or loaded. We do so on loading only, and with **animals, villagers, monsters and shots only**: those without a name that are neither tame nor on a leash and carry nobody. Blocks with contents, vehicles, stands, frames and paintings stay: what players put up or into them would be lost (difference, section 25).
- `disable-physics` (off): no block in an area is updated by its neighbours, as with the flag of that name everywhere.
- **Edits with SoulEdit** are not held back. SoulEdit asks whether a player may change a place, not with which block; its own `max-block-entities` limits each edit. *Later.*

### 17.6 The rest

> **`/plot reload`** (`rl`) · `soulplots.admin.command.reload` · common · any: settings, areas' rules, texts, presets. What shapes the ground cannot change while the world is loaded; the answer names such values.
>
> **`/plot debug`** · `soulplots.admin` · rare · any: versions, areas, number of plots, works, which handlers are awake, how many plots are due (17.2), and whether everything is saved. The original's second form, which prints a text of its own in the wording of its texts, is left out: it helps only those who translate it.
>
> **`/plot debugallowunsafe`** · `soulplots.debugallowunsafe` · rare · player: until switched off, one may act in a plot while work is running on it **[A]**. It ends with leaving, too.
>
> **`/plot database`**: 21.4.
>
> **`/plot takeback <area>`** · `soulplots.admin.command.takeback` · rare · any: brings back plots that were put aside because another world came under the name with `new_world_starts_empty` (21.1). Our own addition.

### 17.7 Clean roads

- `kill-road-mobs`, `kill-road-items`, `kill-road-vehicles` (off), with `kill-owned-road-mobs` and `kill-named-road-mobs` [S]: beings and things on the road are removed. Looked at is what is within 128 to 256 blocks of a player, every `kill-road-interval-ticks` (10, ours) **[A]**. The second pair includes tamed or leashed mobs and those with a name. Whoever carries a player stays, and so do things that are no animal, villager, monster, item or vehicle, such as armour stands. What lies in a chest boat goes with it.
- `redstone.disable-unoccupied` (nobody in the plot) and `disable-offline` (no owner or member online) stop redstone there; plots of the server are excepted from the second [RN].

## 18. Clusters

A cluster is a rectangle of plots with an owner of its own, helpers and invited players; only they may claim inside. It exists in areas of any kind, and the ground is what the area says. An old page of the original's says that a cluster made in an ordinary world brings an area of its own [API]; today's command takes plot ids, which only an area gives, so that is `/plot area create` (16.1) **[A]**.

> **`[plot] /plot cluster <list [area] | info [name] | create <name> <X;Z> <X;Z> | delete [name] | resize <X;Z> <X;Z> | invite <player> | kick <player> | leave [name] | helpers <add | remove> <player> | tp [name] | sethome [none]>`** (`clusters`) · `soulplots.cluster.<command>`, others' clusters `.other` · rare · any; `create`, `leave`, `tp` and `sethome` player

- **Which cluster:** the one named, looked for in the area one is in and then in the others; without a name the one around the sender, roads between its plots included, or around the plot in front of the command, which is our addition for the console **[A]**.
- **The claiming rule:** its owner, helpers and invited players may claim; no permission gets past the rule. `/plot claim` names the cluster, `/plot auto` passes over its plots. `setowner` and buying are not claiming **[A]**.
- **`create`:** `soulplots.cluster.<n>` limits how many clusters a player has [C], in this area or in all with `limit.global`; without a number none (2.6) **[A]**. Two clusters share no plot **[A]**. A name is unique in its area, whatever its capitals, and follows the rules of a plot's (12.1) **[A]**. Plots of others inside need `.create.other`; their owners are invited by themselves, so that they can claim beside their plots **[A]**.
- **`resize`** needs `.resize.expand` as soon as a plot comes in and `.resize.shrink` as soon as one goes out [C]. For plots of others that come in it is as with `create`, with `.resize.other` **[A]**.
- **Helpers** may do what the owner may, except `delete`, `helpers` and kicking other helpers **[A]**.
- **`invite`, `kick` and `helpers`** take several players with commas (2.4), not `*`. Those in the game are told. `kick` and `leave` take a player off both lists; `helpers remove` leaves an invitation in place **[A]**.
- **Plots stay whose they are,** whoever is kicked, leaves, or is outside after `resize` or `delete`; `kick` says who still has some. So nothing is lost, and none of these commands asks first **[A]**.
- **`tp`** leads to the home, or without one to the road before the plot in the middle. Whoever does not belong to the cluster needs `.tp.other` [C]. The rules of the plot there hold: who is denied does not get in.
- **`sethome`** takes the place where one stands, which has to be in the cluster, roads included; `none` removes it. The home stays in its place when the cluster is resized, and goes if it is outside then **[A]**.

## 19. Economy

Needs a plugin that answers Soulshale's economy contract. Off by default (`enabled-components.economy`, and `economy.use` of the area).

### 19.1 Prices

- `economy.prices.claim`, `merge`, `sell`: a number or an expression with `{plots}`, the number of plots the player has [W]. Expressions follow WorldEdit's rules; SoulEdit's core reads them.
- The number counts like the limit (9.1): in this area, or in all with `limit.global`. Several plots at once are priced one after the other, each with the number it then is. A price can be an expression that gives less than 0; that counts as 0 **[A]**.
- `merge` is paid for each plot that is joined to the one the player stands on **[A]**.
- **With `economy.use` on and no plugin that keeps money, nothing is free:** what has a price is refused, and the console says why **[A]**. Otherwise a plugin that does not start gives all plots away.
- Money is taken after everything else has been checked and before the ground changes; if the work cannot start, it is given back. In the original holders of `plots.*` claim for nothing **[O12]**; ours is a permission of its own, `soulplots.admin.economy.bypass`, and `soulplots.*` contains it. Whoever cannot pay is told price and balance.
- `sell` is what the owner gets when deleting the plot, once per plot of a merged one **[O12]**. If a merged plot has several owners, each gets the share of their own plots, whoever deletes it **[A]**.

### 19.2 Selling to players

- `/plot flag set price 500` offers a plot; `/plot list forsale` finds it. `/plot buy` at once moves the money from buyer to seller, changes the owner, removes the flag and updates sign and wall. The buyer needs a free place in the limit or a grant [C].
- Name, home, members and all other flags stay **[O12]**; the seller is told if online. A merged plot is sold as a whole for the one price. Merged plots with several owners cannot be sold; the answer says why **[A]**.
- **Money and plot change together,** in one step without a pause; if one of them fails, the other is taken back. That holds after a crash of the server as well if the plugin that keeps the money takes payments with a number: each number is written down together with the plot, and the next start completes the payment or gives the money back. Nobody pays or is paid twice.
- **Every payment is written to `payments.log` before the money moves,** and crossed out when the plots are saved. With a plugin that takes no numbers the balances tell after a crash whether money had moved. Where nobody can say, the payment goes to `payments-open.log`, and the console names it at the next start: how much, from whom to whom, for which plot. An admin then looks at both.

## 20. Settings

### 20.1 Files

| File | Holds |
|---|---|
| `config.toml` | everything for the whole server, below; defaults for all areas |
| `worlds.toml` | areas (16.2, 16.4), with the names and the nesting the original documents |
| `components.toml` | presets (12.2) |
| `texts/<language>` | messages |

- **Names and defaults are the original's**; commented files are ours. Files of the original are read as they are (21.2).
- `/plot setup` and `/plot area` write into `worlds.toml`; comments and order of a file edited by hand stay. What they add counts at once. An area somebody writes into the file while the server runs counts from the next start on; `/plot reload` says so.
- ***Proposal*** (decision 9): our files are TOML like those of SoulEdit and SoulGuard, not YAML; reasons in the architecture plan (8.3). Files of the original, and pieces copied from a guide, are taken over with `/plot import`.
- **Whatever an operator might want different is a setting,** the original's value its default: limits, times, budgets, what is stored how long, colours, and switching off whole parts such as ratings, comments, plot chat, menus or backups. Each has an explanation in the file and is checked when it is read; a mistake names file, line and key. Not adjustable is only what protects data and items.
- **Four places:** the server; defaults for all areas; the area, which only needs what differs; permissions for groups and players, as in the original. A changed default never changes the ground of an area that exists.

### 20.2 `settings.yml` of the original, taken over

| Section | Keys |
|---|---|
| `redstone` | `disable-unoccupied`, `disable-offline`, `detect-invalid-edge-pistons` (always on) |
| `enabled-components` | `rating-cache`*, `worldedit-restrictions` (true), `economy`, `plot-expiry`, `chunk-processor`, `kill-…` (17.7), `comment-notifier` (true), `ban-deleter`, `external-placeholders` (true), `component-presets` (true), `per-user-locale`, `default-locale`, `disable-beacon-effect-overflow` (true), `persistent-meta`* |
| *later:* `enabled-components.worlds` (false); ours: `own-worlds.unload-after` (15), `most-loaded` (0), `view-distance` (0), `wait-on-join` (5), `send-out` (`spawn`) | 16.6 |
| `auto-clear` | 17.2 |
| `done`, `ratings`, `teleport`, `claim`, `limit`, `titles`, `confirmation`, `backup`, `chat`, `schematics`, `paths` | as in the sections above |
| `timeformat` | form and time zone of the time of claiming |
| `queue` | `notify-progress`, `notify-interval`, `notify-wait`; `disk-warning` (ours); `max-iteration-time` as our budget per tick (default 10 ms instead of 30, section 25) |
| `paper-components` | `entity-pathing`, `creature-spawn`, `spawner-spawn`, `cancel-chunk-spawn` without the prefix |
| `general` | `merge-replace-wall`, `always-show-explosions`, `invalid-blocks`, `scientific` |

*always on in SoulPlots; the key is accepted.

### 20.3 Not taken over

| Keys | Reason |
|---|---|
| `platform`, `debug`, `updatechecker`, `update-notifications` | nothing to choose; versions come with Soulshale |
| `uuid.*`, `extended-username-completion` | Soulshale knows its players; no cache of our own |
| `fawe-components`, `queue.lighting-mode`, `update-edges`, `initial-batch-size` | one way of writing blocks, chosen for speed; light is always right |
| `enabled-components.database`, `events`, `commands` | the plugin does not work without them |
| `use-mvdwapi`, `web`, `tab-completions`; of `paper-components`: `paper-listeners`, `player-projectile`, `async-tab-completion`, `tile-entity-check` | belong to other plugins, a service given up, or Paper |
| `database-purger` | the storage cannot hold orphaned entries |
| `arkitektonika` | downloads stay on the server; `downloads.address` says where they are offered (15.2) |

The import names each of these if its value differs from the default.

### 20.4 Stricter than the original

By default SoulPlots lets through what the original lets through, also where that is a gap. This section names the switches that close one, so that an admin finds them in one place; the tricks behind them are in [known tricks](known-tricks.md).

**Flags and settings of the original**

| Switch | Closes |
|---|---|
| flags `deny-teleport`, `untrusted-visit` false | strangers coming by command |
| flags `deny-portals`, `deny-portal-travel` | building and using portals |
| flags `drop-protection`, `lectern-read-book`, `prevent-creative-copy` | strangers taking items, books, copies with contents |
| flag `block-ignition` false, `redstone` false | fire, machines |
| flags `entity-cap`, `mob-cap` and the other caps; `enabled-components.chunk-processor` (17.5) | plots that slow the server down |
| `redstone.disable-offline`, `redstone.disable-unoccupied` | machines running while no one is there |
| `plot.size` in `[worlds."*"]`, `own-worlds.most-loaded` (16.6) | *later:* a player who makes chunks without end in a world of their own; more worlds than the memory holds |
| `soulplots.projectile.other`, `.unowned` not given | shooting on other people's plots |
| `kill-road-mobs`, `kill-road-vehicles` (17.7) | beings and vehicles left on the road |

Set as `flags` or `road.flags` of an area (16.4) they hold for all its plots or its road.

**Ours,** all false, each for one area. The first two mean the same as in [SoulGuard](https://github.com/hthoene/SoulGuard/blob/main/docs/specification.md#1214-strict-stricter-than-the-original).

| Setting | With `true` | |
|---|---|---|
| `strict.pushing-vehicles` | Walking into a boat or minecart moves it only if one may use it (`vehicle-use`). | rare |
| `strict.double-chests` | Placing a chest beside one of another plot, and breaking one half of a double chest, are asked at the other half, too. Matters only without a road between the plots. | rare |
| `strict.mace-pushes` | The smash of a mace pushes only those beside its target whom the player may hurt. | rare |

SoulGuard's other `strict` settings are not needed here: a thing acts only inside its own plot anyway (6).

## 21. Storage and moving over from PlotSquared

### 21.1 Our storage

- One storage for all areas in the plugin's folder. No database server is needed, and none is offered: `mysql` is not supported (decision 3).
- **What was answered is kept:** a claim, a member, a flag is on disk within one second, without the tick waiting for it. After a crash the storage is whole; what is lost is at most the last second.
- Daily copies, the last seven are kept (difference, section 25).
- Data of areas whose world is not loaded stays untouched.
- **Plots go by the name of a world,** as in the original. Beside them stands the identity (UUID) of the world they belong to. If a world with another one is loaded under the name, it keeps the plots, its identity is noted, and the console says so once for an area. With `new_world_starts_empty` (16.4) it begins without plots instead; those of the old one are put aside with clusters, works and backups, and are back when that world is. `/plot takeback` brings them back in any case: what was put aside last, for all areas of the world that were exchanged at that moment, in exchange for what they have now. Nothing is deleted, and switching the setting changes nothing for the world that is there (addition, section 25).
- **What SoulWorlds does on purpose is followed whatever that setting says** (addition): the plots of a deleted world go aside, those of a restored one come back, also under another name, a copy gets the same areas, plots and clusters, and a world that takes the place of another one has its own. The world of an area that was deleted this way is not made anew at the start. SoulPlots refuses new ground while plots in the world have owners, and new ground, copying and exchanging while a work runs there.
- `/plot database export` writes everything into one readable file, so nobody is locked in.

### 21.2 What is taken over

> **`/plot import [-n] [-f] [folder]`** · `soulplots.admin` · common · any

| From | To | Notes |
|---|---|---|
| `config/worlds.yml` | `worlds.toml` | worlds of plots, and areas of the type `AUGMENTED` and `PARTIAL` with each terrain: the latter below `areas` of their world, each is called `<name>-<lowest plot>-<highest plot>` and has what the world says where it says nothing itself **[O15]**. `restore_terrain` is off, so that ground with the terrain `ALL` is never made anew until the operator wants it. An area with an unknown terrain is named and left out with its plots, and so is one where another one lies already |
| `config/settings.yml` | ours | 20.2; the rest is listed |
| `config/components.yml` | `components.toml` | the list `presets`. Ours have names, made from those in the menu, with a number in front if the order would change. They take the place of our example; entries somebody has made here stay. One whose component or blocks do not exist here is left out and named |
| `storage.db` (SQLite, with or without a prefix for its tables [ST]) | our storage | plots, owners, added, trusted, denied, flags, names, homes, merged directions, ratings, comments, clusters, grants, time of claiming; read as described below **[O15]** |
| `schematics/` | the same folder | including `GEN_ROAD_SCHEMATIC` |
| Backups | ours, in the list of the plot | those of plots that come over and still belong to whoever made them. They stay schematics and are put on the plot by `backup load`; one that cannot be read changes nothing. `backup.backup-limit` counts them as well. Layout: `backups/<area>/<X>-<Z>/<owner's UUID>/<area>-<X>;<Z>-<milliseconds>.schem` **[O15]** |
| `user_data.db` | not needed | names come from the server |
| Language files | not taken | our texts are ours |
| Permissions | table in the documentation | `plots.` becomes `soulplots.`, one command in most permission plugins |

- `/plot import areas <file>` takes over only the areas of a `worlds.yml`, for files from guides.
- **It counts from the next start on.** The command writes everything into the folder `import/`, and a file there says that it is complete. The next start puts settings, areas, schematics, plots and what is kept of players into their places and deletes the folder last. A server that is killed at any moment has the old state or the whole new one. Another import before the start replaces the first.
- `-n` only shows what would happen. The old folder is never changed. The import refuses if plots exist already, unless `-f`, which adds missing ones and never replaces any.
- It lists: plots per area, three plots with the members of each list, unknown flags (kept), values it could not read, settings without a counterpart. The answer has the first 15 things that are lost, `import-report.txt` all of them.
- A setting somebody has changed here already stays and is listed with the old value.
- Rules of `auto-clear` with a `threshold` keep it with their weights, but staff are asked about each plot, whatever `confirmation` said: what is measured is not exactly the same.
- **Entries that contradict each other** (merged directions known by one side only, two plots with one id, members in two lists) are repaired by fixed rules and listed.

**How `storage.db` is to be read [O15]** (structure seen in a file the original wrote):

| Where | What |
|---|---|
| `plot` | `id`, `plot_id_x`, `plot_id_z`, `owner` (UUID as text), `world` (**the area's name**), `timestamp` (milliseconds) |
| `plot_helpers` | the **trusted** players: `plot_plot_id`, `user_uuid` |
| `plot_trusted` | the **added** players. **The names of these two tables are the wrong way round;** going by them would give every member the wrong rights |
| `plot_denied` | the denied players |
| everybody (`*`) | the UUID `00000001-0001-0003-0003-000000000007` in these lists |
| `plot_settings` | `alias`; `position`: `DEFAULT` or `x,y,z,yaw,pitch`, x and z from the plot's first block, y of the world; `merged`: sum of 8 north, 4 east, 2 south, 1 west, empty or 0 for none. `biome`, `rain`, `custom_time`, `time`, `deny_entry` are left from old times and not used |
| `plot_flags` | `plot_id`, `flag`, `value` as text, as one would enter it. `keep` in milliseconds, `done` in seconds since 1970 |
| merged plots | name and home only at the base plot; members and flags are repeated at every part |
| plots of the server | flag `server-plot` = `true`; `owner` still holds the former owner, who must **not** get rights |
| `plot_rating` | one number per player: 1 to 10, or with categories one decimal digit each, value + 1, the first category in the last digit |
| `plot_comments` | `world` (area), `hashcode`: `X · 65536 + (Z & 65535)` as a signed 32-bit number, `inbox`, `comment`, `timestamp` (seconds), `sender` (**a name**, no UUID) |
| `cluster`, `cluster_settings`, `cluster_invited`, `cluster_helpers` | two corners, owner, area; the cluster's name is `alias` of its settings; `position` as in `plot_settings`, counted from the first block of its lowest plot **[A]**; one outside the cluster is left out and named; `timestamp` is a date as text |
| `player_meta` | `grantedPlots` (4 bytes, big-endian); `attrib_<switch>` with one byte for each `/plot toggle` |

### 21.3 Worlds

- **Blocks need no conversion:** the world is an ordinary Minecraft world. What matters is the ground that will be generated from now on: chunks never visited, clearing, unlinking. It has to continue the old grid to the block (3.2) and use the same road schematics in the same way (16.3).
- **Check before the first change:** after the start, up to 64 saved chunks of each new area are compared with what SoulPlots would generate there, the two highest layers of each column of road and of wall, and whether it was higher. An area fits if at most 5 % of the columns of road differ (50 % of the walls where the road has nothing else, as players change these). Until that is known, and as long as it does not fit, clearing, giving up, joining, unlinking and moving plots and making roads is refused there. `/plot import agree <area>` ends that. Of an area inside of a world only chunks that lie in it as a whole are compared: the original has left some at its edge as they were **[O15]**. With the terrain `ALL` there is nothing to compare, with `ROAD` only the roads and walls.
- **The world's generator:** worlds moved from Paper carry the name of the original as their generator. Soulshale refuses to start a world whose generator is missing, which is right. A world straight from Paper has no generator stored in Soulshale's way, and SoulPlots takes it over by loading it. Where another one is stored, `/plot import generator <area>` **[A]** replaces it without a restart, always after a question: old chunks stay, new ones come from SoulPlots, and Soulshale refuses `/plot trim` in this world from then on. The main world cannot be unloaded; it needs Soulshale's setting `generation.switch` and a restart, which also keeps `/plot trim` working.
- Until SoulPlots answers for such a world, nobody can get in; there is no moment without protection.

### 21.4 Step by step

1. Move the server to Soulshale as its guide says. Take out PlotSquared, put in SoulPlots; leave the folder `plugins/PlotSquared` where it is.
2. **Data in MySQL:** while the original still runs, `/plot database sqlite` there writes it to the file the import reads [I].
3. Start, `/plot import -n`, read the list, `/plot import`, restart.
4. Change permissions `plots.` to `soulplots.`.

> **`/plot database <export | backup | check>`** (`convert`) · `soulplots.database` · rare · console: takes the place of the original's conversion between SQLite and MySQL. None of the three changes a plot, so none asks first.
  - `export` writes all plots into one readable JSON file in `exports/`.
  - `backup` puts a copy of `plots.log` as it is now into `copies/`. It stays until somebody deletes it, whatever `storage.daily-copies` says.
  - `check` reads the file again, compares it with the plots in memory, and reads all copies to their end. It names the first ten differences and changes nothing.
  - *Left out:* `sqlite`, `mysql` and `import` of the original. There is no database server to convert to or from (21.1), and reading the original's data is `/plot import`.

- `/plot uuidconvert` is left out (27.3).

## 22. What SoulPlots offers other plugins

### 22.1 Soulshale's protection contract

| Question | Answer |
|---|---|
| `may` BREAK, PLACE, INTERACT, DAMAGE, ENTER | the decision of section 4 at this place, for the block or the kind of being that is named; without a name for a block no flag names, and for an animal |
| `may_area` | for a box: allowed, denied or mixed with one bit per block. **Counts as editing with a tool:** added players are refused, `no-worldedit` refuses all (23.2) |

- Soulshale asks providers one after the other until one says allowed or denied. **SoulPlots therefore only ever answers "denied" or "no opinion"** and asks to be placed first. So a region of SoulGuard inside a plot world is still heard, and one refusal of either is enough, as with the originals.
- Answers come from any thread, from one consistent state, without waiting.

### 22.2 Placeholders

All of the original's [PH], with our prefix, and with the old one as long as no other plugin offers it, so that scoreboards go on working:

- About the plot one stands in, `%soulplots_currentplot_…%`: `alias`, `owner`, `owners`, `members`, `members_added`, `members_added_list`, `members_trusted`, `members_trusted_list`, `members_denied`, `members_denied_list`, `can_build`, `xy`, `x`, `y`, `abs_xy`, `abs_x`, `abs_y`, `rating`, `biome`, `size`, `creationdate`, `flag_<flag>`, `localflag_<flag>` (only what is set on the plot) [CL].
- About the player: `has_plot`, `plot_count`, `base_plot_count`, each also with `_<world>` or `_this`; `allowed_plot_count`, `total_grants`, `world_name`.
- About the server: `server_plot_count`, `server_base_plot_count`, also per world. They stand behind our prefixes as well: `%soulplots_server_plot_count%`, not `%server_plot_count%`.
- Our addition: `%soulplots_currentplot_cluster%`, the name of the cluster the plot lies in.
- Reading one never waits for a file or a chunk. The biome is looked up in the background, so it is empty at first and can be some seconds old.
- `enabled-components.external-placeholders` false turns them off.

### 22.3 Events

Before and after, where a plugin may refuse the first: claim, automatic claim (also with the plots chosen), merge, automatic merge, unlink, change of owner, delete, clear, copy, move, swap, paste of a schematic, backup, component and biome, flag set or removed, denied, trusted, added, removed from the lists, teleport to a plot with its cause, rating, marking as done, buying. Only after: entering, leaving, a being removed from the road (with 17.7) [EV].

- Our addition: before and after everything that changes a cluster. Setting its home is only told afterwards.
- There are five of them, `soulplots:ask`, `soulplots:plot`, `soulplots:cluster`, `soulplots:ground` and `soulplots:crossed`, with lines `key=value` as in SoulGuard. Each has a second name with `-fields` at its end, under which it says the same with fields, for plugins in Java and other languages: [For developers](for-developers.md).
- Others are asked last, when all rules of SoulPlots are met, and before any payment. Kicking, the name and the home of a plot are not asked.
- What happened afterwards is told by comparing the plots before and after, so no change can be forgotten, whoever made it.
- Entering and leaving is told only while another plugin has a handler for it, which Soulshale knows.

### 22.4 Functions

Native, WASM and Java plugins call them through the server [API]: areas, plot at a place, what flags come to, plots of a player, all data of a plot, how many somebody may claim; claim, set flags, name, home and owner, add and remove members, on request only if all that is still as the caller has seen it; clear, give up, join, take apart, copy, move and swap plots, paste schematics, set blocks and biomes. The [reference for authors](api.md) describes them, section 16 of the [architecture plan](architecture.md#16-the-interface-for-other-plugins-pl25) the reasons.

Plugins add flags of their own with type, default and help, at any time, also hidden ones that only keep something for them. SoulPlots keeps and shows them like its own and does nothing with them. Their values stay in the files when the plugin is gone. [For developers](for-developers.md#flags-of-your-own) says how.

*Later:* limits given by a plugin.

**Java plugins that build on PlotSquared** (HoloPlots, Plot2Dynmap, PlotHider and others) do not find it with SoulPlots. An imitation of its Java interface would be a project of its own (decision 6).

## 23. SoulKit, SoulEdit, SoulGuard and the WASM build

### 23.1 What SoulPlots needs from SoulKit

SoulKit is built soon. The first table is what **its design has to allow from the start**, because adding it later would change how every command is described; the second can be added when SoulPlots begins.

| Allowed for from the start | Why |
|---|---|
| An optional argument **before** the subcommand, taken only if it fits (`/plot 3;-2 clear`) | nearly every command of SoulPlots; suggestions and help must know it |
| One root with many names, and many names per subcommand | 2.1 |
| Two paths to one subcommand (`sethome`, `set home`) without describing it twice | 2.1 |
| An argument with several players: commas, `*`, offline names, UUIDs, looked up off the tick, before the command's body runs | 2.4; SoulGuard's owners and members are the same case |
| **Confirmation** as an outcome of a command: the question, a time limit, a click, and running with the state checked again; also a confirmation **by another player** | 2.5, 13.1 |
| Arguments whose suggestions depend on an earlier one (value after the flag) | 7.1; SoulGuard's `/rg flag` as well |
| Settings with a free number of named sections, each with a whole set of fields and defaults (areas, expiry tasks, presets) | 16, 17.2, 12.2; and writing single values back without losing comments |
| Reading YAML besides TOML | 20.1; SoulGuard's regions, too |

| Can be added later | Why |
|---|---|
| Data per player with an open list of fields, on disk, for offline players too | switches, grants, stored game mode and flight |
| Highest number of a permission `x.<n>` | 2.6 |
| Titles, action bars, menus' texts from language files | 7.4, 12.2 |
| Waiting before a teleport, broken off by moving | 11 |
| Progress messages for long work | 2.8 |

Storage, plots, menus and reading SQLite stay in SoulPlots until a second plugin needs them.

### 23.2 SoulEdit

**As a library.** SoulPlots must write very many blocks, quickly and within a budget: clear, merge, copy, swap, paste, regenerate. SoulEdit's core has this already or gets it: writing by sections, patterns, clipboard, schematic formats, expressions. SoulPlots uses this crate and does not repeat it. **It never needs the plugin SoulEdit on the server.** The original needs WorldEdit.

- These parts stay in SoulEdit's repository, as crates other plugins use too (architecture plan, 2.2). SoulPlots uses them without commands, sessions and history.
- **One budget:** if SoulEdit and SoulPlots both work in the same tick, their times add up. Soulshale's planned "time left in this tick" solves it for all plugins; until then the sum of both defaults stays below 20 ms.

**As a plugin on the same server**

- Edits reach only plots the player may edit: owner and trusted, in unowned plots and on roads only with `soulplots.admin.build.unowned`, `.road` [WE]. SoulEdit asks the protection contract and leaves out what is refused.
- **Added players may build by hand but not edit** [M]. `may` cannot tell the two apart, `may_area` can, because only tools ask it.
- `soulplots.worldedit.bypass` with `/plot toggle worldedit` lifts the limits for oneself [WE], as far as they hold only for tools: being added, and `no-worldedit`. The original lets such players edit everywhere; Soulshale's contract forbids an answer to tools that is more lenient than by hand, so plots of others need `soulplots.admin.build.other` as well. `enabled-components.worldedit-restrictions` false lifts them for all.
- The original also forbids some WorldEdit commands and limits iterations and volume (50 million) for players without bypass [WE]. SoulEdit has limits of its own for this, so SoulPlots adds none.
- `/plot area single` and the corners of partial areas read SoulEdit's selection.
- `//wea` in SoulEdit shows the area one may edit; SoulPlots answers with the plot.

### 23.3 SoulGuard

Both protect, with different rules: SoulGuard asks regions with priorities, parents and groups; SoulPlots asks one plot with tiers. **The decision stays separate; everything before it is the same** and must be built once:

| Shared | Was planned in SoulGuard as |
|---|---|
| which block, item or being belongs to which class (door, container, vehicle, animal …) | `core::catalog` |
| who acts: arrow → shooter, TNT → who lit it, piston → its place | `core::decide`, handlers |
| which events there are, which questions each one asks and at which places, and how a refusal is carried out (give the item back, send the block again, take single blocks out of an explosion) | `core::rule`, `handler` |
| handlers that rest until something needs them | `wake` |
| following players from block to block; game mode and flight given back, also after a crash | `players`, `effects` |

- **Decided** (decision 4): SoulGuard is built first and keeps these parts in two crates of their own that know no regions, `soulkit-protect` and `soulkit-protect-server`. They ask "may this subject do this kind of action here?" and get an answer. They are in SoulKit's repository now. What is shared and what SoulPlots has to provide stands in [SoulKit's design, section 12](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#12-protecting-places).
- **Together on one server:** each decides for itself, one refusal is enough. SoulGuard's regions inside plot worlds go on working, for example for a spawn. In a world where only SoulPlots protects, SoulGuard rests.
- SoulPlots needs neither SoulGuard nor SoulEdit.

### 23.4 The WASM build

Soulshale does not let WASM plugins generate worlds. So the WASM build of SoulPlots

- **can:** partial areas in ordinary worlds (the ground is written as an edit, not generated), single plots; protection, commands, flags, members, everything that needs no generator; placeholders, events and functions for other plugins (22), and answers about what is protected once the operator has granted `services.provide`; the import with the grant `files.read.PlotSquared`; plots in a part of a landscape, whose ground comes back with the grant `worldgen.areas`.
- **cannot:** plot worlds. `/plot setup` says so and names the native package; a world that needs our generator does not start. No work on several threads, so large clearing takes longer.

A plugin for plots without plot worlds is of little use. **Decided** (decision 2): keep the code free of anything that hinders WASM, but publish a WASM package only when Soulshale lets WASM plugins describe such a world.

## 24. Goals

Speed ranks before memory, a correct answer before both. The numbers are goals to be measured, not promises. They follow from measurements with SoulEdit on Soulshale: writing 1 million blocks takes 0.11 to 0.16 s of a tick's time in total, reading them about 2 ms.

### 24.1 The hot paths

| Path | How often | What makes it cheap |
|---|---|---|
| Which plot is this block in? | every protected event, every step | arithmetic on the grid, then one look into a table; no search |
| May this player do it? | every block, hit, click | owner and lists sorted by UUID; flags of a plot in a compact set; area defaults merged in advance |
| Fluids, pistons, growth, spawning | thousands per tick, without players | same chunk, same plot in most cases; handlers rest while no loaded world has plots |
| Movement | every step of every player | compare block and cell; go on only if the cell changes |
| Generating | up to thousands of chunks per second, many threads | layers as ready-made chunk sections; only roads and patterns differ; everything prepared per area once |
| Clearing, merging, moving | rare, but up to 100 million blocks | whole sections; skip those that are already right; budget per tick |
| Caps | every new being | the count of a plot is remembered and added to instead of counting its beings each time |

### 24.2 Targets

| Goal | Value | Reason |
|---|---|---|
| **Idle:** no area in any loaded world | no handler awake, no task per tick, below 1 MB | as in SoulGuard |
| Areas exist, nobody online | below 0.05 ms per tick | only nature in loaded chunks |
| Find the plot at a block | below 50 ns, the same with 10 and with 100,000 plots | arithmetic and one look |
| Decide about an action | below 0.3 µs on average, 1 µs at most, without allocating | block events come in tens of thousands per second |
| Step inside the same plot | below 30 ns | 500 players, 20 steps a second: 0.3 ms per second |
| Generate a chunk of a flat plot world | not slower than Soulshale's own flat world by more than a quarter | flying must not run ahead of it |
| The same with road schematics | at most twice that | |
| Clear a plot of 42 × 42 | below 1 s, at most 10 ms per tick | 0.68 million blocks, about 0.1 s of work |
| Clear a plot of 512 × 512, built on up to half its height | below 40 s, the same limit per tick | 100 million blocks, a third of the sections already empty |
| Clear a plot nobody has built on | below 0.1 s | comparing instead of writing |
| Merge two plots of 42 × 42 | below 0.5 s | 0.1 million blocks |
| Swap two plots of 42 × 42 | below 2 s | reading and writing both |
| Memory for clearing, copying, pasting | below 64 MB, whatever the size | chunk by chunk |
| Claim, answered | in the same tick; on disk within 1 s | |
| `/plot auto` with 100,000 plots | below 0.1 ms | the next free plot is remembered, not searched from the centre |
| 100,000 plots, 3 members and 3 flags each, in memory | below 25 MB | about 150 bytes of data each |
| Start with 100,000 plots | below 1 s | |
| Import of 100,000 plots | below 30 s | |

All of them are measured on a prepared world, together with a number that shows what a tick costs with and without SoulPlots: 100 players building, pistons and fluids running.

## 25. Differences from the original

| Difference | Reason |
|---|---|
| No `/plotsquared`, `/p2`, `/ps`, `/2`, `/plotme` (2.1) | the plugins go by their own names |
| Messages have the look of all our plugins, not the original's colours and brackets (2.7) | one look for whatever a server uses of us; colours and name are settings |
| Permissions `soulplots.*` instead of `plots.*` | own plugin, as with SoulEdit and SoulGuard; a table and one bulk command of the permission plugin help |
| No MySQL; own storage; the original's data only imported | nothing in the documentation needs a shared database; a server beside the server costs start time and can fail |
| Unreadable plot data closes the areas instead of showing plots as free | loss of data: strangers could claim and clear |
| Daily copies of the storage | loss of data |
| An explosion that hurts or pushes somebody is seen also where `explosion` is off | Soulshale: hurting and showing are one step; the original shows nothing |
| A new world under an old name can begin without plots (`new_world_starts_empty`, off; 21.1), and the old one gets its own back. By default plots go by the name of the world as in the original, but the console says once that it is another world | loss of data: plots of a deleted world lie in the new one, and clearing them out takes them from the old one for good. On by default it would leave plots without owners when a world has lost its identity on a move |
| Clearing, merging and moving go on after a restart | loss of data: half a plot, half a swap |
| Backups for merged plots | loss of data |
| Copied, moved and swapped plots stay closed until their ground is on the disk | loss of data: a crash could take a part of the plot, and what was built meanwhile |
| What has come to a plot is kept for a day and compared after a crash | loss of data: a restored backup or a power cut |
| Deleted plots can be brought back by admins for 24 hours | loss of data |
| `unlink` names the blocks that will be lost and makes a backup | loss of data |
| Expiry leaves out plots whose owner's last visit is unknown | loss of data: after moving over, every plot would be affected |
| A mistake in `auto-clear` switches expiry off | loss of data: plots would go that were meant to stay |
| `calibrate-analysis` shows weights and threshold instead of writing them into the settings; an imported rule with a threshold asks staff about each plot | loss of data: they decide what is deleted, and the original's exact formula is not documented |
| `ban-deleter` asks staff on entering instead of deleting at once | loss of data: a ban can be a mistake and is often lifted |
| `purge` asks also with `soulplots.confirm.bypass`, and leaves merged plots that belong to somebody else as well | loss of data: many plots of others at once |
| `database` has `export`, `backup` and `check` instead of `sqlite` and `mysql` | no database server; own storage |
| Surplus blocks with contents, vehicles, stands and frames in a chunk are never deleted, only prevented; of beings those stay that have a name or belong to somebody | loss of data |
| `build.other` and `destroy.other` work without `interact.other` | the original's documentation names it as a trap; nobody can rely on the opposite |
| Settings files are TOML instead of YAML, with the same names (*Proposal*, decision 9) | as in SoulEdit and SoulGuard; single values can be written back without losing an admin's comments, and mistakes are found with their line |
| Budget per tick 10 ms instead of 30 | speed: a tick has 50 ms for everything |
| For the caps a plot is counted when something new wants to appear, not each time: a count that leaves room holds for 30 seconds, during which new beings are added to it; one that leaves none for a second. What a player puts up is refused only after a fresh count | speed. Beings that walk in can take a plot over its cap for 30 seconds |
| Mixtures of blocks are placed by position, not at random | speed (no state between threads), and the same chunk always looks the same |
| Downloads stay in a folder of the server, and a setting says at which address a web server offers it; no uploads | licence and privacy: the web service and its protocol belong to the original's makers |
| `auto` takes no schematic for several plots at once | none has their size |
| `regenallroads` asks first, goes region file by region file and survives a restart | loss of data; ticks and memory |
| Forbidden blocks for components are shipped as tags | the same effect, also for new versions of Minecraft |
| WorldEdit is not needed | Soulshale; patterns and schematics come from SoulEdit's core |
| `soulplots.worldedit.bypass` does not open plots of others, unowned ones and roads (23.2) | Soulshale: tools may not be permitted more than hands |
| No commands or iterations of WorldEdit forbidden | SoulEdit's own limits do it |
| `/plot setup` can take all defaults at once | addition, changes nothing else |
| `/plot setup` does not ask for a generator | there is only one |
| `/plot components <preset>`, `/plot music <disc>` and `/plot area create selection` | additions; what a click on a menu does can also be typed |
| New ground inside of a world is confirmed even with `soulplots.confirm.bypass` | loss of data: a whole piece of a world would be gone by one mistyped line |
| Augmented worlds of a generator of another plugin that does not work apart from its world: only terrain `none` and `all` | Soulshale: such a generator cannot be asked for ground again |
| Containers of the landscape come back empty and beings of structures do not come back; `generator.restore_terrain` decides whether terrain `all` is ever made anew | things for nothing; loss of data |
| Areas are not laid over others, and a new world does not take a folder that exists | loss of data |
| `/plot import`, `/plot regenallroads stop` | additions; moving over |
| `/plot 3;-2 cluster …`, names for `cluster tp` and `list` in other areas | additions, change nothing else; the console can manage clusters |
| `/plot trim` refuses areas that are only a part of their world | loss of data: the ground around them cannot be made again |
| Commands with a price are refused while no plugin keeps money | loss of data: plots would be given away because another plugin does not start |
| Payments are written down first, and open ones named after a crash | loss of data |
| At most 100 comments per box | anybody could fill the storage |
| No plot worlds in the WASM build | Soulshale |
| The ground from before a single plot is kept in a file of our own instead of a schematic; without it the plot is neither cleared nor given up | loss of data: what stood there would be gone for good |
| A single plot has at most 1000 blocks along each side, which a setting changes | loss of data: one mistyped corner would fill the disk |
| The game mode of an area is given back on leaving it, as that of a plot | loss of items otherwise: creative mode would last outside; and a region of SoulGuard inside a plot world works |
| Commands and plugins get players out of plots with `deny-exit` | the documentation says nothing; staff could not help otherwise |
| `chat.click-event-actions-to-remove` is not taken over | nothing to remove: clicks in players' texts never work |
| Other names of blocked commands of other plugins are not known | Soulshale, until it names them |
| `use *` and similar are refused instead of stored as `air` | the original's value does nothing; nobody can rely on it |
| `%soulplots_server_plot_count%` instead of `%server_plot_count%` | Soulshale: a prefix belongs to one plugin, and `server` would be taken from all others |
| Claiming never waits for a chunk | clearly better speed: the original can hold up the server for seconds |
| *Later,* worlds as plots (16.6): `merge` is refused; `schematic save` and `download` need `plot.size` | the original's `merge` leaves a plot whose `info` fails, its `schematic save` ends the server **[O17]** |
| *Later:* players sent out of such a world come to the spawn of the main world | the original throws them off the server **[O17]**; a setting brings that back |
| *Later:* whoever left the game in such a world comes back there, or at the spawn, not at the same coordinates of the main world | loss of items: the original puts them into the ground **[O17]** |
| *Later:* such a world that is cleared or deleted is kept as a backup | loss of data; the original's backup ends the server |

## 26. Where the public documentation is silent or contradicts itself

### 26.1 Contradictions, and what we take

| Topic | Sources | We take |
|---|---|---|
| Backups on destructive commands | settings page: on; backups page: off | on, the settings page is newer |
| `max-tiles` | settings page: 4096; chunk page: 3 | 4096 |
| Flag `chat` | text: false switches off; default "false" | default true, observed **[O11]** |
| `snow-form`, `snow-melt` | texts say the opposite of the defaults | the defaults: form no, melt yes, observed **[O11]** |
| `fly` | flags page: yes/no; API: enabled, disabled, default | the API |
| `done` | commands page: nobody can build; setting: off | the setting, observed **[O13]** |
| `feed`, `heal` without amount | flags page: 0 | 1, observed **[O11]** |
| `setowner` by owners | commands page: `plots.set.owner` | the admin permission is needed, observed **[O13]** |
| Goal of `copy` | commands page: one's own plot | a free plot, observed **[O7]** |
| `worlds.yml`: `plot.size`, `plot.height` | comments speak of the road | side of the plot, height of the floor |
| Permission for blocked commands | two different names on two pages | `…admin.interact.blockedcommands`; the import table names both |
| Flag of a plot's title | example sets `title`, table says `plot-title` | `plot-title` |
| `chatspy`, `chat-spy` | both occur | both work |
| `plots.admin.area.sudo` | named without a meaning | not taken over |

### 26.2 Observed on the original

On 2026-12-23 (O17: 2026-12-24, O19: 2026-12-25), from outside, with scripted players and by reading files the original wrote. PlotSquared 7.6.1 (the makers' published binaries), Paper 26.1.2, WorldEdit 7.4.6, LuckPerms, for prices Vault and EssentialsX. Areas with plot size 20 and roads of 0, 1, 2, 3 and 6 blocks, and with 42 and 7.

| | Question | Seen | Section |
|---|---|---|---|
| **O1** | Position of plots, walls, sign; direction of ids | a formula that fits all widths, also at negative ids | 3.2 |
| **O2** | Added players, several owners, server | one owner online is enough for the whole; the former owner of a server plot has no rights | 4.1 |
| **O3** | `*` and named players | the name beats `*`, in both directions; `remove *` removes only `*` | 4.1, 10 |
| **O4** | Which flag for which block and being | `use` for all that is right-clicked, `device-interact` for pressure plates only | 5 |
| **O5** | Merging, order of `auto` | the base plot's values win; after unlinking all parts keep them | 7.1, 9, 13 |
| **O6** | Explosions, fluids, pistons, sand at the edge | everything ends at the wall; beings are hurt only with `pve` | 6 |
| **O7** | Questions before commands; copying, moving | only clear, delete, unlink, setowner ask; nobody with `plots.*` is asked | 2.5, 12.3 |
| **O8** | How often refusals are told | the same text again only after 5 seconds, in the chat | 2.7 |
| **O9** | Alias | 1 to 49 characters, unique per area | 12.1 |
| **O10** | Numbered permissions | without a number the limit is 0 | 2.6, 7.1, 10, 13 |
| **O11** | Defaults and values of flags | as in section 7; a flag `fall-damage` does not exist | 7 |
| **O12** | Economy | taken at once, without a question; `sell` per plot when deleting | 19 |
| **O13** | `setowner`, `rate`, `done` | `setowner` needs the admin permission; one rating for good; `done` stops nobody | 9, 12.3, 14.3 |
| **O14** | Components, road schematics | west road and north-west crossing, turned counterclockwise for north and south | 12.2, 16.3 |
| **O15** | `storage.db`, backups | complete; two tables have swapped names | 21.2 |
| **O16** | Names of the main command | seven, without `plot2`, `plotz`, `ap` | 2.1 |
| **O17** | Worlds as plots, on 2026-12-24 | area `*`, a world `X_Z` for each plot, unloaded after 13 to 16 seconds; several commands fail, two end the server | 16.6 |
| **O18** | Colours of the sign | gold, gray and dark gray, not bold, not glowing; read from the signs in the worlds it saved | 3.2 |
| **O19** | Pushes, on 2026-12-25 | explosions as in section 6; without `pve` they push nobody, the owner on their own plot neither; `pvp`, `animal-attack`, `hostile-attack` and `invincible` change nothing about TNT; from the road nothing reaches into a plot | 6 |

**Not seen** and still assumptions: everything marked **[A]**, the commands for the console in 2.5, a mace swung on the road beside a plot, sculk sensors, and buckets of strangers.

**Seen besides:** when many players claimed plots in chunks that were not loaded, the original held up the server for more than 30 seconds, because it waited for a chunk inside a tick. SoulPlots never waits for a chunk in a tick: the claim holds at once, wall and sign follow when the chunk is there.

## 27. The first version and what can come later

### 27.1 The first version

Plot worlds, partial areas and single plots with setup, road schematics and generation; claiming, limits, grants; all member commands; all flags of section 7; info, list, visit, home; clear, delete, copy, move, swap, merge, unlink; components, presets, biome, music; done, ratings, likes; plot chat and comments; schematics, download to a folder, backups; expiry by days, purge; economy with buying; border; clean roads; placeholders, protection contract, events; import. With it a normal server using the original can move over.

### 27.2 Later

Each has its place already and needs no rebuild:

| What | Why not at once |
|---|---|
| Limits per chunk for edits with SoulEdit | SoulEdit has to ask about the block, not only the place |
| Each plot a world of its own (16.6) | rare; planned, not decided. At most 1,024 worlds can be loaded at the same time |

**Waits for Soulshale**

| What | For what |
|---|---|
| Plot worlds in the WASM build | generators for WASM |

### 27.3 Left out for good

| What | Why |
|---|---|
| MySQL | section 25 |
| `/plot save`, `/plot load`, `web.*` | belong to a web interface the original has given up itself |
| `/plot debugexec` with scripts, `allcmd`, `addcmd`, `remove-flag` | runs JavaScript inside the plugin; what is useful of it has its own command (17.3) |
| `/plot debugpaste` | sends settings to a foreign server |
| `debugsavetest`, `debugloadtest`, `debugimportworlds`, `relight`, `toggle debug` | tools of the original's developers |
| Update checker | Soulshale's matter |
| Settings of section 20.3 | reasons there |
| Import from PlotMe | the original has dropped it, too; servers go by way of an old version |
| `/plot uuidconvert` | no longer among the commands of the original's documentation. Players are kept by the id the server gives them; for the ids of another mode each name would have to be asked for at a foreign service, and names nobody knows would lose their plots **[A]** |

## 28. Licence

- PlotSquared is under the **GPL, version 3**. There is one edition: the finished file is sold on SpigotMC, the source is public. It is not offered on Modrinth or Hangar. Versions up to 1.12.2 of Minecraft are a separate, ended line.
- Our plugins are under Apache-2.0. The GPL would extend to anything that contains parts of the original. **What follows:** nothing of it may go into SoulPlots: no code, no translated code, no texts, no messages, no documentation, no default files with their comments, no schematics or images. Names of commands, flags and settings, defaults and the form of data files are needed so that users find their way; they are used as facts, everything around them is written new.
- Whoever works on SoulPlots does not open the original's repository. Its documentation links to source files under nearly every command; these links are not followed. Descriptions of issues sometimes quote code; such parts are not used.
- The name "PlotSquared" appears only where it is needed to say what SoulPlots replaces or imports. No logo; the page says that there is no connection to IntellectualSites. The web service for downloads is theirs, too (15.2).
- This is our reading, not legal advice.

## 29. Decisions on the scope

Decided on 2026-12-23, all as proposed:

1. **Permissions:** only `soulplots.*`, with a table for changing over. (2.6)
2. **WASM:** no package until WASM plugins can describe worlds; nothing in the code stands in its way. (23.4)
3. **MySQL:** neither for running nor for the import. (21)
4. **Shared protection** with SoulGuard as crates of their own, built with SoulGuard. (23.3)
5. **Downloads** to a folder of the server; the address shown to the player is a setting. (15.2)
6. **Java plugins that need PlotSquared** do not find it; the page says so. (22.4)
7. **Observing the original** on a test server: done (26.2).
8. **First version** as in 27.1, with single plots.

Open:

9. **Settings files in TOML** instead of YAML. *Proposal:* yes. (20.1)

## 30. Commands and permissions at a glance

`[plot]`: takes a plot in front. Admin: permission for other people's plots. All names below start with `soulplots.`; the original's start with `plots.`.

| Command | Aliases | [plot] | Permission | Admin |
|---|---|---|---|---|
| help | ? | | use | |
| confirm | | | confirm | |
| info | i | yes | info | admin.info.force |
| list | l, find, search | | list, list.<filter> | |
| near | | | near | |
| caps | | yes | caps | admin.caps.other |
| target *(waits)* | | | target | |
| home | h | | home | |
| visit | v, tp, teleport, goto, warp | | visit, visit.<kind> | admin.visit.untrusted |
| middle | center, centre | yes | middle | |
| claim | c | yes | claim, plot.<n>, claim.<schematic> | admin.command.schematic |
| auto | a | | auto, auto.mega | admin.command.schematic |
| buy | | yes | buy | |
| grant | | | grant, grant.check, .add | |
| setowner | owner, so, seto | yes | | admin.command.setowner, also for one's own |
| delete | dispose, del | yes | delete | admin.command.delete |
| trust | t | yes | trust, trust.<n>, .everyone | admin.command.trust |
| add | | yes | add, add.<n>, .everyone | admin.command.add |
| deny | d, ban | yes | deny, deny.<n>, .everyone | admin.command.deny |
| remove | r, untrust, ut, undeny, ud, unban | yes | remove | admin.command.remove |
| kick | k | yes | kick | admin.command.kick |
| leave | | yes | leave | |
| merge | m | yes | merge, merge.<n>, .all, .other, .keeproad | admin.command.merge, .other.offline |
| unlink | u, unmerge | yes | unlink | admin.command.unlink |
| sethome | sh, seth, set home | yes | set.home | admin.command.sethome |
| alias | setalias, sa, name, rename, setname, seta, nameplot | yes | alias.set, .remove | admin.alias.set, .remove |
| desc | setdescription, setdesc, setd, description | yes | set.desc | set.flag.other |
| set | s | yes | set, set.<component> | admin.unsafe |
| components | | | components | admin.components.other |
| setbiome | biome, sb, setb, b | yes | set.biome | |
| music | | yes | music | admin.music.other |
| flag | setflag, f | yes | flag, flag.<command>, set.flag.<flag>.<value> | set.flag.other |
| clear | reset | yes | clear | admin.command.clear |
| copy, move, swap | copypaste, –, switch | yes | copy, move, swap | admin.command.<command> |
| done | submit | yes | done | admin.command.done |
| continue | | yes | continue | admin.command.continue |
| toggle | chat, wea | | toggle, toggle.<switch> | admin.command.chat, .autoclear, worldedit.bypass |
| comment | msg | yes | comment | |
| inbox | | yes | inbox, inbox.<right>.<box> | admin.inbox.other |
| rate | rt | yes | rate | admin.command.rate |
| like, dislike | | yes | like, dislike | admin.command.rate |
| schematic | sch, schem | yes | schematic, schematic.<command> | admin.command.schematic.save, .paste |
| download | dl | yes | download, download.world | admin.command.download |
| backup | | yes | backup, backup.<command> | admin.backup.other |
| setup | create | | | admin.command.setup |
| area | world | | area, area.<command> | |
| createroadschematic | crs | | createroadschematic | |
| debugroadregen | | | debugroadregen | |
| regenallroads | rgar | | regenallroads | |
| purge, debug, import | | | | admin |
| condense | | | | admin |
| trim | | | | admin |
| template export, import | | yes | | admin |
| cluster | clusters | yes | cluster, cluster.<command>, cluster.<n>, cluster.resize.expand, .shrink | cluster.<command>.other |
| database | convert | | database | |
| reload | rl | | | admin.command.reload |
| debugallowunsafe | | | debugallowunsafe | |
| plugin | version | | use | |

**Without a command:** `permpack.basic`, `.basicflags`, `.basicinbox`; `comments.notifications.enabled`; `projectile.other`, `.unowned`; `teleport.delay.bypass`; `gamemode.bypass`; `flag.notify-enter.bypass`, `flag.notify-leave.bypass`; `admin.chat.bypass`, `admin.border.bypass`, `admin.economy.bypass`, and everything in section 4.3.

## 31. Sources

Read in December 2026. Pages without another address are below `https://intellectualsites.gitbook.io/plotsquared/`.

| Letter | Page |
|---|---|
| [AN] | `optimization/plot-analysis` |
| [API] | `api/api-documentation`, `api/flag-api` |
| [BB] | `features/block-bucket` |
| [BK] | `features/plot-backups` |
| [BP] | `permissions/bypass-permissions` |
| [C] | `features/commands` |
| [CH] | `optimization/chunk-processor` |
| [CL] | `Changelog` in the older wiki, https://github.com/IntellectualSites/PlotSquared-Documentation/wiki |
| [CP] | `customization/plot-component-presets` |
| [CS] | `features/chestshop-compatibility` |
| [EV] | `api/event-api` and the list of events in the API documentation |
| [F] | `features/plot-flags` |
| [FO] | the makers' post in Sponge's forum, https://forums.spongepowered.org/, "PlotSquared - Grief Protection" |
| [I] | `getting-started/installation` |
| [IS n] | description of an issue, https://github.com/IntellectualSites/PlotSquared/issues |
| [JD] | API documentation, https://intellectualsites.github.io/plotsquared-javadocs/ |
| [M] | `features/plot-membership-tiers` |
| [PC] | `customization/plot-components` |
| [PH] | `customization/placeholders` |
| [PP] | `permissions/permission-packs` |
| [RN x] | release notes, https://github.com/IntellectualSites/PlotSquared/releases |
| [RS] | `schematics/road-schematic` |
| [S] | `configuration/settings` |
| [SA] | `customization/single-plot-area` |
| [SC] | `schematics/schematic-on-claim` |
| [SG] | `schematics/schematic-generation` |
| [ST] | `configuration/storage` |
| [VT] | `features/vanilla-tags` |
| [W] | `configuration/worlds` |
| [WE] | `features/worldedit-features` |
| [WR] | `optimization/world-reduction` |

What the older wiki says was used only where the present pages are silent.
