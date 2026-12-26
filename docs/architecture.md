# SoulPlots: architecture plan

Basis: the [behaviour specification](specification.md) ("the specification") with the original as observed in its section 26.2, SoulKit's [design](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md) with the shared protection (its section 12), SoulGuard's [architecture plan](https://github.com/hthoene/SoulGuard/blob/main/docs/architecture.md), and SoulEdit's code. State of the plan: 2026-12-23; Soulshale `dev` at `4bfd22bbe`, SoulKit at `123a259`, SoulGuard at `0afddb1`, SoulEdit at `77a5d54`. Code and documentation were read. The three crates stand since PL1 (12.2). What Soulshale does with plot worlds was tried with a throwaway plugin on Soulshale beta.38 (13.1).

**Marks**

| Mark | Meaning |
|---|---|
| **[A]** | Assumption or calculated figure, not measured. Section 13 lists those that matter with the package that confirms them. |
| **[M]** | Measured with SoulEdit on Soulshale beta.37, on a shared machine: processor times are reliable, wall times rough. |
| **[M2]** | Measured without a plugin on beta.38, section 15.3. |
| **[PL2]** | Seen or measured in the trial, section 13.1. |
| ***Proposal*** | Not decided yet; the text says what changes if the answer is another one. |
| **[O1]** … **[O17]** | Follows from this observation of the original, section 26.2 of the specification. |
| **T1** … | Targets, section 10. |
| **PL1** … | Work packages of SoulPlots, **OW1** … those of section 15.7; **P1** in SoulKit and SoulGuard, **E2** in SoulEdit, **K3**, **K4** in SoulKit. Section 12. |

## Contents

0. The plan in twelve sentences
1. Crates and modules
2. What comes from the other repositories
3. Plots in memory: finding and deciding
4. The shared protection: is the interface enough?
5. SoulGuard and SoulPlots on one server
6. The blank ground: generating, clearing, unlinking
7. Changing the ground: works
8. Storage, settings, data per player
9. Import from PlotSquared
10. Targets and how they are measured
11. Gaps in Soulshale by package
12. Order of the work
13. Open assumptions
14. Risks
15. Each plot a world of its own (PL27)
16. The interface for other plugins (PL25)

---

## 0. The plan in twelve sentences

1. Three crates as in SoulEdit and SoulGuard: a core with plots, rules, ground and files, the commands, and a thin plugin crate that alone knows Soulshale. A fourth, small one is for the authors of other plugins.
2. What is done to which block and who does it comes from the protection shared with SoulGuard; SoulPlots only answers whether this plot permits it.
3. The shared interface is enough as it stands; its remaining packages get six requirements, none of which changes code that exists.
4. The plot at a block is found with arithmetic and one look into a table, however many plots there are.
5. All plots form one unchangeable state that is read without a lock and swapped as a whole.
6. One function says what untouched ground looks like; the generator, clearing, unlinking and backups all ask it, so they always agree.
7. Every change of the ground goes through SoulEdit's edit engine, linked in as a library; the plugin SoulEdit is never needed.
8. Nothing ever waits for a chunk within a tick: a command changes the data at once, the ground follows as a work in the background with a time budget.
9. A work is written down before it begins and can be repeated from its start at any time, so a crash never leaves half a plot.
10. Plots are stored in a file to which each change adds one line; a line is there as a whole or not at all.
11. Where SoulGuard and SoulPlots both want something of a player, the place entered last wins, and the player gets back what was there before both.
12. After a foundation and a first claimed plot, four developers work side by side, each in folders of their own.

---

## 1. Crates and modules

```mermaid
flowchart TD
    plugin["soulplots (cdylib)<br/>generator, handlers, works, contracts"]
    commands["soulplots-commands (rlib)<br/>commands, menus, texts"]
    core["soulplots-core (rlib)<br/>plots, flags, decision, blank ground, storage, import"]
    prot["soulkit-protect, soulkit-protect-server"]
    kit["soulkit, soulkit-server"]
    edit["souledit-core<br/>engine, sections, patterns, files"]
    world["souledit-world<br/>the engine on a server"]
    api["soulplots-api (rlib)<br/>what other plugins call"]
    plugin --> api
    plugin --> commands --> core
    core --> prot --> kit
    core --> edit --> kit
    plugin --> world --> edit
    plugin --> prot
```

| Crate | Responsibility | Must not |
|---|---|---|
| `soulplots-core` | Everything that can be decided without a server: grid, plots, members, flags, the answer to a question of the protection, the blank ground, what a work changes, storage, settings, import | know Soulshale, clocks or threads; `unsafe` (`forbid`) |
| `soulplots-commands` | The commands of sections 9 to 19 of the specification, who may use them on which plot, suggestions, menus as data, answers | know Soulshale; `unsafe` (`forbid`) |
| `soulplots-api` | For authors of other plugins: requests, answers and events of section 16, and the calls that send them. Its version is that of the interface, not that of SoulPlots | depend on any other crate of this repository: whoever calls SoulPlots does not build it |
| `soulplots` | Ties the plots to the shared protection, registers the generator, runs works, carries out the results of commands, answers the functions of section 16 | hold a rule that could be tested without a server |

The conventions of all plugins (`docs/CONVENTIONS.md`, part 1) hold.

| `soulplots-core` | Holds |
|---|---|
| `grid` | from a block to cell, road, wall or crossing and back **[O1]**; order of `/plot auto` **[O5]** |
| `plot` | `Plot`, ids, owners, members, joins, the rarely read rest (`More`) |
| `flag` | the list of flags, their types and values, sets of flags, the table of those other plugins describe |
| `set` | `Plots`: all plots of an area, the table of cells, plots by owner, the next free plot, changes |
| `view` | `View`: areas of all worlds with rules, plots and clusters; `Needs`: what they require from events; lists of blocks get the new tags after `/reload`, found in the background and put in as one change |
| `decide` | tiers, the decision, its reason; `Ground` and `Spot` of the shared protection for plots |
| `visit` | who may enter and stay, what holds for whom, what is said, who hears plot chat, who is pushed where |
| `rule` | one file per topic: which flag permits which shared action (`blocks`, `using`, `beings`, `machines`, `nature`, `movement`) |
| `blank` | what untouched ground looks like (6) |
| `work` | what clearing, merging, copying … change; their steps and what is written down (7) |
| `store` | the file of plots, daily copies, export and check (8) |
| `template` | areas written down to be set up again elsewhere |
| `expiry` | which plots nobody uses any more, from what the server knows of their owners |
| `settings` | settings of the server and of areas |
| `import` | data of the original, with the reader for SQLite (9) |
| `outside` | what other plugins are told: the data of the events, the values of the placeholders |

| `soulplots-commands` | Holds |
|---|---|
| `claim`, `cluster`, `member`, `find`, `ground`, `merge`, `flag`, `social`, `file`, `setup`, `admin` | one folder per section of the specification, one file per subcommand |
| `access` | the plot meant, the right to it, limits by numbered permissions |
| `ask` | asks other plugins before something happens to a plot |

| `soulplots` | Holds |
|---|---|
| `protects` | the shared protection's trait for SoulPlots, bypass permissions |
| `handler` | events only SoulPlots needs, one file per topic: `caps`, `machines` (redstone, updates of blocks, beacons), `drops`, `players`, `throwing`, `mobs` (paths, portals); `lately` remembers what was counted |
| `roads` | clean roads: one task per world, and only while a setting wants it |
| `expiry` | rounds in the background: asks for the owners in small steps, lets `core/expiry` judge, deletes what goes by itself; the list of bans |
| `needs` | which flag, area or setting wakes which handler; tells `visit` when something else holds |
| `generator` | the blank ground as Soulshale's generator |
| `works` | queue of works, locks, progress, going on after a start |
| `untouched` | chunks left out of the saves until something in them changes (7.7) |
| `visit` | players who come and go, on top of the shared `movement`: `felt` (music, border), `said` (titles, greetings, notices), `ways` (bringing out, back and home), `chat` (plot chat, blocked commands), `push` (`forcefield`) |
| `travel` | trips of commands as journeys of `soulkit_server::travel`, and what the player is told |
| `contract` | placeholders and events; the answers to `may` are in `rights` |
| `input` | commands, menus, suggestions |

**Decision: `soulplots-core` depends on `souledit-core`.** The blank ground is made of the engine's sections, and patterns use its block states. *Alternative: hide the engine behind a trait of our own.* A trait with one implementation, and every section would be translated twice.

---

## 2. What comes from the other repositories

### 2.1 Table

| From | What | State | Package |
|---|---|---|---|
| **SoulKit** `soulkit`, `soulkit-server` | commands, settings, messages, the palette of colours, files, `Kit`, `Soon`, background work | there, version 0.4.0 | |
| | an argument before the subcommand, names of two words, several players in one argument, confirming, sections with free names, writing one setting back | there: `command::Before`, `command::players::SomePlayers`, `Call::confirm`, `config::Named`, `Current::change` | **K3** |
| | data per player (8.4) | there: `PlayerData`, `soulkit::records` | **K4** |
| | `soulkit-protect`, `soulkit-protect-server` | there, moved from SoulGuard with version 0.1.17 | **P1** |
| **SoulEdit** `souledit-core` | engine, sections, block states, patterns, schematics, compressed files, expressions | there | |
| `souledit-world` | the engine on a real server | there | **E2** |

### 2.2 Which part of SoulEdit, and how

SoulPlots needs to write up to 100 million blocks without holding up ticks. SoulEdit's engine does exactly this: it reads and writes sections within a budget per tick, computes in the background, loads chunks without waiting, stays below a fixed memory bound, leaves out what is right already, and handles contents and beings without doubling items.

| Way | |
|---|---|
| **As a library, from SoulEdit's repository: chosen** | One engine, tested and measured once. A tag of SoulEdit is named like that of SoulKit. |
| Ask the plugin SoulEdit at run time | SoulPlots would need it on every server, and a table of functions between plugins is planned only after SoulEdit 1.0. |
| Move the engine to SoulKit now | It still changes daily with SoulEdit; each change would need two repositories. Possible later, as for the protection: only manifests change. |
| Write a smaller one | The hard part (budget, order, loading, contents, crash) is the same. |

**E2, in SoulEdit's repository:**

1. The parts of the plugin crate that connect the engine with a server (`tables`, `world`, `runtime`, about 1,800 lines) become a crate of their own, `souledit-world`. SoulEdit uses it like SoulPlots. Two references to `souledit-commands` go: the type `Tables` moves along, the kinds of beings stay outside.
2. From a file of the history the old content of a section can be read, without the list of undo steps around it; files can be limited by number. Both are for backups (7.5).
3. No name, permission or text of SoulEdit in the new crate.

**What SoulPlots does not take:** sessions, limits, masks, history of players, commands.

**One version of SoulKit:** SoulEdit's tag names a SoulKit commit; SoulPlots has to name the same one, or `BlockPos` exists twice and nothing compiles. Until SoulEdit's first release has a tag, `Cargo.toml` names a commit of its main branch. `scripts/lint.py` compares them and says which one to raise. If SoulPlots needs a newer SoulKit, SoulEdit gets a tag with it first.

**Two budgets.** Engine settings are per plugin: SoulEdit spends at most 8 ms of a tick, SoulPlots 10. Both shrink as soon as a tick takes longer than 40 ms, so together they stay within what a tick has, as the specification asks (23.2). Exact sharing comes with "time left in the tick", which Soulshale knows about.

### 2.3 Decisions left open by SoulKit's design (its 7.2)

- **Confirming (K3):** a body returns `Failure::Confirm` with the question, who has to agree (the sender or another player) and a **stamp**: numbers that describe what was asked, here plot, its version and price. After "yes" the body runs again from its beginning, so permission, money and limits are checked again; if it arrives at the same stamp, it goes on, otherwise the answer is "the question no longer holds". So nothing that was asked is stored twice, and a merged or sold plot cannot be cleared by an old question.
- **Consent of another player:** the body runs as the one who asked, not as the one who agrees. If either has left, the question is void.
- **Data per player (K4):** 8.4. `Soon` with `quiet` and `most` also suits SoulPlots: the assumption in section 11 of SoulKit's design holds.
- **Highest number of a permission, waiting before a teleport, progress messages** stay in SoulPlots until a second plugin needs them.

---

## 3. Plots in memory: finding and deciding

### 3.1 The state

One unchangeable `View`, read without a lock and swapped with `State` of `soulkit-protect`, as in SoulGuard:

```mermaid
flowchart LR
    h["Handler, any thread"] -- "read, no lock" --> v
    subgraph v["View"]
        w["world → its areas"]
        a["area: grid, rules, plots, owner → plots, free places, open or closed"]
    end
    c["Command, work, import"] -- "changed parts, rest shared" --> n["new View"] -- "swap" --> v
```

- **One record for a merged plot.** Members, flags, home and name belong to the whole, so they are stored once, with the list of its parts, each with its owner and its joins. The original repeats them at every part and has to keep them equal.
- **Table of cells:** for each claimed cell its id, the number of its plot, four bits for the neighbours it is joined with and four for its corners. It is divided into 1,024 parts by a hash of the id.
- **Rarely read things** (name, home, ratings, comments, flags of other plugins) lie behind one pointer (`More`), away from what a decision reads.
- **A change** copies the block of 16 plots, the one or two parts of the table it touches, and the short lists that point to them: 2.5 µs for a flag, about 45 µs for giving a plot up and claiming one (13.2). Claims are thus one after the other; two players never get the same plot.
- **Areas of worlds that are not loaded** stay in the state, only without a world.

### 3.2 Which plot is this block in?

1. World → areas. Usually one; a world with several partial areas compares their boxes.
2. Position inside the cell, by division. Two comparisons per axis say road or plot; a table would only add memory to read.
3. Plot: look up the cell. **Road:** look up the same cell and test one bit: is the plot joined across this road, or, at a crossing, are all four joined? So a former road of a merged plot costs the same single look.

`Place::{Outside, Road, Unowned, Plot(number)}` is the answer; everything else builds on it.

### 3.3 Deciding

In the order of section 4.2 of the specification:

1. Area closed or a work running here: refused, whoever asks. Only `/plot debugallowunsafe` gets past a running work.
2. Road: the area's `road.flags`. Unowned: refused.
3. Plot: is the subject owner, trusted, or added with an owner online? Members stand in one list sorted by UUID with their tier; `*` is two bits.
4. Otherwise the flag of this action. Flags with yes or no are bits; lists of blocks are sorted ranges of block states, made once when the flag is set. Two bit tests choose between the plot's own flags and the defaults of its area; so changing the defaults touches no plot.
5. Refused, and the subject is a player: ask for the bypass permission of this kind of action and place.

- **"Added, only while an owner is online"** asks the shared table of players. Joining and leaving therefore change no plot.
- **Machines and nature** compare places: same (merged) plot or not, then the flag. Nothing about a player is asked.
- **No answers are cached,** for the reason given in SoulGuard's plan (3.4).
- **`/plot auto`** starts at the remembered lowest free place in the order of **[O5]**. A claim moves it on, giving up a plot moves it back.
- **`may_area`:** the box is cut along the grid, one decision for each piece (`Protection::reach` in `decide/area.rs`). Before an answer for a tool the player's switch `worldedit` is looked up in memory, and the permission for it only if it is on.

### 3.4 Memory

A plot with three members and three flags takes 249 bytes, everything included; 100,000 of them take 24.9 MB (13.2). The record is at most 88 bytes of it. Equal sets of flags are not shared: the target is met without a table for that.

Offline players cost nothing beyond that. Text of `More` counts only for plots that have it.

---

## 4. The shared protection: is the interface enough?

**Yes. `Ground`, `Spot` and `Protects` can stay as they are; nothing that exists has to change before the move to SoulKit (P1).** Each row of sections 4 to 8 of the specification was followed through the interface.

### 4.1 How SoulPlots fills it

| | SoulPlots |
|---|---|
| `Ground` | the areas of one world in one `View` |
| `Ground::spot` | `None` if the box touches no area; otherwise the areas it touches. No search for plots yet |
| `Spot::may`, `sift` | 3.2 and 3.3 for each place; the cell of the block before is remembered, so a row of blocks costs one look |
| `sift` with an error | an explosion that begins on the road, or in a plot without `explosion` |
| `Why` | which kind of place (road, unowned, somebody's), which right or flag was missing, "work running", "closed" |
| `overrule` | the permission that belongs to action and place, never for a closed area |
| `Here` | the number of the plot, or road |
| `Subject::Place`, `from` | same plot or not |

### 4.2 What the packages still to come have to provide

Six requirements. They are cheap because none of this is written yet. They stand in SoulGuard's plan, too (its 2.6).

| | Requirement | Why | Package of SoulGuard |
|---|---|---|---|
| **R1** | **Finer actions,** table below | an action is as fine as the finer of the two plugins needs | G7 to G10 |
| **R2** | **How often a refusal is told is the plugin's choice:** a method `tells` with a default gets the `Why` of the player's last refusal and how long ago it was, and answers whether to write again. Side effects always happen. | SoulGuard: any message at most every half second. SoulPlots: the same text only after 5 seconds, another one at once **[O8]** | G6 |
| **R3** | **"Is this player online?"** answered from the shared table of players without a lock and from any thread | added players may build only while an owner is online, asked on every block | G6 |
| **R4** | **The effects shared between two plugins** (section 5): asking for and handing over the earlier value; a new base value for game modes of whole worlds | both change the game mode | G10 |
| **R5** | **Movement says how:** on foot, riding, with a teleport and its cause; `wants` gets the player, not only the place | `deny-teleport`, `untrusted-visit`; `guest-gamemode` holds for guests only | G10 |
| **R6** | **The contract takes from the plugin its priority and whether "yes" becomes "allowed" or "no opinion"** | the server stops asking at the first "allowed"; 5.1 | G12 |

**Actions that plots tell apart (R1).** What SoulGuard's own table already separates is not listed.

| Topic | Has to be an action, or visible in `What` |
|---|---|
| Blocks (G7) | stepping on a pressure plate, walking through a tripwire, setting off a sculk sensor: three, apart from buttons and levers · putting out a candle or campfire, apart from lighting it · bone meal on a crop, apart from on earth · writing on or dyeing a sign · taking the book from a lectern, apart from reading · copying a block with its contents in creative mode · emptying a bucket carries the fluid's block state |
| Things (G7) | turning what is in a frame, apart from breaking it · leash knots · interaction entities |
| Nature (G8) | crops, kelp, vines, grass, mycelium, sculk, leaves, copper, coral, farmland, concrete, ice and snow: each on its own, forming and melting apart |
| Machines (G8) | a falling block that would land over a border: the plugin says whether it breaks into an item or disappears; in SoulPlots it disappears **[O6]** |
| Beings (G9) | hurting an animal, a tamed animal, a villager, a monster, a player, an end crystal · **being hurt by an explosion**, with its centre in `from` · a projectile that changes a block · a being that breaks, places or changes a block · fishing · wind charge · cobwebs of a dying player |
| Appearing (G9) | by itself, from a spawner, an egg, a dispenser, by breeding, by a plugin: each on its own, because areas allow them separately |
| Vehicles (G9) | placing, using, breaking, and **rolling over a border with nobody in it** |
| Items, portals (G10) | picking up, dropping; making a portal, travelling through one |

- **`What` for a being** carries its class, its kind and its handle, so that `refused` can remove or stop it.
- **Source and target:** G2, the trial of Soulshale's events, records both for fluids, spreading, growth and falling blocks. SoulPlots needs `from` in every such case.
- **The table of situations** of each topic gets a row for each line above. SoulPlots runs the tables with its own rules, as SoulGuard does.

### 4.3 What stays in SoulPlots

Caps, redstone switched off where nobody is, updates of blocks (`disable-physics`), beacons, dropped blocks, `instabreak`, clean roads, music, titles, plot chat. They use the same form of handler and are put to rest with the shared ones.

- **Caps** are counted only for plots with such a flag: once from the loaded chunks when the first being wants to appear, then with each one that comes or goes, and again after 30 seconds **[A]**, because beings that walk from plot to plot were not reported cheaply when this was built (11, gap 4).
- **`disable-physics` and `redstone`** wake very frequent events. They are awake only while a loaded area uses the flag.
- **Mobs stay in their plot** by refusing paths that end in another one; asked only in worlds with areas.

---

## 5. SoulGuard and SoulPlots on one server

Normal case: a plot world with a region of SoulGuard around the spawn, or plots inside a protected ordinary world. Regions and plots may overlap in any way.

### 5.1 Permitting and refusing

- Each plugin hears each event itself and answers for itself. **One refusal is enough.** The second one sees that the event is cancelled and is silent, so the player gets one message.
- **Asked by others** (SoulEdit): Soulshale asks one provider after the other and stops at the first "allowed" or "denied". SoulGuard answers "allowed" where a region permits it. **SoulPlots therefore registers with the highest priority and only ever says "denied" or "no opinion"** (R6). SoulGuard stays below the highest. Otherwise a region over plots would open them for tools. Tried with two plugins: the highest priority is asked first, the first "allowed" or "denied" ends it, **of equal priorities the one registered last is asked first**, and a provider that panics counts as "denied" **[PL2]**.
- A work of SoulPlots (clearing, merging) changes blocks inside a region too, as in the original: it is the plot's owner or staff who asked for it.

### 5.2 Game mode, time and weather: who restores what

**The problem:** a player in survival enters a plot that sets creative, then a region inside it that sets adventure. If each plugin gives back what it found, leaving in the other order ends in creative outside. That would be a way to get items for nothing.

**Decision: the two copies of the shared `effects` talk to each other.** They do so with one event of their own, fired only when an effect begins or ends and only if somebody listens (`has_handlers`). It carries the player, the effect and, when ending, the earlier value.

| Moment | What happens |
|---|---|
| **A plugin begins** an effect | It asks: "does somebody hold this for this player?" *Nobody:* it writes down the present value as the earlier one, then sets its own. *Somebody:* it sets its own and writes down that the earlier value lies with the other. |
| **A plugin ends** its effect | It says so and hands over the earlier value. *Somebody still holds it:* that one takes the earlier value and sets its own again. *Nobody:* the plugin that ends gives the earlier value back. |
| **Both hold, one changes its value** | the change counts at once |

- **So the place entered last wins,** the other one returns when it is left, and in the end the player has what was there before both, in whichever order they are left.
- **The event is answered at once,** on the thread of the player's world; there is no moment in between.
- **After a crash** each plugin has written what it held. When the player joins, one of them gives back the earlier value, and whoever still wants something at this place begins anew. The file of the plugin that ended is deleted some seconds after handing over, so there is always at least one.
- **Time and weather** go the same way, without an earlier value: what is given back is that of the world.
- **`world.gamemode` of an area is an effect, too,** held as long as somebody is in the area (specification, 16.4). A new base mode, as planned first, would have needed a file of its own to say who had which mode before, and would last where an area ends inside a world.
- **Entering a plot and a region with one step or teleport:** either may be the last one. While both hold, one value is seen; outside, the player's own one is back in any case.
- **Flight** goes the same way as an effect of its own (`Wants::flight`), which SoulGuard has, too. It is applied after the game mode, because changing the mode changes flight, and what the player had before stands in the same file.
- **Tried** with both plugins on one server, native and as WASM (`scripts/trial_together.py`): in and out in both orders, a crash with both holding, and refusals of either.
- **With `soulguard` or `soulplots` alone** nothing of this runs.

| Alternative | Why not |
|---|---|
| Advise admins to set it in one plugin only | an exploit stays open for everybody who does not read it |
| SoulPlots always wins | a region for an arena inside a plot world would not work |
| A common file | two writers, and a file is read too slowly for a step |

### 5.3 Other meetings

| | |
|---|---|
| Denied in one, wanted in the other | one refusal: the player stays outside |
| Greeting and title of both | both are shown, as with the originals; SoulPlots' `titles` flag switches its own off |
| Flying | like the game mode (5.2) |
| Cost | the second plugin adds its own search per event (T3); in a world only one protects, the other ends after one look at the world |
| Same command names | none |

---

## 6. The blank ground: generating, clearing, unlinking

**`blank` answers one question: which block belongs here if nobody has built?** The generator fills chunks with it, clearing and unlinking write it, backups leave out what equals it, the import compares old chunks with it.

| Part | How |
|---|---|
| **Along the ground** | a small table per axis for one cell: road, wall, plot. A row of 16 blocks is one to four runs |
| **Upwards** | layers: bedrock, filling, floor, air; the wall with its own heights. Sections in which every layer is the same block are one value |
| **Mixtures** (`stone:50,…`) | chosen by a hash of area and position, so the same chunk always comes out the same |
| **Road schematics** | `sideroad` and `intersection`, loaded once per area, turned once for the north side **[O14]**, laid over the road's columns. Contents and beings in a list by position |
| **`plot.schem`** | the same for the plot |
| **Merged plots** | the works give the joined cells; their former road counts as plot |

- **Two ways to ask, one answer:** `Blank::fill` gives sections of the engine, `Blank::write` a whole new chunk as an array; a test compares both on random settings. `Blank::fill_as` gives chosen columns the ground of plot, wall or road, for joined plots.
- **Mixtures:** each setting has its own seed, made from the area's name, so a change to one setting moves no other's blocks. The area's name must therefore stay.
- **The generator** registers one name, `soulplots`; the id behind it is the area, which has the name of its world. Without an id the world's name counts, and without such an area the defaults. Soulshale calls it on many threads with an empty chunk as an array. It reads the present blank ground of the area without a lock; nothing is allocated per chunk, except one buffer per call for mixtures.
- **Biomes** are written together with the blocks in the terrain step. Until beta.40 Soulshale forgot those of its step for biomes if the terrain came from a plugin as well (gap 11).
- **Contents of road schematics** (signs, chests, item frames) are written in the event that reports the chunk as loaded and newly generated (`CHUNK_LOAD` with `generated`), **inside the handler**. That costs nothing measurable, works for pregenerated chunks too, and can be switched on and off while the world runs **[PL2]**. The handler is armed only while a loaded area has such schematics, and leaves at once if the chunk has none.
  - *Not in a task started from the handler:* a pregenerated chunk may be unloaded again by then; in the trial 50 of 121 stayed empty.
  - *Not in Soulshale's populate step:* it makes every chunk of the world four to five times as expensive, also those without contents, and is fixed when the world is loaded.
  - *Block by block:* until beta.40 the server refused to write whole sections in this event (gap 12). The blocks with data are few.
  - Beings get ids computed from the area and their place, so that a chunk generated once more after a crash has the same ones. A tag, `soulplots_design`, tells them from what players put there.
  - The generator leaves out blocks that need data (chests, signs), and the handler sets block and data together: until beta.40 such a block written by the generator alone never got its data (gap 9).
- **Claims are not known to the generator.** The claimed wall top and the sign are written as a small work after the chunk exists. A question to the plots per generated chunk is thus not needed.
- **Worlds made at run time** stay on disk but are not loaded at the next start: Soulshale lists them nowhere. SoulPlots therefore loads the worlds of `worlds.toml` that are not loaded yet in `enable`, each time, and makes those that do not exist. They are ready in the first global phase after the start; the generator's name in the world's own file wins over the one given **[PL2]**. A player who left in a world that is not loaded comes back in the main world at the same coordinates, so a world that cannot be loaded is reported loudly.
- **An area whose shape cannot be read** gives no generator, and Soulshale does not start the world. So no wrong chunk is ever written. The same holds for an unknown key in its section, which may be a misspelt one, and for heights the world does not have.
- **What shapes the ground cannot change** while the world is loaded, except road schematics, which `createroadschematic` replaces at once.
- **Bound:** schematics are kept packed; one that takes more than 64 MB is refused with a message.
- **Heights, block entities and biomes** come from the same function, so `clear` also gives back the area's biome.

- **Partial areas** need no generator: their ground is a work like clearing, with the same columns (7). It writes only between the ends of the area; the rest of a chunk on the edge is left alone, biomes included. While it runs, all plots of the area are locked.
- **Single plots** are areas of one cell, whose sides can differ and which has no road, so `cells` answers for them like for all others. A work of its own (`note`) reads their ground into `originals/<area>.ground`, in the format of backups. `clear`, `delete`, `move` and `regen` lay that file instead of `blank`. While `is_unsure` holds for the area, because the file is missing or about other blocks, none of them begins. That is looked at off the tick, after a start and after each `reload`.
- **An area that is added while the server runs** is written into `worlds.toml` first, together with everything that shapes its ground, then put into the state. For a world of its own the command waits in the background until Soulshale has loaded it, at most 30 seconds.

**Landscapes:** the terrains `ore`, `road` and `all`, and augmented worlds, have a second source for their columns, the generator of the world.

```mermaid
flowchart LR
  subgraph New chunks
    G[Generator of the server] --> P[Populator: Blank::settle] --> L[ChunkLoad: settle once more]
  end
  subgraph Works
    A[Area apart from the world, 16 x 16 chunks] --> C[Clipboard, 64 MB, then a file] --> B[Ground::lay per section]
  end
```

- **New chunks of augmented worlds** get their roads in a populator after the last step of the generator. Soulshale asks once for each world, before its first chunk, whether it is wanted there, so other worlds are not slowed down. `Blank::settle` lays what the settings say and leaves what belongs to the landscape. Doing it twice changes nothing more.
- **Once more when the chunk is loaded:** the features of chunks beside it come later and reach over the edge, such as the leaves of a tree over a road. The handler for `CHUNK_LOAD` compares and sets only what is wrong, without dropping what was in chests.
- **Works ask before they write** (`work/natural.rs`). A job says which columns of which chunks it needs, in squares of 16 × 16 chunks, or of 4 × 4 if it is small. Before the blocks of a square change, SoulEdit's engine generates it on threads of its own in an area apart from the world (`souledit_world::Generator`, the same as for its command to regenerate) into a clipboard, which goes to a file in `temp/ground` once all of them take more than 64 MB. Then `Ground::lay` answers for each section like `Blank`. If generating fails, nothing of the square changes, and the work is tried again.
- **Without our own roads:** the server calls our populator for such an area as well and does not tell what it is for. The area is therefore generated on a thread that carries a mark, and the populator does nothing there.
- **After a crash** the work begins again with the chunks that are not done. The generator makes the same ground each time, but for about 0.1 % of the blocks at the edges of a square (up to 3 % in dense forest), where features depend on the order of the chunks.
- **What the generator leaves for later,** such as springs that have to flow, is updated once the ground is back (`Updates::Unsettled`). A plant or a dripstone that cannot stay there breaks and drops its item, since `update_blocks` cannot do it without. It is rare, no event of it reaches us, and the server then says once that the plugin was called again while in a call.
- **`trim`** works for augmented worlds as well, `auto-trim` leaves them alone: a chunk that is made again beside one that stayed can have half a tree at its edge.
- **The analysis of plots** still compares with the ground of the settings. A landscape therefore counts as work, and `threshold` spares such plots rather than deleting one too many. The question before `unlink` names no number of blocks there: the landscape would have to be generated first.

---

## 7. Changing the ground: works

### 7.1 A command never waits

```mermaid
sequenceDiagram
    participant P as Player
    participant T as Tick
    participant S as Storage
    participant B as Background
    P->>T: /plot clear, /plot confirm
    T->>T: check, lock the plot, put the work into the state
    T-->>P: "clearing …"
    T->>S: one line: change of the data and the work
    S-->>B: written
    loop per chunk, within the budget
        B->>B: compute blank ground, leave out what is right already
        B->>T: ready sections
        T->>T: write, at most 10 ms per tick
    end
    T->>S: one line: work done, lock gone
    T-->>P: "cleared"
```

**The rule: no call that loads or generates a chunk is ever made from a tick.** A check in the repository refuses `load_chunk` and the flag `LOAD`. Where a chunk is needed:

| Who needs it | How |
|---|---|
| wall top and sign after claiming | a small work; the claim holds before the chunk exists |
| home, visit, middle: is the place safe, where is the highest block | the chunk is requested, the player is teleported when it is there; meanwhile the player stays where they are |
| works | the engine requests 64 chunks ahead and writes what it has |
| import: comparing old chunks | requested one by one in the background |

The original waits there and was seen to hold up its server for over 30 seconds (specification, 26.2).

### 7.2 Why a work can be repeated

A work is written down as an order ("clear plot 12"), not as a list of what is done. It ends in the same result however often it starts, because each step computes the final content of a block and never from what an earlier step has left. After a crash it starts again; what is right already is read and not written, which costs 2 ns instead of 56 ns per block **[M]**.

| Work | Steps | What makes it repeatable |
|---|---|---|
| **Clear, delete** | write blank ground; remove beings | the result does not depend on what is there |
| **Set a component, biome** | write the pattern | mixtures are chosen by position |
| **Merge** | write the former road as plot, close the outer wall | |
| **Unlink** | write road and walls | |
| **Wall top and sign** | write a few blocks | |
| **Paste a schematic** | write from the file | the file is copied beside the work first |
| **Backup before a work, or by itself** | **save** what differs from the blank ground; then the work itself | as below: the backup is complete before the first block changes |
| **Restore a backup** | write blank ground with the backup laid over it | the backup is linked into the folder of the work first, so that it stays even if a newer one takes its place |
| **Make roads anew** | one work per region file, for roads only; it begins when no work on plots touches the region, so that both never write the same chunk | each finished one is crossed off like any work. The next begins only while fewer than 32,768 chunks wait to be saved, so the list stays small |
| **Copy** | **save** the source to a file; write the goal from the file | the file is complete before the first block changes |
| **Move** | save; empty the source and write the goal side by side | the same |
| **Condense an area** | none of its own: it stands in the list and begins the next moves, four at a time, as soon as others have arrived | what moves next is worked out from the plots as they are. Plots joined just now wait until their road is on the disk: a crash would bring it back, and it is only made again where they lie |
| **Trim a world** | none for removing chunks: a thread of its own goes through the regions (`works/trim`). It locks the free plots of a region in memory, waits until `plots.log` is on the disk, and has the server remove the chunks no claimed plot and no work needs. `regenerate` then adds one work per region, `unowned`, that makes the free ground anew | the server settles the region it was at when the world is loaded; the trim ends, and the work of a region goes on |
| **Swap** | save both; write both side by side | the same |

- **Between saving and writing** stands one line in the storage: `prepared`. Before it, a crash has changed nothing and saving starts over. After it, the files are the truth and are written again. They are deleted when the end of the work is on the disk; what a crash leaves of works nobody knows any more goes at the next start.
- **Beings** get new unique ids wherever they arrive, also when their plot moves: computed from a number kept with the work and the old id, so that a repeated work makes the same ones and replaces them instead of doubling them. With their old ids a moved being could come back after a crash from a chunk that was not saved, and the server would then throw away one of the two, perhaps the right one. The old ones are removed by their ids, riders included, also up to 16 blocks beside the plot, in case one has gone since it was saved.
- **Files** are those of SoulEdit's history: packed, with names instead of numbers, a checksum per piece. One is written while the world is read, piece by piece, and read again chunk by chunk.
- **If saving fails** three times, a work that has not changed anything yet is given up and the player is told (`clear`, `set`, making and restoring backups). Where the plots have changed hands already (`delete`, `unlink`, `copy`, `move`, `swap`), they stay locked and it is tried again.
- **Trying again** never ends: after 5 seconds, then twice as long each time, at most 10 minutes (`works/runner`). An attempt that fails is one line in the log, and a waiting one costs a task of the scheduler and nothing per tick. `/plot reload` begins all of them at once, since what made them fail is mended by then, and `/plot debug` names them. It is safe for the same reason as going on after a crash: each attempt starts from the order and the files. While a work waits, others on its plots wait behind it; making roads anew goes on elsewhere, and neither runs while the other touches its chunks.
- **Until the chunks are on the disk** a finished work stays written down, with the chunks it has changed (`works/landing`). Its plots are free meanwhile. The next round takes a mark of the moment in the world (`save_mark`), and every two seconds the server is asked with `chunks_on_disk_since` which chunks are on the disk as they were then or later. With the last yes the work is crossed off. While nothing waits, nobody asks.
- **Each chunk says itself which works are done in it** (`works/marks`). Once the ground is done and before the plots are free, each changed chunk gets the mark of the work, a random number that stands in `plots.log` too, as data of the plugin in the chunk (`soulplots:works`). The server saves that with the blocks, in one piece. So after a crash a noted work asks its chunks first: one with the mark is on the disk with the new ground and with whatever was built since, and is left alone. One without it has the old ground and nothing newer, and is done again. This is why a deleted plot can be claimed at once: neither do old buildings come back, nor does anybody lose what was saved. The last 8 marks stay in a chunk, and older ones as long as their works are noted.
  - **What others have changed just before counts as well:** if somebody clears a plot by hand and deletes it, the work finds the ground right and writes nothing, but the old buildings are still on the disk. So the server is asked about all chunks of the plots (`chunks_on_disk`), and those that are not there get the mark too.
  - **One moment stays open:** the owner builds in a plot that was just cleared, the server commits, and crashes before our line that the ground is done is written, within milliseconds. Then that chunk is cleared once more. A new owner cannot be hit: the line with the claim comes after it.
  - **The mark alone is not enough while the server runs on:** after `/wasm reload soulplots` the chunks have it in memory and perhaps not on the disk. So each one with the mark is asked with `chunks_on_disk` as well, and the work stays noted until the last of them is there, with its plots free.
  - **A stop of the server leaves no work that is done** (`Works::stop`), so that nothing is cleared again in a world that is put in place of another meanwhile. The server saves its worlds right after the plugins. They cannot do it themselves: `save_now` answers `WrongOwner` in `disable`.
  - **If only the plugin stops, its works stay noted.** That happens to the WASM build alone, as the native one makes the ground of worlds and so stays on as long as the server runs. The end of the layer it runs in tells it that the server stops too, for the layer stays on as well.
  - **Making roads anew leaves no marks:** it takes nothing from anybody if it is repeated, and it goes through more chunks than everything else.
  - **Free ground made anew** (`unowned`) notes which plots had an owner when it began. Whoever claims one of the others before it is on the disk gets the new ground after a crash as well.
- **Copy, move and swap wait for the disk** (`works/landing`), because their files can be all that is left of a plot. When the ground is done, the plots stay locked, the work stays written down as one that goes on, and its files stay. The next round takes a mark in each of its worlds (`save_mark`), and every two seconds the server is asked with `chunks_on_disk_since` whether blocks, contents and beings of all changed chunks are on the disk as they were at that mark or later: up to 1,024 chunks in a call, one call per tick. With the last yes the work is over: only then are the plots free, its files go, the player reads that the plot is moved, and `soulplots:ground` and `soulplots:done` are told. While nothing waits, nobody asks.
  - **Locked, because after a crash the whole work is done once more:** what somebody had built since would be written over, and items doubled.
  - **What has come by itself stays** when a work is done once more: an animal from the road, an item thrown over the wall. That the ground was done once stands in the work (`landed`), and then only what the work has brought is replaced, wherever it has gone meanwhile, and beings of untouched ground, which the crash can have brought back.
  - **One yes for each chunk is enough.** A commit of Soulshale takes the changes of all chunks since the last one, and a crash leaves all of it or nothing (its `journal-cut.md`). So a being that walks from a chunk without a yes to one that had it is in exactly one of them. If all had to say yes at the same moment, a plot with many animals would hardly ever open.
  - **How long:** the server commits every 30 seconds (`storage.commit-interval`). After `/save-off`, or while the disk is full, there is no yes, and the plots stay closed. The console says so after `queue.disk-warning` seconds (120), and again each time that has doubled.
  - **What never comes to rest** lands as well: a chunk with a dropped item or with a clock of the neighbour is on the disk as it was after the mark, although it has changed since.
  - **When the plugin ends or the world is unloaded** first, the work begins once more when it is back, from its files. Nobody can say then whether the server still got to saving, for example when it is killed while it stops.
- **What has come is also kept and compared** (`works/arrivals`, `work/arrival`): the file with the ground of a copy, move, swap or restored backup becomes a backup of the reason `arrived` when the work is over, by a hard link, so it costs no writing. The seed of the new ids is in its name. The file `arrived-since` is written before the first one and goes when the plugin ends in order. If it is there at a start, the ground that came since is compared with the plots, the newest first, one at a time and behind all other works: beings by their ids, up to 16 blocks beside the plot, and chunks in which nothing but untouched ground is although something came. What is missing is told on the console, not brought back: nobody can tell it from what was taken away since. It is a second safeguard, against a power cut without `sync-chunk-writes` for example.
- **Several works on one plot after a crash:** if a finished one was not saved yet when the next one began, both stand there after the start. They go on in their order, and the plot stays locked from the first to the last.
- **When the plugin ends or a world is unloaded,** the server saves the worlds after that, and nobody hears whether it got to it. So finished works stay written down, and the chunks say at the next start, or when the world is back, that they are done. Only works on roads are forgotten then. Unfinished ones go on.
- **Daily copies hold no works and no ends of orders:** whoever goes back to one would have the ground of that day changed again.
- **Data and ground:** the change of the data (owner gone, plots joined) stands in the same line as the work. From this moment the data are right and the ground follows. A deleted plot is therefore free at once, but locked until it is cleared.

### 7.3 Locks, and why no item is doubled or lost

While a work runs, the plots it touches are locked in the state. Every question of the protection is refused there for players, machines and nature, also for the owner and for admins.

| Danger | What prevents it |
|---|---|
| A hopper moves an item from a chest that is not saved yet into one that is | hoppers, droppers, crafters and pistons are refused in a locked plot |
| A player has a chest open while the plot is saved or cleared | open containers of the plot are closed before the work begins; opening is refused |
| Somebody picks up an item that is already in the file | picking up and dropping are refused |
| A chest minecart drops what it holds when it is removed | the engine empties it first |
| Two places at once, perhaps in two worlds | both are locked from the first line on; if the world of one is unloaded, the work begins again when both are there |
| The goal of a copy is claimed meanwhile | it belongs to the player from the first line on |
| Another plugin or a command writes there | the engine compares before each write; what others change on purpose is not our matter |

- Grass that dies below what is about to be cleared is the one change nobody refuses: the shared protection does not ask about it, and the engine writes only what differed when it read. It grows back within minutes.
- Players stay in the plot. Whoever stands in blocks afterwards is lifted to the next safe height; `teleport.on-clear` brings them out beforehand.
- `copy` copies the contents of chests, as the original does. That doubles items on purpose; the permission is the admin's decision.
- A test counts all items of both plots before and after each work, also when it is cut off after every step.

### 7.4 Tick time and memory

- **Budget:** at most 10 ms per tick and world, less when ticks are slow. In this time about 170,000 blocks are written **[M]**.
- **Small works first:** wall tops, signs and works up to 32,768 blocks go before large ones. At most four large and 16 small works run side by side, the others wait. Works on plots that touch each other go one after another. A purge of 500 plots is a queue, not 500 works at once.
- **Memory:** one pool of 64 MiB for all works together, however large the plots are. Files on disk hold what copying and swapping need; only the beings of a plot are in memory all at once while it is laid.
- **Untouched parts cost almost nothing:** a section that is one block in both, blank ground and world, is one comparison.
- **Expiry and roads** run only while nothing else waits.

| Example **[A]** | Changed blocks | Time |
|---|---|---|
| Clear 42 × 42, fully built | 0.7 million | 40 ms of work, 5 ticks |
| Clear 512 × 512, built up to half its height | 50 million | 2.8 s of work without, 4.8 s with changing light: 14 to 26 s |
| Merge two plots of 42 × 42 | 0.1 million at most | 1 to 2 ticks |
| Swap two of 42 × 42, half built | 2 × 0.35 million | below 1 s with saving |

### 7.5 Backups

A backup is a file of the engine's history: the old content of every block that differs from the blank ground.

- **It is made by an edit of its own that only reads,** before `clear`, `delete`, `unlink`, `setowner none` and `set` as well as for `/plot backup save`. Handing over what the clearing replaces anyway would save this second reading, about a fifth of the time, but then a crash in the middle would leave half a backup and half a plot. If the disk is full, the work stops before the first change and says so.
- **Where:** `backups/<area>/<X>_<Z>/`, never in the world. Everything known about one stands in its name: when, for what, by whom, the shape, and when its plot was given up. So the list needs no index that could be wrong, and no file is opened for it.
- **How many:** `backup-limit` for each plot, `most-days` for their age (0: never). Those of a plot that was given up stay `keep-deleted-hours` for admins and do not count. It is tidied with each new backup, and once an hour while works run.
- **`move` and `swap`** take the backups out of the folder of the plot while they prepare, and give them to the goal when the ground is done.
- **Bringing back** writes the blank ground with this difference laid over it. The untouched plot is an empty file.
- Merged plots are one file with their shape. It fits as long as the shape is the same.
- If the blank ground of the area has changed since, untouched parts follow the new one.

### 7.6 Money

Checked first, then written down, then taken, then the plot changes. If the plot cannot change, the money goes back. The payments are those of SoulKit's `Till` ([SoulKit, 6.1](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#61-prices)): each has a number, and an economy that takes numbers makes each at most once.

- **One place claims:** `claim/allowed.rs` in `soulplots-commands`. `obtain` checks limit, grants and money, takes the grants, has `pay.rs` take the money, and changes the plots; whatever fails gives back the rest. `insert` puts a new plot into the state. `claim`, `auto`, `buy` and `setowner` go through it, so whoever adds a way to get plots adds it there.
- **Only what costs something leaves the tick:** a payment waits for the disk, so the command goes on in the background and checks again there. What is free answers at once.
- **The number stands with the plots.** `pay::paid` and `pay::reward` give the change a sender whose `Seen::paying` has the numbers, and `Seen::change` puts them into the same `View` as the plots. So they are in the same line of `plots.log` (`payments`), and that line is there as a whole or not at all.
- **Paying** (claim, merge, buy, components, claims of other plugins and agents): `Till::pay` takes the money, the plots change, and once that is on the disk `done` ends the payment and the number goes. If the change fails, `back`.
- **Getting money** (deleting a plot): `Till::begin` only writes it down. The plots change, `Server::save` writes them at once, and `done` pays. So nobody has the money and, after a crash, the plot as well. If the disk cannot be written, the player reads that the money comes once it can.
- **At the start,** two ticks after `enable`, because the economy may start later, `bank::Till::decide` goes through the payments that were open: `done` if the number stands with the plots, else `back`. While `plots.log` cannot be read nothing is decided; `/plot reload` does it once the file is mended.
- **A number nobody asks about any more** stays for 31 days, because the payment may wait for an economy that is away. That is a few bytes.
- **The list of version 0.1** (`payments.log` without numbers) is taken away at the first start; what was open in it goes to `payments-open.log`, and the console names it (`money/before`).
- **Prices** are finished values in the rules of an area: a number, or an expression SoulEdit's core has read. An area without economy has none, and no command asks for the economy then.

**What cannot be promised:** an economy without numbers. SoulKit then compares balances, and names on the console what nobody can tell. Money such a plugin had taken or given, but not saved itself, is as before the crash.

### 7.7 Chunks that are not saved

`chunk-processor.auto-trim`, module `untouched`. In `CHUNK_LOAD` a chunk that has just been made and that `trim` would remove (`View::is_spare`, the same rule) is handed to the server with `save_chunk_from_first_change`: it is left out of the saves until anything in it changes, and from then on it is saved as always, whole and in the same save as the change. So nobody has to look for changes.

- **At the lowest priority,** since the server refuses chunks in which anything has changed since they were made. Chunks that get contents or beings of schematics are not asked about: these are changes.
- **What the server cannot know:** somebody claims a plot over a chunk nobody has changed. The generator would make it again, but perhaps with other settings. So the loaded chunks that are left out are noted, and with each new state of the plots those somebody needs are saved for good (`set_chunk_persistent`).
- **The unload is not the end:** after `CHUNK_UNLOAD` the server can keep the chunk after all because somebody needs it again. So a chunk is forgotten a second later, if it is gone then.
- **Chunks loaded with their world,** forced ones for example, come before anybody knows its plots, so they are saved. A chunk the game loads in the middle of an action, as for `/forceload`, is left out like any other, and what is changed in it in the same tick is saved (since Soulshale `fc77ad86d`).
- **Unfinished chunks** at the edge of what a player has seen are not saved either, with or without the setting: the generator is registered with `standalone_chunks`. That is allowed because each step writes only the blocks and biomes of its own chunk, and always the same ones for the same settings (`Ground::step`), without structures, decorations or a populator.
- **Without the setting** no handler is registered.

---

## 8. Storage, settings, data per player

### 8.1 Files

```
plugins/soulplots/
  config.toml                    settings of the server
  worlds.toml                    areas: what the original has in worlds.yml
  components.toml                presets for /plot components
  lang/<locale>.json             changed texts
  plots.log                      all plots
  copies/plots-<date>.log        daily copies, seven by default
  copies/plots-<date>-<time>.log copies made by /plot database backup, which stay
  exports/plots-<date>-<time>.json what /plot database export has written
  works/<number>/                ground of running works, until their end is on the disk
  backups/<area>/<X>_<Z>/        backups of plots
  templates/<area>/              settings and schematics of an area, to set it up again
  schematics/                    as in the original, GEN_ROAD_SCHEMATIC included
  players/<uuid>.json            switches, grants, comments read (8.4)
  payments.log                   payments that are not over (7.6)
  payments-open.log              those that were under way when the server crashed
  modes/<uuid>.toml              only while a plot has changed game mode or flight
```

### 8.2 `plots.log`

```text
5f0c1a2b {"plots":{"plotworld;1;1":{"owner":"…","claimed":1766540000000,"flags":{"pvp":"true"}},"plotworld;2;1":null}}
```

- **One line for all changes of a moment:** a checksum and the new content of everything they touch, as JSON; `null` takes away. The last line that names a plot counts. A merge, a sale and a swap change several plots in **one** line: all of it is there or nothing. Besides `plots` there are the kinds `format` (the version), `areas` (size, road and limits) and `clusters` (`<area>;<name>` with owner, corners, helpers and invited players), `identities` (the world of an area, below), `works` (7.2) and `orders`, how works of other plugins have ended (16.5).
- **Nobody says what has changed.** The storage keeps the state it has written last and compares it with the present one. Both share what is the same, so that this is quick, and nothing can be forgotten.
- **Written in the background** half a second after the first change, then flushed. No tick waits. After a crash at most this moment is missing. If the disk is full or fails, the console says so and it is tried again; nothing is lost meanwhile.
- **Reading:** a torn last line, which nobody was told is saved, is cut off, kept in `plots.log.torn` and named on the console. **Anything else that is wrong closes all areas**, not only those that stand in the damaged line: a line that cannot be read may be about any plot, and what players do meanwhile would be lost when an admin puts the mended file back. The file is not touched, the console names each line with its reason and the newest whole copy, and `/plot reload` reads the mended file without a restart. If the file is gone while there are copies, that counts as damage, too.
- **By hand:** a line without a checksum is accepted. Whoever changes a line deletes the checksum in front. A file that somebody changes while the server runs is kept as `plots.log.changed-1`; the plots in memory count.
- **Another world under the same name** (`store/belongs.rs`): the kind `identities` holds the UUID of the world for each area. `View::identify` compares it when a world is loaded. If it is another one, the area keeps its plots and notes the new identity, with ` told` behind it as soon as the console has said so, which a real exchange takes away again. With `new_world_starts_empty` it closes the area; `Store::exchange` then gives everything they have the name `<area>@<time>-<uuid>`, brings back what this world had, and opens them. All of that is one line, so after a crash it has happened or not. What is put aside is an area that is not in `worlds.toml`, which every version keeps. Only the folders with backups and the file of a single plot are renamed beside it: before the line on the way out, after it on the way back. `Store::tidy_exchanged` gives a folder whose name the file does not know back to its area. A world that is deleted on purpose is another matter: once SoulWorlds says so (its package SW18), its plots are to be put aside whatever the setting says. Only `View::identify` asks for the setting, not the exchange itself. At the start this happens before the first tick, for worlds that come later in the background.
- **What SoulWorlds does with worlds** (`plugin/followed.rs`): the event `soulworlds:world-fields` tells it, and a queue in the background follows it in this order. `Store::part` puts aside what is still that of the world that has gone: the identity of the area, or the one behind ` was `, which a world leaves there that has kept the plots by the name. That matters because the next world may be open some ticks before the event comes. Without a next world the identity is `gone`, and `Grounds::load_worlds` leaves such an area alone. `Store::bring_back` gives an area what was put aside for another name, `View::copy` a clone the same plots; areas that are missing get their section first. All of it does nothing if it is so already, because SoulWorlds may tell something twice after a crash: `news.wait` and `news.done` keep its work open until the files are written. `soulworlds:ask-fields` is answered from the `View` alone. The records are SoulPlots' own, by the names of the events: a shared crate would tie the releases of both plugins together.
- **Flags of other plugins** stand among the others in `flags`, as the text that was set. A work that another plugin has ordered has `id` and `plugin` in its line. Versions without these skip them.
- **What is not known stays:** fields, flags and kinds of a later version, plots of areas that are no longer in `worlds.toml`, and those outside the limits of their area.
- **Tidying up:** when more than half of the entries are out of date, the present state is written into a new file piece by piece and swapped; changes meanwhile stand in both.
- **Daily copies** are such files with the state before the first change of the day, by the server's time zone. The setting `storage.daily-copies` says how many are kept.
- **Size:** 277 bytes per plot with three members and three flags, 100,000 plots 28 MB **[M]**.
- **The path of a change:** `Areas::change` in the plugin is the only place that changes plots. The new state counts at once, the handlers follow, and the store is asked to save. Plots of a closed area cannot be changed; the store itself refuses that.
- `/plot database check` reads the file and compares it with the state in memory; `export` writes one readable file, `backup` a copy that is never tidied up.

| Alternative | Why not |
|---|---|
| SQLite | C code with `unsafe` at the border, a second compiler for WASM; we need no queries, because all plots are in memory |
| `redb`, a storage in pure Rust | works, but nobody can look into the file or repair a line, and we would use a small part of it |
| One file per plot | 100,000 files; a change of two plots is no longer one step |
| Rewriting everything on each change, as SoulGuard does | right for regions edited by hand; here thousands of players change something all day |

### 8.3 Settings

***Proposal:* our own files are TOML, with the names and the nesting of the original.** `plot.size` stays `plot.size`.

- SoulKit reads TOML with checks, comments, and the line of each mistake, and SoulEdit and SoulGuard use the same. `/plot setup` and `/plot area` have to write single values into a file that people edit by hand, without losing their comments. For TOML there are tested tools for that; for YAML there are none we could rely on.
- **Guides on the web show `worlds.yml`.** Whoever has such a file puts it into the folder and types `/plot import areas <file>`: only its areas are taken over.
- *If the answer is YAML for `worlds`:* K3 and PL5 get a second reader and a writer that keeps comments, both for that one file, and a wrong indentation can change what an area means without being an error.

An area is a section with a free name, `[worlds.plotworld]`. `/plot reload` reads all files first and changes nothing if one has a mistake. Then the rules of an area count at once; values that shape the ground are compared and, if changed, named and ignored until the next start, as are new and removed areas.

**A mistake closes the area it is in,** and one in `[area-defaults]` those that take the value from there. If it concerns the ground, or a key nobody knows and that may be a mistyped one of the ground, the world is not even loaded. A flag nobody knows closes nothing: it is kept and named on the console, because its plugin may come later.

**What an operator might want different is a setting,** with the original's value as default. Everything in this plan that is a number or a choice and not a matter of correctness belongs there, too:

| Where | What | Who changes it |
|---|---|---|
| `config.toml`: server | everything of section 20.2 of the specification; besides, with our defaults: budget per tick and slow-tick limit, workers, memory for works, works at the same time, size of schematics, daily copies kept, hours deleted plots can be brought back, seconds until a refusal is repeated, seconds between two counts for caps and two looks at the roads, comments per box, name and colours | admin, `/plot reload` |
| `config.toml`, `[area-defaults]` | the same keys as an area; hold for every area that does not say otherwise | admin |
| `worlds.toml`: area | ground, rules, flags for its plots and roads, prices, home | admin, `/plot setup`, `/plot area` |
| Permissions: group or player | limits by number (`soulplots.plot.5`), flags and their values, components, everything that is allowed at all. As in the original there is no second list of groups in our files | permission plugin |
| Flags: plot | what an owner may decide | owner |
| `lang/`: texts | every text, in every language, with its own colours if wanted | admin |

- **Setting up an area writes all values that shape its ground into the area,** also those equal to the defaults; for a section written by hand this happens at the next start, and for a world that names the generator without having a section, when it is made. A default changed later therefore never changes the ground of a world that exists.
- **Switching off:** ratings, comments, plot chat, menus, backups, downloads, expiry, economy, titles, border and each group of nature flags can be switched off. Its commands then are not offered, its handlers rest.
- **One place per setting:** an entry of `settings!` with comment, name, type, bounds and default. From it come the typed field, the line in the written file, the check with file, line and key, the reference, and the import if the original has the same name. An entry in the area's section is at the same time one in `[area-defaults]`.
- **No cost on hot paths:** settings are worked into the state when they are read. An area's rules are finished values; a decision reads a field, never a table of settings. What is switched off is not awake. T1 to T5 hold with every setting, and the benchmark runs with defaults and with all flags in use.
- **Not a setting:** what protects data or items (locks during works, closing on damaged files, the order of writing), and the number of parts and blocks inside our tables.

**Colours** are those of all our plugins (specification, 2.7). Messages name a tone (text, value, title, something to click, command, error), never a colour. The look, its settings and the name in front come from SoulKit; SoulPlots only adds the colours of its signs. An admin changes a colour once for all messages, or a single text with its own markup.

### 8.4 Data per player (K4, in SoulKit)

SoulKit's design left open whether this becomes a part of the library. **Yes, with SoulPlots as its first user and SoulEdit's tested file code as its base:**

- a module `records` in `soulkit`: one small file per player, with a structure the plugin defines; unknown fields are kept, damaged files put aside;
- a module `players` in `soulkit-server`: loaded in the background when somebody joins, saved with `Soon`, written before it is dropped;
- **players who are offline:** `change(uuid, …)` reads, changes and writes in the background, one after the other per player. `/plot grant add` needs it.

SoulPlots keeps in it: the switches of `/plot toggle`, grants, and up to when the comments of which plot were read. Only what differs from the default is written. Limits and rights are not stored.

**Not in it:** the earlier game mode. It must be on disk *before* the mode changes, and it exists only while it is needed. That stays with `effects` of the shared protection.

---

## 9. Import from PlotSquared

```mermaid
flowchart LR
    y["worlds.yml, settings.yml,<br/>components.yml"] --> p["Plan in memory"]
    d["storage.db"] --> r["own reader"] --> p
    s["schematics"] --> p
    p --> l["list for the admin"]
    p -- "without -n" --> w["folder import/,<br/>complete with the file ready"]
    w -- "next start" --> n["one new state, our files"]
    n --> c["compare old chunks<br/>with the blank ground"]
```

- **Reading `storage.db`:** a small reader of our own for SQLite's published file format: only whole tables, only reading, with bounds on every length. *Alternative: the usual library.* It brings C code into the plugin for a command that runs once. If beside the file lies a journal of an unfinished write, the import refuses and says how to end it with the original.
- **The two swapped tables [O15]:** `plot_helpers` holds the **trusted**, `plot_trusted` the **added** players. This stands in one place in the code, in the table that names all columns, and a test with a file written by the original (made on our test server) checks a player of each kind. The list of `-n` shows for the first plots who gets which tier, so an admin sees it before anything is written.
- **Plots of the server [O15]:** with the flag `server-plot` the owner becomes the server. The record keeps the former owner as a note only `/plot info` for admins shows; as long as the flag is on, it counts for nothing. **No rights, no place in the limit, not found by `/plot home`.** `/plot setowner` gives the plot to somebody again.
- **Merged plots:** joins known to one side only count if the other plot exists and has the same owner, or if they form one whole with it; everything else is listed. Members and flags are taken from the base plot; differences at other parts are listed.
- **Members in two lists:** denied beats added, trusted beats added; denied and trusted together counts as denied and is listed.
- **Comments** keep the sender's name as text, because the original stores no UUID.
- **Everything waits in a folder of its own for the next start** (`core/import/staged`): settings and areas in files like ours, the plots in a `plots.log` a second store writes, and the file `ready` last. The start puts settings, areas and schematics into their places before anybody reads them, and the plots into the state in one change. When that is on the disk, players' data follow, and the folder goes last. Every step does nothing where it was done before, so a start that is killed is made up for by the next one. The old folder is only read.
- **Is the grid the same?** `Likeness` in `core/work` compares up to 64 saved chunks per area with the blank ground at roads and walls, each as it comes and without making chunks. `unchecked-areas.txt` names the areas this has not happened for; each has `Area::is_unsure`, and no work that restores ground begins there (`WorkError::Unsure`).
- **The world's generator** is still the old one. Three cases **[PL2]**:
  - *No generator is stored in the world's file:* a world that comes straight from Paper. Loading it with `bukkit:PlotSquared` fails, and a failed start stores nothing. SoulPlots loads the world with its own generator, and Soulshale stores that; the admin does nothing. *Tried with a world whose entry was removed, not with a real one from Paper; PL14 did the same with eight worlds straight from Paper.*
  - *Another generator is stored:* the console names `/plot import generator <area>`. `Grounds::take_over` closes the world if it is loaded and opens it with `NewWorld::replace_generator`, in one task of the exclusive owner, so that nobody comes in between and each error is there at once. It names the generator it replaces: the one of the loaded world, else a missing one or the original's. From then on `trim` refuses the world; after a change by the setting `generation.switch` it does not, so the guide names both ways.
  - *The main world* cannot be unloaded; it needs the setting with the generator's name and a restart.
  - Until then a world whose generator is missing is not loaded; the server and its other worlds start.
- **Speed:** the plan is made in the background; 100,000 plots in below 30 s (T14).

---

## 10. Targets and how they are measured

From section 24.2 of the specification, on the reference machine. What was measured is in 13.2 to 13.10. Correct before fast, fast before small: a memory target is never met at the price of a time target.

| | Target | Measured by |
|---|---|---|
| **T1** No area in any loaded world | no handler awake except worlds, joining and leaving; no task; below 1 MB. **Memory met: 0.54 MB** (13.10) | count in a test; server |
| **T2** Areas exist, nobody online | below 0.05 ms per tick | server, 1,000 loaded chunks |
| **T3** Find the plot at a block | below 50 ns with 10 and with 100,000 plots, for blocks around 100 players; below 200 ns for blocks chosen at random in the whole world, where the processor's caches do not help | benchmark |
| **T4** One question, from the handler's first line to its answer | 0.3 µs on average, 1 µs at most; no memory requested. Times are open, instructions are in 13.10 | benchmark with recorded events; counting allocator |
| **T5** A step inside the same plot | below 30 ns | benchmark |
| **T6** Generate a chunk of a flat plot world | at most a quarter slower than Soulshale's own flat world; with road schematics at most twice that. **Met: 0.81 to 1.13 of the flat world's processor time, 0.93 on average** (13.3) | server: 4,096 new chunks, both worlds in turn, several times |
| **T7** Clear 42 × 42 | below 1 s, at most 10 ms of a tick | server |
| **T8** Clear 512 × 512, built up to half its height | below 40 s, the same limit. Compared in 13.10 | server, with and without changing light |
| **T9** Clear a plot nobody has built on | below 0.1 s in loaded chunks. **Missed** (13.5) | server |
| **T10** Merge two of 42 × 42; swap two | below 0.5 s; below 2 s | server |
| **T11** Memory of works | below 64 MB of ours, whatever the size; what the server itself needs is stated beside it. **Met: at most 56 MB** (13.10) | counting allocator in the simulated world; server |
| **T12** Claim | answered in the same tick, chunk loaded or not; on disk within 1 s; `/plot auto` with 100,000 plots below 0.1 ms | benchmark; server with 50 bots claiming in chunks that do not exist |
| **T13** 100,000 plots | below 25 MB; read in below 1 s. 27.4 MB with what the allocator adds (13.10) | counting allocator, benchmark |
| **T14** Import of 100,000 plots | below 30 s | benchmark with a made-up `storage.db` |
| **T15** 100 players building, machines and fluids running | tick time with and without SoulPlots differs by less than 1 ms. **Missed, also on the state after beta.39, most of it in Soulshale** (13.8) | server with bots |
| **T16** Both plugins, a region over plots | T4 holds for each of the two | benchmark, server |

- **Hot paths** (`grid`, `decide`, `set`, `blank`, the shared handlers): a change states before and after.
- **Load:** the build machine is shared. A target counts as missed only if it is missed on a quiet machine too or in counted instructions.
- **Correctness of works:** the simulated world of `souledit-core` runs each work and is cut off after every step, line and write; afterwards the ground, the data and the number of items must be right.

---

## 11. Gaps in Soulshale by package

The numbers are the order in which they should be reported to Soulshale: first what is cheap only now, then by use for the first version.

| | Gap | Package | Blocks? |
|---|---|---|---|
| **1** | *Closed since beta.40:* `may_area` says that tools ask it | PL17 | no |
| **2** | *Closed after beta.40* with `soulshale.worlds` 1.32, `REPLACE_GENERATOR`: taking over the generator of an existing world | PL14 | no: `/plot import generator` uses it (section 9) |
| **3** | *Closed after beta.40:* an economy can take payments with a number and say later whether one was carried out | PL11 | no: only an economy without numbers can differ after a crash (7.6) |
| **4** | *Closed after beta.40* with `soulshale.events` 1.99: beings that entered another block, in one batch | PL9, PL16 | no: not used yet; caps are counted again now and then, and mobs that got out stay unnoticed |
| **5** | *Closed since beta.40* with `soulshale.trim` 1.2: `trim::remove_chosen` deletes chosen chunks of a world whose generator the plugin registered. `remove` is no help: by its rules it deletes claimed plots of plain blocks | PL23 | no: `/plot trim` uses it, and says so on an older server |
| **6** | *Closed after beta.40* with `soulshale.chunks` 1.16, `save_chunk_from_first_change`: the server itself saves a chunk once something in it changes (7.7) | PL23 | no |
| **7** | *Closed after beta.40* with `soulshale.slots` 1.19, `PopulatorSpec::applies`: populators only for chosen worlds | PL24 | no: augmented worlds use it |
| **8** | A generator that is described instead of called, a grid of ready columns the server repeats; possible for WASM, too | WASM | the WASM package only: native meets T6 with arrays **[PL2]** |
| **9** | *Closed since beta.40:* chests and signs a generator writes get their data | PL13 | no: we set them when the chunk is loaded (section 6) |
| **10** | *Closed since beta.40* with `soulshale.slots` 1.16, `populates`: chunks the populate step has nothing to do for cost nothing | none | no: we do not use it |
| **11** | *Closed since beta.40:* biomes from the step for biomes are kept, and writing them in the terrain step is much faster | PL4 | no: they are written in the terrain step |
| **12** | *Closed since beta.40:* `write_chunk` works in the event `CHUNK_LOAD` | PL13 | no: not used yet, blocks are set one by one |
| **13** | **New:** a plugin's own beings call its handler for `ENTITY_SPAWN`, which the server drops with a warning, once per start. A subscription cannot say that it does not want them | PL13 | no: they are not to be refused anyway |
| **14** | *Closed:* which region files a world has on disk. `trim::regions` names them on beta.38, in both formats (`.vwr`, `.mca`) and in worlds of our generator | PL13 | no: `/plot regenallroads` uses it |
| **15** | *Closed:* 1,024 worlds can be loaded at the same time, and how many different ones come one after the other does not matter | PL27 | no |
| **16** | *Closed since beta.40* with `soulshale.worlds` 1.23, `World::delete`: removes a world as a whole, also when the server crashes meanwhile | PL27 | no |
| **17** | **New:** opening and unloading a world run on the server's thread; unloading waits for the disk while all other worlds stand still | PL27 | depends on what OW1 measures |
| **18** | *Closed since beta.40:* loaded worlds without players and chunks cost almost nothing | PL27 | no: we unload such worlds |
| **19** | *Closed since beta.40* with `soulshale.events` 1.79: `PLAYER_SPAWN_LOCATION` tells which world of a player is not loaded | PL27 | no |
| **20** | *Closed since beta.40:* after a record was deleted in a region that has no such file, `chunks.on_disk` answered 0 for the whole region until the server started again | PL23 | no |

**Already reported, and what waits for them**

| | Package | Until then |
|---|---|---|
| A biome that can be read from any thread | PL17 | the placeholder looks it up in the background |
| Vanilla's ground apart from the world, *there after beta.40* with `soulshale.worldgen` 1.3 | PL24 | used for works in landscapes (section 6) |
| The dispenser whose bone meal grows something | PL9 | the block in front of it counts as its place |
| Which other names a command has | PL10 | `blocked-cmds` knows all names of `/plot` and the names with a plugin in front |
| A renderer for chat that can remember something, such as the plot | PL10 | plot chat is sent as lines of its own, so it is not signed |
| WASM: a guest does not hear what it causes itself | PL10 | after its own teleports the plugin looks where the player is |
| Updates of blocks in one batch, for typed handlers | PL9 | one event per block while a plot has `disable-physics` |
| Players' steps side by side while a plugin listens to moving borders or to events of other plugins | PL18 | 0.9 ms of every tick with 100 players in one world (13.8) |
| Light per section, beings in bulk, time left in the tick | PL8, PL12 | slower or less exact |

**None of them blocks the first version.**

---

## 12. Order of the work

SoulPlots' own code starts when SoulGuard's protection works on a real server (its milestone M2) and P1 is done. The packages in other repositories can start earlier.

### 12.1 Before: other repositories

| Package | Goal | Needs |
|---|---|---|
| **P1** Shared protection moves to SoulKit | as in SoulGuard's plan, with R1 to R6 of section 4 built in by G6 to G10 and G12 | SoulGuard M2 |
| **E2** SoulEdit's engine for other plugins | 2.2: crate `souledit-world`, reading old content from a history file, first tag | schematics and large copies in SoulEdit |
| **K3** SoulKit: commands and settings for plots | argument before the subcommand, names of two words, several players in one argument (offline ones too), confirming with stamp and by another player; sections with free names that fall back to a section of defaults, writing one value back | nothing |
| **K4** SoulKit: data per player | 8.4 | nothing |

### 12.2 Foundation and the first plot

| Package | Goal | Needs |
|---|---|---|
| **PL1** Foundation, *done* | repository as SoulGuard's: conventions, scripts, native package; three crates; versions of SoulKit and SoulEdit compared by the lint; the plugin loads and answers `/plot plugin`; `cargo check` for WASM stays green | P1, E2, K3 |
| **PL2** Trial, *done (13.1)* | throwaway plugin: speed of a generator (T6), contents and beings on generation, switching that on later; a world made at run time; taking over a world with a foreign generator by its settings; refusing paths; which event a beacon's effect on a player is; order of the two protection providers | nothing |
| **PL3** Plots and decision, *done (13.2)* | `grid`, `plot`, `flag`, `set`, `view`, `decide`. **The types land first and alone**; PL5 to PL7 build on them | PL1 |
| **PL4** Blank ground and generator, *done (13.3)* | `blank`, `generator`; a plot world from the settings of `worlds.toml`; without schematics | PL1; PL2 helps |
| **PL5** Storage and settings, *done* | `store`, `settings` with server, area defaults and areas (8.3), prefix and colours, daily copies, closed areas, `reload` | types of PL3, K3 |
| **PL6** Commands 1, *done* | `access`; `claim`, `auto`, `info`, `list`, `visit`, `home`, `middle`, `trust`, `add`, `deny`, `remove`, `kick`, `leave`, `flag` | types of PL3, K3 |
| **PL7** Connection to the protection, *done (13.4)* | `protects`, `needs`, bypass, texts of refusals; breaking, placing and using as proof | PL3, P1 |

**M1:** a new plot world, `/plot auto`, a stranger can neither build nor open anything, a friend can, a restart keeps everything. T1, T3, T4, T6, T12 and T13 measured.

### 12.3 The first version to try

| Package | Goal | Needs |
|---|---|---|
| **PL8** Works, *done (13.5)* | `work`, queue, locks, going on after a start; `clear`, `delete`, `set`, `setbiome`, `merge`, `unlink`, wall top and sign, `setowner`; progress messages | M1, E2 |
| **PL9** All flags for blocks, beings, nature and machines | sections 5, 6, 7.2 and 7.3 of the specification: `rule`, the tables of situations; SoulPlots' own handlers: caps, redstone, updates, beacons, drops | M1 |
| **PL10** Movement and effects, *done (5.2, 13.6)* | sections 7.4, 8 and 14.1: entering, titles, greetings, flight, music, feeding, `deny`, `forcefield`, border, teleports with waiting, plot chat; the two plugins together (5.2) | M1, K4 |
| **PL11** Commands 2 | limits, grants, economy and `buy`, `alias`, `desc`, `sethome`, `done`, ratings, comments, `toggle`, `near`, `caps`, `help` | M1, K3, K4 |

**M2:** the first version to try on a real server. T2, T5, T7 to T11, T15 and T16 measured.

### 12.4 Completing the first version

| Package | Goal | Needs |
|---|---|---|
| **PL12** Copy, move, swap, backups, *done (13.7)* | 7.2 to 7.5 | PL8 |
| **PL13** Schematics and roads, *done* | `schematic`, `claim` with a schematic, `download`; `createroadschematic`, `debugroadregen`, `regenallroads`, `plot.schem` | PL4, PL8 |
| **PL14** Import | 9, with clusters | PL5, PL13 for road schematics |
| **PL15** Setting up | `setup`, `area` with partial areas, menus for components and music | PL4, PL5, PL8 |
| **PL16** Administration, *done* | expiry, `purge`, clean roads, clusters' claiming rule, `debug`, `debugallowunsafe`, `database`, `ban-deleter` | PL8, PL11 |
| **PL17** Other plugins, *done* | contract with `may_area`, all placeholders, events | PL3 |
| **PL18** Measurements and server tests, *done (13.8)* | T1 to T16, a prepared world with 100,000 plots, bots, both plugins on one server | M1; grows with each package |
| **PL19** Documentation and release, *done but for publishing, which waits for PL15* | README, generated reference, `from-plotsquared.md`, `for-operators.md`, `scripts/release.sh` for all systems | all |

**M3:** first release.

### 12.5 Later

| Package | Waits for |
|---|---|
| **PL20** Single plots from a selection, *done* | M3, right after; SoulEdit's selection (E1) |
| **PL21** Managing clusters, *done* | M3 |
| **PL22** `condense`, limits per chunk, analysis of plots, `download world`, import of backups and templates, *done*; `uuidconvert` is left out | M3; each on its own |
| **PL23** `trim` and `auto-trim`, *done* | `soulshale.chunks` 1.16 for `auto-trim` (7.7) |
| **PL24** Augmented worlds, terrain `road` and `ore`, *done* | nothing, after beta.40 |
| **PL25** Functions and flags for other plugins: section 16, packages SP1 to SP6, all built, *done* | nothing, in beta.39; telling a chest from a door when another plugin asks: `soulshale.services` 1.3 |
| **PL26** WASM package | gap 8 |
| **PL27** Each plot a world of its own: plan in section 15, packages OW1 to OW8 | the decision to build it |

### 12.6 Dependencies

```mermaid
flowchart LR
    P1["P1 Protection"] --> PL1["PL1 Foundation"]
    E2["E2 Engine"] --> PL1
    K3["K3 Commands"] --> PL1
    PL1 --> PL3["PL3 Plots"]
    PL1 --> PL4["PL4 Generator"]
    PL2["PL2 Trial"] --> PL4
    PL3 --> PL5["PL5 Storage"]
    PL3 --> PL6["PL6 Commands 1"]
    PL3 --> PL7["PL7 Connection"]
    PL4 --> M1(("M1"))
    PL5 --> M1
    PL6 --> M1
    PL7 --> M1
    K4["K4 Player data"] --> PL10
    M1 --> PL8["PL8 Works"] --> M2(("M2"))
    M1 --> PL9["PL9 Flags"] --> M2
    M1 --> PL10["PL10 Movement"] --> M2
    M1 --> PL11["PL11 Commands 2"] --> M2
    M2 --> rest["PL12 to PL19"] --> M3(("M3<br/>release"))
```

### 12.7 Four developers at once

| Step | Dev A | Dev B | Dev C | Dev D |
|---|---|---|---|---|
| 0, other repositories | P1 | E2 | K3 | K4, PL2 |
| 1 | PL1 | | | |
| 2 | PL3, PL7 | PL4 | PL5 | PL6 |
| **M1** | | | | |
| 3 | PL8 | PL9 | PL10 | PL11 |
| **M2** | | | | |
| 4 | PL12 | PL13 | PL15 | PL17, PL18 |
| 5 | PL16 | PL14 | help with PL18 | PL19 |
| **M3** | | | | |

PL1 is short; the types of PL3 land right after it. With fewer developers the order within a step is from left to right.

**Without collisions:** each package owns folders. Common to all are the lists (one line per addition), the types of PL3 and `Action`; changes to these land on their own.

| Folder | Step 2 | Step 3 | Steps 4 and 5 |
|---|---|---|---|
| `core/{grid,plot,flag,set,view,decide}` | PL3 | on their own | on their own |
| `core/blank`, `plugin/generator` | PL4 | | PL13 |
| `core/{store,settings}` | PL5 | on their own | on their own |
| `core/rule`, `plugin/{handler,needs}` | PL7 | PL9 | PL16 adds files |
| `core/work`, `plugin/works` | | PL8 | PL12, PL13 one file each, PL15 the ground of an area |
| `core/import` | | | PL14 |
| `plugin/visit` | | PL10 | |
| `core/outside`, `plugin/contract` | | | PL17 |
| `commands/{claim,member,find,flag}` | PL6 | PL11 adds files | |
| `commands/{ground,merge}` | | PL8 | PL12 |
| `commands/social` | | PL11 | |
| `commands/{file,setup,admin}` | | | PL13, PL15, PL16 |
| `commands/ground/components`, `commands/flag/music` | | | PL15 |

### 12.8 Growing: how something new is added

| New | Place |
|---|---|
| **Flag** | one line in `core/flag/<section>.rs`: name, type, default, whom it concerns; its use in one rule, handler or in `visit`; its text. From the line come reading and writing, `/plot flag` with checks and suggestions, permissions, placeholder, what wakes a handler, import and reference |
| **Command** | one file in `commands/<area>/`, one word in the list there |
| **Setting** | one entry of `settings!`, for the server or for areas (8.3) |
| **Work** | one file in `core/work/`: which cells it locks, its steps, the content of a section. Queue, locks, budget, progress, crash safety and backups come with it |
| **Kind of terrain** | one case in `Blank::settle` for new chunks and one in `Ground::lay` for works; a test compares both |
| **Placeholder** | one entry of a list in `core/outside/placeholder.rs`; the reference follows |
| **Something other plugins are asked** | `ask::others` in the command, a row in `docs/for-developers.md` |
| **Action of the shared protection** | the compiler asks each plugin for its answer |

---

## 13. Open assumptions

| Assumption | Matters for | Confirmed by |
|---|---|---|
| Large copies on disk can be read section by section by several jobs | copying and swapping within 64 MB | E2 |
| The engine's crate can be separated without changing SoulEdit's speed | 2.2 | E2, with SoulEdit's benchmarks before and after |
| The own event of 5.2 is answered in the same call | both plugins together | G10 |

None of them changes the structure.

### 13.1 What the trial showed (PL2)

A throwaway plugin on Soulshale beta.38, 2026-12-24, on the shared machine with a load of 60 to 105. Processor time of the whole server for 4,096 new chunks each, ten pairs in alternating order:

| World | Processor time per chunk | Compared with the flat world |
|---|---|---|
| Soulshale's flat world, same layers | 1.3 to 2.0 ms | 1 |
| Ours: plots, roads, walls through arrays | 0.9 to 1.4 ms, 0.05 ms of it in our code | 0.48 to 0.95, lower in each pair |
| Ours, contents in one chunk of nine, written when the chunk is loaded | 0.9 to 1.2 ms | five pairs: 0.72 to 0.86 |
| Ours with the populate step doing nothing | 4.1 to 5.1 ms | five pairs: 2.1 to 3.6 |
| Ours with contents in the populate step | 4.1 to 5.4 ms | five pairs: 2.0 to 3.8 |

| Question | Answer |
|---|---|
| **T6** | Met in each pair. Gap 8 is not needed for native. |
| **Contents and beings on generation** | Possible in both ways. The populate step breaks T6, the event does not (section 6). |
| **Switching that on later** | The generator is asked for its steps once per loading of the world: with populate only after unloading and loading it, which is refused while players are inside and never possible for the main world. With the event at any time, for chunks generated from then on. |
| **World made at run time** | There after a restart, chunks, contents and beings included, but only once a plugin or `[extra-worlds]` loads it (section 6). |
| **Taking over a world** | Without a stored generator at once, otherwise with `generation.switch`, both while the server runs (section 9). |
| **Beacon** | `BEACON_APPLY_EFFECT`: one event per player and effect, about every four seconds, with beacon, player, strength and duration. Cancelled, the player gets nothing. `BEACON_EFFECT` is the choice in the beacon's menu. |
| **Two providers** | Highest priority first (5.1). R6 holds. |

**Refusing paths** (`ENTITY_PATHFIND`, target outside the mob's plot): 39 kinds, six mobs each, five minutes of game time, beside the same number without a guard, on open plots without walls. The copper golem stayed inside either way.

| Kinds | Got out, guarded / unguarded |
|---|---|
| Walking: cow, camel, fox, villager, wolf, zombie, rabbit, iron golem | 0 / 99 |
| Spider, goat, frog: they also leap | 19 / 74 |
| Zombies and spiders chasing a player who stands on the road | 23 / 133, two and a half minutes |
| Swimming: cod, salmon, tropical fish, pufferfish, tadpole, drowned, turtle | 1 / 212 |
| Dolphin, axolotl, guardian, nautilus: they drift or rush out | 36 / 301 |
| Squid, glow squid | 10 / 13, no effect |
| Flying: bee, parrot, allay, chicken, blaze, breeze | 1 / 330 |
| Happy ghast | 4 / 42 |
| Bat, ghast, phantom, vex | 517 / 577, no effect |
| Enderman | 359 / 371, no effect: it teleports, which is an event of its own |
| Slime, magma cube: they never plan a path; twelve each, ten minutes | 59 / 54. With `SLIME_PATHFIND` (turned back four blocks before the border) 0 / 64 |

- **Consequence:** refusing paths, with `SLIME_PATHFIND` for slimes, is what `entity-pathing` does by default. It keeps ordinary animals and monsters in, not those that fly or drift freely, and is no wall.
- **A wall is possible:** cancelling `ENTITY_MOVE` at the border kept every mob in (one enderman teleported). But it comes for each moving mob in each tick, about 120 per tick for 180 mobs, and mobs that want out stay standing at the border. *Proposal:* a setting, off by default, for servers with ghasts or fish on plots; not in PL9.
- **Not tried:** the wither, the ender dragon, mounts with a rider, mobs in flowing water, merged plots that are not a rectangle (a path between two places of the same plot may lead over the road).

### 13.2 What plots cost (PL3)

`benches/decide.rs` and `tests/memory.rs` of `soulplots-core`, 2026-12-24, on the build server with a load of 5 to 15; four or more runs, the time per call in the middle:

| | Target | Measured |
|---|---|---|
| **T3** around 100 players, 10 and 100,000 plots | 50 ns | 24 and 31 ns |
| **T3** at random, 10 and 100,000 plots | 200 ns | 26 and 43 ns |
| **T4** a player breaks a block, around players and at random | 0.3 µs on average, 1 µs at most | 0.10 µs; 0.21 to 0.28 µs, once 0.46 µs |
| **T4** a piston moves two blocks, around players and at random | the same | 0.11 µs; 0.17 to 0.30 µs |
| **T4** the player with each flag set, lists of 500 blocks and 100 members, 10,000 plots | the same | 0.17 µs; 0.27 µs, once 0.39 µs |
| An explosion of 1,000 blocks | none | 3 to 4 µs |
| Memory a question requests | none | none |
| **T5** a step inside the same plot, 10 and 100,000 plots | 30 ns | 17 and 21 ns |
| **T12** search for the next free place among 100,000 plots | 0.1 ms | 0.012 ms |
| Change one plot among 100,000: a flag; give one up and claim one, two changes | 50 µs each | 2.5 µs; 46 µs together |
| **T13** 100,000 plots with three members and three flags each | 25 MB | 24.9 MB, 249 bytes each |
| **T13** build the tables for them, without reading the file | 1 s with the file | 0.27 s |

T4 begins here with reading the state; what the server's handler adds is in 13.4, claiming and reading the file with PL5 and PL6. The values are averages; the longest single question was not measured.

### 13.3 Speed of the generator (PL4)

The plugin's release build on Soulshale beta.38, 2026-12-24, on the shared machine with a load of 69 to 78. Processor time of the whole server for 4,096 new chunks each, eight rounds in changing order; the flat world has the same 127 layers.

| World | Processor time per chunk | Compared with the flat world |
|---|---|---|
| Soulshale's flat world, plains | 1.9 to 2.5 ms | 1 |
| Ours with all defaults (forest) | 1.8 to 2.1 ms | 0.81 to 1.13, on average 0.93 |
| Ours, plains | 1.3 to 1.6 ms | 0.52 to 0.77, on average 0.67 |
| Ours, plains, `plot.filling = "stone:70,andesite:30"` | 1.5 to 1.9 ms | 0.69 to 0.96, on average 0.78 |

The trial (13.1) had plains, which the server puts everywhere by itself, so it did not see what other biomes cost (gap 11).

### 13.4 What the handlers on a server cost (PL7)

The plugin's release build on Soulshale beta.38, 2026-12-24, on the shared machine. Instructions are counted with callgrind and include what the server does for the handler; they do not depend on the load. Times are of the whole handler, with a load of 119, so they are upper bounds.

| Event | Instructions | Median time |
|---|---|---|
| A piston moves a block | 1,600 | 0.15 µs |
| Water flows | 1,200 | 0.27 µs |
| A being is about to spawn | 1,000 | 0.16 µs |
| A hopper hands on an item inside one plot | 1,800; before the shortcut 3,700 | 0.40 µs, before the shortcut |
| A player breaks or places a block, without the message of a refusal | 2,000 | 0.14 µs to break, 1.8 µs to place |
| Send the message of a refusal, at most once in 5 s for the same text | 64,000 | about 10 µs |

The handlers of PL9, counted the same way:

| Event | Instructions |
|---|---|
| A block is updated, while a plot has `disable-physics` | 400 |
| A wire changes its power, while a plot has `redstone` | 450 |
| A mob plans its way | 1,700 |
| A being appears, while a plot has a cap; the shared protection and counting included | 2,100 on average over 60 |

T4 (0.3 µs on average) holds in the median for pistons, water, spawning and breaking. Hoppers now need about as many instructions as a piston: inside one plot nothing has to be asked, so no block state is read.

**Placing took far longer than breaking** because of how it was measured: the players placed one block every 50 ms and broke 24 at once. A single event finds cold caches, and everything in it was slower alike, our question and the rest, at the same number of instructions. The averages on a quiet machine are still open: with this load they were 0.2 to 0.7 µs for pistons, water, spawning, breaking and hoppers.

### 13.5 How fast works are (PL8)

The plugin's release build on Soulshale beta.38, 2026-12-24, on the shared machine. Seconds from the command to the moment the plot is free again, for the small ones five times each; `/plot clear` and `merge` as an admin types them, all chunks loaded.

| | Target | Measured | Load |
|---|---|---|---|
| **T7** Clear 42 × 42, filled 18 high | 1 s | 0.34 to 0.54 s | 106 |
| **T8** Clear 519 × 519 (four plots of 256, merged), built up to y 128, with changing light | 40 s | 36 and 43 s: met once, missed once | 55, 60 |
| The same again, nothing to change | none | 7 and 9 s | 55, 60 |
| **T9** Clear a plot of 42 × 42 nobody has built on | 0.1 s | **missed:** 0.36 to 0.50 s | 106 |
| **T10** Merge two of 42 × 42; unlink them | 0.5 s | 0.29 to 0.35 s; 0.30 to 0.40 s | 106 |
| **T11** Our memory | 64 MB | 64 MiB is the engine's limit for all works; the whole server grew from 0.6 to 1.4 and 1.7 GiB during T8, and was back at 0.8 GiB 5 s later | 55, 60 |

- **T9 is not work but waiting.** The line is on the disk after 1 ms; then the server's next tick begins the work, and the engine needs four to five ticks to read, compare, look for beings and finish. In none of them does it take noticeable time. Fewer ticks need a change in SoulEdit's engine: beings and blocks in the same tick.
- **Ticks during T8:** 18 ms in the median with our 10 ms, before and afterwards 2 to 3 ms. How much of the time and of the memory goes into the server's light was not separated.
- **Killed in the middle** of clearing 256 × 256 and right after a merge, both went on after the start by themselves. All blocks were as they should be, and nothing lay around.

### 13.6 What a step costs (PL10)

`benches/decide.rs`, 100 players in turn, on the build server, 2026-12-24. The handler gets both ends of the step.

| | 10 plots | 100,000 plots |
|---|---|---|
| Find one end, remember the other | 17 ns | 21 ns |
| Find both ends | 31 ns | 39 ns |
| **Chosen:** if both lie in the plot of one cell, nothing else is looked up | 17 ns | 19 ns |

T5 (30 ns) holds. A step on a road or over a border finds both ends. With no area in a loaded world no handler for steps is awake; those for plot chat, blocked commands, `forcefield`, `fly` and coming back to life rest until an area or a flag needs them.

### 13.7 Copying, moving, swapping, and what holds memory (PL12)

The plugin's release build on Soulshale beta.38, 2026-12-24, on the shared machine (load 120 to 129), five times each. Plots of 42 × 42 with 18 layers of new blocks above the ground, all chunks loaded; seconds from the confirmed command to the moment the plots are free again.

| | Target | Measured |
|---|---|---|
| **T10** Swap two plots | 2 s | 1.55 to 1.85 s |
| Copy to a free plot | none | 0.90 to 1.27 s |
| Move to a free plot | none | 1.15 to 1.80 s |
| Make a backup | none | 0.49 to 1.39 s |
| Bring a backup back | none | 0.44 to 0.51 s |

7.4 had hoped for a swap below 1 s: it is done in two passes, one after the other, and each waits for ticks of a loaded server.

**What holds the server's memory during T8** (13.5): the server, not us. Three servers side by side, the same 519 × 519 blocks, 66 layers above the ground filled and then emptied again:

| Emptied by | Before | Peak | Growth | Our engine's pool |
|---|---|---|---|---|
| the server's own `/fill`, 33 commands | 653 MiB | 1,158 MiB | 505 MiB | not used |
| `/plot clear` without a backup, 40 s | 506 MiB | 998 MiB | 492 MiB | 7 to 28 MiB |
| `/plot clear` with a backup, 48 s | 678 MiB | 1,106 MiB | 428 MiB | up to 67 MiB while the backup was read |

- Load 105, trial build, Soulshale beta.38. The memory was still there 10 s after the end in all three. The server's own command grows it as much as we do, so it is what the server keeps per changed chunk (light, chunks waiting to be saved). Which of the two was not separated.
- **Killed in the middle** of copying, moving and swapping 256 × 256, each with half of the ground saved, and right after a move had begun: after the start all went on by themselves, and nine chests, nine chest minecarts and nine armour stands were there exactly once per plot, with what they held.

### 13.8 The whole server (PL18)

`scripts/server.py costs`, the plugin's release build on Soulshale beta.38, 2026-12-24, on the shared machine with a load of 49 to 116. Instructions do not depend on the load; times do, and are upper bounds.

| | Target | Measured | Load |
|---|---|---|---|
| **T1** No area | no handler, no task; 1 MB | no instruction in 1,200 ticks; **memory missed:** 1.78 MB | 57 to 64 |
| **T2** 100,000 plots, nobody online | 0.05 ms per tick | 106 instructions per tick once the work after the start is done; 1.9 million per tick in the first 400 ticks, 0.4 million in the next | 49 |
| **T7** Clear 42 × 42, 18 high | 1 s | 0.48 to 0.83 s | 86 |
| **T8** Clear 519 × 519 up to y 128, three times | 40 s; 10 ms of a tick | 12.8 to 14.2 s; whole ticks of 16 ms in the median, 31 to 52 ms at P99 | 49 to 61 |
| **T9** Clear a plot nobody has built on | 0.1 s | **missed:** 0.45 to 0.70 s, for the reason in 13.5 | 86 |
| **T10** Merge two; unlink them; swap two | 0.5 s; none; 2 s | 0.28 to 0.35 s; 0.51 to 0.76 s; 1.08 to 1.40 s | 74 to 83 |
| **T11** The whole server during T8 | stated only | grew by 169 to 448 MiB per run, up to 1.8 GiB after three | 49 to 61 |
| **T12** 50 players type `/plot auto` at once, in chunks that do not exist | same tick; on disk within 1 s | answered after 61, 108 and 139 ms, a command that does nothing after 43, 63 and 179 ms; on disk after 81 ms at most | 99 to 107 |
| **T13** 100,000 plots on a server | 25 MB | 27.4 MB more than without an area, what the allocator adds included; the plots themselves 24.9 MB (13.2) | 57 |
| **T14** Import of 100,000 plots | 30 s | `/plot import` 4.5 s, with `-n` 1.8 to 2.8 s; the start that takes them over 8.7 s in all, a later one 4.3 s | 110 to 116 |
| The largest single plot, 1000 × 1000 | stated only | its ground written down in 11 to 24 s, laid again in 19 to 55 s; whole ticks of 13 to 20 ms in the median; the server thread runs 11 ms at most per tick, 17 ms in one of 8,092; single ticks of up to 1.3 s belong to the machine, see below; the server grew by 9 MiB at most; 1.0 MiB on the disk, on flat ground | 42 to 114 |

- **T14, memory:** the server grew from 218 to at most 361 MiB during the import. Ticks stayed below 0.5 ms in the median.
- **T1, memory:** about half of it are the tables of all blocks that works need, the rest commands, texts and settings. They were read at the start then, area or not; since 13.10 only with the first area.
- **T9:** T7 and T9 take equally long, so it is waiting for ticks, not work.

**Long ticks while a large single plot is laid again are the machine's.** The first measurement had 423 ms at P99 of 100 ticks, load 74 to 81. A probe then wrote down every tick, and every 4 ms what each thread of the server did. Servers side by side, load 61 to 91:

| | Ticks | Median | Longest | Most the server thread ran in one |
|---|---|---|---|---|
| Nothing happens, three servers | 2,430 | 4.0 to 6.1 ms | 130, 130 and 342 ms | 1.6 ms |
| SoulEdit alone reads the same 1000 × 1000 columns, `//replace bedrock bedrock` | 90 | 16.9 ms | 115 ms | 9.0 ms |
| Laid again, nothing had changed, two runs | 1,367 | 16.4 ms | 118 and 190 ms | 10.7 ms |
| Laid again after 2.5 million blocks had changed, five runs | 4,372 | 15.1 to 17.8 ms | 173 to 1,228 ms | 17.2 ms, in the other four runs 11.0 ms |

- **The time goes into waiting for a core.** In the longest one the server thread ran 3 ms and waited 1,200 ms for a core; in another the world's thread waited 671 of 682 ms. In the three runs in which the threads were matched to the ticks, that explains all of the six longest ticks of each. Never did all threads that tick stand still for more than 39 ms of one, so none waits for a lock that a worker holds.
- **SoulPlots and SoulEdit's engine** work on the server thread. With everything else it does, it ran 11 ms at most per tick, the first and the last slice included; `max-iteration-time` is 10. One tick of 17.2 ms was not looked into. So there was nothing to change in either, and nothing to report to Soulshale.
- **`server.py costs single`** therefore also says how long ticks are just before, with nothing to do, and how long the threads that tick ran and waited. With a load of 92 to 114: P99 of 57 ms before and 68 ms while the ground was written down, 33 ms before and 21 ms while it was laid again.
- **Not tried:** a quiet machine. All chunks were loaded.

**T15, missed because of Soulshale:** 100 players who place, break and walk, each beside eight hoppers, a clock with a piston and water; servers side by side with the same town, 16 rounds of 10 s in turn, load 88. Medians per tick:

| | Without the plugin | With it, no area | On 100 of 100,000 plots |
|---|---|---|---|
| Processor time of the thread that ticks | 0.39 ms | +1.30 ms | +1.68 ms |
| Processor time of all threads | 15.75 ms | +0.68 ms, between -0.72 and +1.65 | +1.79 ms, between +0.79 and +3.17 |
| Length of a tick | 13.95 ms | +0.15 ms, between -1.72 and +2.00 | +3.10 ms, between +1.10 and +6.05 |

- **1.2 ms are not ours.** A plugin of ten lines that only listens to `PLAYER_JOIN` or to `PLAYER_LEAVE` and does nothing costs as much: 1.5 to 1.6 instead of 0.4 ms, load 83 to 90. While anybody listens to one of 13 events, among them breaking blocks and clicking, Soulshale handles the input of all players in turn on one thread (`listens_to_input`). No plugin that protects blocks gets around that.
- **0.4 ms are ours** and what the server does for our handlers. That alone meets the target; the length of a tick is to be measured again on a quiet machine.

**T4 and T16, both plugins on one server,** a region over plots, instructions per event, with what the server does for the handler:

| Event | SoulPlots | SoulGuard |
|---|---|---|
| A hopper hands on an item | 3,932 | 9,436 |
| A piston moves | 1,548 | 6,247 |
| Water flows | 1,350 | 2,259 |
| An explosion of about 1,000 blocks | 471,488 | 1,172,294 |

SoulPlots needs beside SoulGuard as much for pistons and water as alone (13.4). Instructions say nothing about the 0.3 µs of T4 by themselves; the times are to be taken on a quiet machine.

**Again on beta.39,** the same day, with the release build of 0.1.0, load 23 to 102. What the table above calls met is met and what it calls missed is missed; what differs or matters:

| | beta.39 | Load |
|---|---|---|
| **T1** No area | no instruction in 1,200 ticks; 1.75 MB | 67 to 102 |
| **T2** 100,000 plots, nobody online | 108 instructions per tick | 72 |
| **T7**, **T9** Clear 42 × 42; a plot nobody has built on | 0.52 to 0.88 s; 0.70 to 0.89 s | 38 |
| **T8** Clear 519 × 519 up to y 128, three times | 15.0, 18.5 and 34.3 s; whole ticks of 16 to 17 ms in the median, 41 to 186 ms at P99; the server grew by at most 116 MiB per run | 73 to 89 |
| **T10** Merge two; unlink them; swap two | 0.25 to 0.40 s; 0.75 to 1.06 s; 1.74 s in the median, 2.09 s at most | 37 to 45 |
| **T14** Import of 100,000 plots | 1.6 s; the start that takes them over 2.3 s | 75 |
| **T15** Processor time of the thread that ticks | 0.44 ms without the plugin, +1.25 ms with no area, +1.71 ms on plots; a tick is 2.05 ms longer in the median | 39 |
| **T16** Instructions of a hopper, a piston, water | SoulPlots 2,495, 1,604 and 1,389; SoulGuard 8,834, 6,450 and 1,711 | 23 to 25 |

**On the state after beta.39** (Soulshale `fec849f4a`), release builds:

| | After beta.39 | Load |
|---|---|---|
| **T15** Processor time of the thread that ticks | 0.54 ms without the plugin, +1.55 ms with no area, +2.00 ms on plots; a tick is 1.75 ms longer in the median | 72 |
| **T16** Instructions of a hopper, a piston, water | SoulPlots 1,523, 1,604 and 1,389; SoulGuard 4,173, 5,960 and 2,261 | 40 to 44 |

**T15 is still missed.** A plugin that listens only to `PLAYER_JOIN` costs nothing any more, and one that listens to `BLOCK_BREAK` nothing in ticks in which players only walk. But every event that Soulshale does not know to be apart from walking (`sources` in `world/joint_input.rs`) has it handle all steps in turn: 0.9 ms more for the thread that ticks as soon as a plugin of ten lines listens to `BORDER_SIZE_CHANGE` beside `PLAYER_JOIN`. SoulPlots listens to the three events of borders and to those of other plugins. While players click and break in nearly every tick, listening to breaking alone costs 1.1 ms.

### 13.9 Chunks that are not saved (PL23)

**On the state after beta.40** (Soulshale `f9ba0d650`), 2026-12-26, trial builds of the plugin before and after the server took over looking for changes, on the same server, load 36 to 57. Files of a new world after a flight of 2,560 blocks:

| `auto-trim` | Soulshale's format, before | after | Anvil, before | after |
|---|---|---|---|---|
| off | 3,575 KiB | 2,284 KiB | 37.4 MiB | 17.8 MiB |
| on | 2,213 KiB | 147 KiB | 20.4 MiB | 1 KiB |

Without the setting only the unfinished chunks are gone, 4,525 finished ones are there as before. With it no chunk is written at all.

A moved plot of 42 × 42 opens after 27 to 31 s as before, which is the server's `storage.commit-interval`; with a redstone clock in one of its chunks after 27 to 31 s too, and before not within 150 s.

Before, SoulPlots looked for changes itself. That is gone, with what it cost:

The plugin's release build on Soulshale's dev 1d5722da7, 2026-12-25, on the shared machine. `scripts/server.py costs untouched`, 400 chunks counted with callgrind; what the server does for the handler is included.

| `auto-trim` | On the world's thread, for each chunk | Beside it, in the plugin alone |
|---|---|---|
| off | nothing | nothing |
| on, a chunk is made | 3,600 instructions | |
| on, it is left and unloads | 8,000 instructions; 2.6 million while `CHUNK_UNLOAD` compared by itself | 190,000 |
| on, each round of 30 s | not counted apart | 340,000 |

- **Reading the chunk** costs the server about 1.6 million instructions more for each comparison, also beside the tick, since uniform sections are read block by block.
- **On the disk,** after a flight of 2,560 blocks through a new world (`scripts/server.py untouched`): 4,525 finished and 5,016 unfinished chunks without the setting, none and 5,091 with it. In Soulshale's own format 3,751 and 2,821 KiB. The unfinished ones lie around what a player has seen, and the server always saves them; the wider an area has been seen, the smaller their part.

**Landscapes** (`scripts/server.py costs landscape`). The plugin's trial build on Soulshale's dev 9cda56bad, 2026-12-26, on the shared machine at a load of 51 to 60. 16 new chunks for each count, with callgrind:

| World | Instructions for each new chunk | In the plugin alone | `CHUNK_LOAD` on the world's thread, with what the server does for it |
|---|---|---|---|
| Vanilla's, no augmented area on the server | 168 million | 5,000 | not subscribed |
| Vanilla's, beside an augmented one | 156 million | 600 | 34,000 for each call |
| Augmented, terrain `road` | 529 million | 4.2 million | 11.9 million for each call |

The first two differ by the ground they happen to make, not by the plugin. The total of the augmented world holds the ground of the server as well, which was not counted apart.

Clearing a plot of 256 × 256, with memory at its peak above that before:

| Ground | Time | Memory |
|---|---|---|
| of the settings | 0.7 and 1.2 s | up to 9 MB |
| terrain `road` | 14.2 and 16.1 s | 36 and 41 MB |
| terrain `ore` | 22.5 s, once | no more than before |


### 13.10 Again for the version after beta.40

2026-12-26, release builds, on the shared machine. **Old** is 0.2.0 on beta.40, **new** is this version (`ce4d19e`) on Soulshale `2b49b4b63`. Instructions (callgrind) and memory (massif, or a counting `malloc`) do not depend on the load. Times do: they were taken in turns and compare old with new. **No time here says that a target is met or missed.**

**T4, instructions per event,** with what the server does for the handler:

| Event | Old | New |
|---|---|---|
| A hopper hands on an item | 1,497 | 1,316 |
| A piston moves | 1,614 | 1,614 |
| Water flows | 1,401 | 1,401 |
| A player breaks a block | 1,216 | 1,216 |
| A player places a block, both handlers | 3,436 | 3,657, after the change below 2,116 |
| An explosion of about 1,000 blocks | 1.21 to 1.25 million | 1.33 to 1.40 million |

- **Placing is as fast as breaking.** 100 players at once: median 0.65 µs for each of the two handlers of placing, 0.78 µs for breaking. One player alone: 4.7 µs for both (load 15). So 2.5 against 0.20 µs in the first measurement came from cold caches: blocks were placed one by one and broken 24 at once. Median and mean of hoppers, pistons and water: 0.04 and 0.14, 0.17 and 0.20, 0.15 and 0.22 µs (load 8 to 9).
- **Changed: placing asks the server nothing about the block any more.** `chunk-processor.max-tiles` has a handler of its own, which asked for each placed block whether it holds data. That stands in the tables which are in memory anyway.
- **Explosions grew by the server's reading of single blocks,** 902 instead of 842 instructions each. The server also hands over the list of blocks as text, 1.42 million instructions for 989 blocks, which are not in the table.

**T7 and T8, clearing.** T8 is 519 × 519, four plots merged, built up to y 128. Earlier measurements (13.5 to 13.8) had joined only three of the four plots, 833 chunks instead of 1,089, because `merge all` joins a plot with its neighbours only; `scripts/measurements.py` now joins all four.

| | Best | Median | Processor time of the server, median | Load |
|---|---|---|---|---|
| **T8** old, ten times | 4.5 s | 6.25 s | 5.3 s | 15 to 41 |
| **T8** new, in turns with old | 5.6 s | 7.15 s | 5.7 s | 15 to 41 |
| **T8** new, ten times | 5.3 s | 6.3 s | 5.7 s | 16 to 23 |
| **T8** new with the change below, in turns with new | 4.6 s | 5.3 s | 5.5 s | 15 to 24 |
| **T8** old, ten times once more | 4.9 s | 5.15 s | 5.3 s | 13 to 65 |
| **T8** new with all changes of this section, in turns with old | 4.6 s | 4.9 s | 5.2 s | 13 to 43 |
| **T7** filled, 4 × 6 times, old | 0.38 s | 0.62 to 0.78 s | | about 31 |
| **T7** filled, 4 × 6 times, new | 0.56 s | 0.65 to 0.75 s | | about 34 |

- **T8 is no slower than in 0.2.0.** The last two rows are the direct comparison; their difference is smaller than that between single runs.
- **What the marks of finished works cost** (7.2): 0.45 million instructions for the 9 chunks of T7, 0.07 % of what the whole server does meanwhile. For the 1,089 chunks of T8 they are 7 to 9 ms of processor time, 1.3 ms in the fullest tick. But 64 a tick took 15 ticks, 0.7 s in which the plot was not free.
- **Changed: 256 chunks a tick get their mark,** so T8 should wait about 5 ticks for them (calculated from the number of chunks, not measured by itself). T7 still waits one or two ticks.
- **Our share of a tick** during T8: 10.1 to 10.6 ms of processor time in the longest slice, with `max-iteration-time` at 10. On the clock 10.2 to 10.5 ms in the median, 20 to 31 ms at P99, which is waiting for a core. The limit is overrun by the end of the piece of work in hand.
- **T11:** all memory of the plugin at the peak of T8, tables and plots included, was at most 56.4 MB old and 56.1 MB new. The server grew by 107 to 156 MiB per run.

**Memory at rest** (massif, all of the plugin):

| | Old | New |
|---|---|---|
| **T1** No area | 3.11 MB | 3.17 MB, after the change below 0.54 MB |
| One empty area | not measured | 1.90 MB, after the change |
| **T13** 100,000 plots, more than without | 27.4 MB | 27.4 MB |

- **T1 was 1.75 MB on beta.39** (0.1.0). Of the 3.17 MB, 1.00 MB were the tables of all blocks and 0.86 MB the pages for SoulPanel, both made at the start whether somebody needed them or not.
- **Changed: the pages are put together at the first question for them** (SoulKit). That question takes about 2 ms longer, once.
- **Changed: the tables are read with the first area.** With an area in the settings that is at the start, as before. The commands that make the first one, and `/plot import`, read them beside the game before they go on. Only a world that another plugin makes with our generator while the server runs reads them on the server's thread, about 50 ms, once; no event handler ever does.

**Sets of permissions:** a player who joins with all three costs 0.22 million instructions, with `basic` alone 0.09 million, without any 0.01 million. This runs in the background, and the whole join takes 226 to 252 million. In memory the server needs 26 KiB more per player with all three (200 players, measured once), and the plugin about 2 kB, below what could be measured safely.

**Still open,** because it needs a quiet machine: the times of T4 against 0.3 and 1 µs, T7 and T8 against their seconds, and the length of whole ticks.

---

## 14. Risks

| Risk | Effect | What we do |
|---|---|---|
| Three repositories have to fit together (SoulKit, SoulEdit, SoulPlots) | a change waits for two tags | few, planned tags; the lint compares versions; the engine moves to SoulKit if it happens often |
| The engine bends towards SoulEdit's needs | SoulPlots needs exceptions | E2 before any code of ours; the simulated world runs our works in the engine's tests |
| Requirements R1 to R6 are forgotten while SoulGuard is built | breaking changes of the shared crates later | they stand in SoulGuard's plan and at its packages; P1 is done only when they are met |
| The generated ground differs from the original's by one block | visible seams, wrong clearing after moving over | the formula is observed at six widths and with negative ids **[O1]**; the import compares before the first change |
| The two tables of members are read the wrong way round after all | strangers build, friends are locked out | one place in the code, a test with a real file, shown by `-n` |
| Items doubled by moving and swapping | damaged economy of a server | locks for everything that moves items, counting tests at every step |
| `plots.log` is damaged | plots look free | closed instead of free, daily copies, a checksum per line |
| Similarity to the original | legal trouble | only public documentation and observed behaviour; own texts; the lint looks for traces |

---

## 15. Each plot a world of its own (PL27)

State: 2026-12-24, Soulshale `dev` at `aa3295208`. What it does stands in the specification, 16.6. **A plan, not a decision: nothing of it is built.** Statements about Soulshale come from its documentation and from reading its code; **[M2]** marks what was measured (15.3).

### 15.1 In short

1. All such plots are plots of one ordinary area, `*`. Storage, members, flags, limits, expiry, commands and events stay as they are.
2. Only the question "which plot is this block in" has another answer: the world says it, not the coordinates.
3. Only worlds with somebody in them are loaded. An empty one goes after 15 seconds.
4. What changes a whole plot (`clear`, `delete`, `copy`, `backup`) moves or copies the world's folder instead of writing blocks.
5. Soulshale can do this today, with up to 1,024 worlds loaded at the same time.

### 15.2 Plots and worlds

| Part | Change |
|---|---|
| `view::areas` | A loaded world has either areas with a grid, as now, or one plot of `*`: its `AreaNo` and `PlotId`. `here`, `is_same_place` and `Ground` ask that first: one comparison more, no division and no search for the area. T3 to T5 must hold. |
| `View::world_of(area)` | becomes `world_of(area, plot)`, because `*` has many worlds or none. About a dozen places ask it: works, counting, measuring, comparing, exports, `area info`, `debug`. `loaded` names `*` once, not once per world. |
| Kind of area | a third one beside whole and partial, `own worlds`. It has no cells: whoever asks for the box of a plot gets `plot.size`, or nothing and has to say so. |
| `Plots` | unchanged. The order of `auto` is that of the original **[O17]**, the same as for all areas. |
| `blank` | a second, simpler shape: the same column everywhere, or `void`. The generator is ours, `plugin:soulplots:*`, so the layers are settings. |
| `store` | unchanged. A plot of `*` is a line like any other. |

*Alternative: an area per world.* Then lists, limits and `auto` would have to put thousands of areas together again, and an unclaimed plot would have no place in the state.

**Protection.** `soulkit-protect` asks per world for a `Ground`; the one for such a world answers every place with the same plot. Machines, fluids and explosions never cross a border, since there is none. Roads and unowned plots do not occur; an unloaded world asks nothing.

**SoulEdit.** `may_area` answers for the whole box at once, with `plot.size` cut at the border. If a world is unloaded, SoulEdit ends its edits there, and half an edit would stay. `WorldUnload` can be cancelled, so SoulEdit has to cancel it while an edit runs there; SoulPlots tries again later. Undoing something in a world that was unloaded and loaded again has to be tried: the server gives the world a new handle.

**SoulGuard.** For each world that is loaded it reads settings and regions in the background and refuses everything until then. That is a moment on each visit, over before the player arrives if they are sent there after `WorldLoad` and a look at SoulGuard's answer **[A]**. It keeps an entry in memory for each world it has ever seen; for thousands of worlds that has to go when the world goes and has no regions.

### 15.3 What worlds cost on Soulshale

Measured on 2026-12-24 with release beta.38, no plugin, no player, no pause when empty; profile `vanilla`, in which the worlds tick one after another. Test server with 6 cores and otherwise idle; the rows with 20, 100 and 300 worlds ran at the same time. Flat worlds, new, each with the ground around its spawn **[M2]**.

| Extra worlds | Start | Mean tick | Processor time in 15 s | Memory |
|---|---|---|---|---|
| 0 | 0.9 s | 0.1 ms | 0.06 s | 157 MB |
| 20 | 2.7 s | 0.4 ms | 0.12 s | 126 MB |
| 100 | 6.7 s | 1.7 ms | 0.54 s | 285 MB |
| 300 | 15.6 s | 7.9 ms | 2.43 s | 708 MB |

- **A loaded, empty world costs about 16 to 26 µs per tick and 2 MB.** 1,000 of them would take half a tick or more **[A]**.
- **An unloaded world costs disk space only:** about 0.6 MB with the ground around its spawn, less if we give the spawn, because then no chunk is made in advance.
- **Loading all worlds at the start,** as for ordinary areas, is out of the question: about 50 ms each.
- **With `parallel-dimensions`, the default,** each loaded world has a thread of its own. **Not measured:** while 300 worlds were started that way, the test server stopped answering, and it is not known yet why. OW1 measures it in small steps.
- **A player alone in a world** keeps their whole view loaded for themselves. From Soulshale's figure (512 chunks next to each other: 35 MiB) follow about 30 MiB with a view distance of 10 and 12 MiB with 6 **[A]**. 100 players in 100 worlds thus take about 3 GB, in one plot world a fraction. That is the real price of this kind of area, and why there is `own-worlds.view-distance`.

**What the interface offers**

| Need | Soulshale | |
|---|---|---|
| Make or load | `NewWorld::create`, ready in the next global phase, then `WorldLoad`; with a given spawn no chunk is made | in beta.38 |
| Only load | flag `EXISTING` | in beta.38 |
| Unload | `World::unload(save)`; refused with players inside or if a plugin cancels `WorldUnload` | in beta.38 |
| Border, view distance per world | `set_border`, `set_view_distance` | in beta.38 |
| Wait at login | `PLAYER_PRE_LOGIN` runs on a thread that may wait; `PLAYER_SPAWN_LOCATION` then puts the player there | in beta.38 |
| Delete | `World::delete` for a world that is not loaded | since beta.40 |
| More than 1,024 names per run | possible; 1,024 loaded at the same time | after beta.40 |

### 15.4 Loading, unloading, deleting

```mermaid
stateDiagram-v2
    [*] --> Away
    Away --> Coming: somebody wants to go there, a work needs it
    Coming --> Here: WorldLoad
    Coming --> Away: failed, everybody waiting is told
    Here --> Leaving: empty for 15 s, no work, no edit, nobody on the way
    Leaving --> Here: cancelled, or somebody comes
    Leaving --> Away: WorldUnload
    Away --> Shelf: clear, delete
    Shelf --> [*]: backup limit or hours are over
```

- **One keeper** (`plugin/own_worlds`) has a small entry per world that is not away: who is waiting, since when it is empty. An empty server has no entry, and no task runs.
- **Players on their way count as present,** or a world would go under their feet.
- **Bound:** `most-loaded`. While it is reached, worlds in their 15 seconds go at once. Players waiting for a world stand in one queue, and at most two worlds are opened at a time **[A]**.
- **Near the 1,024 names** the console warns once; after that the answer to a visit says that the server has to be restarted. No other trick: worlds under changing names would give players, SoulGuard and SoulEdit wrong places.

**Clear and delete**

1. The change and the work go into `plots.log` in one line, as always (7.2). From here on nobody gets in.
2. Players are sent out; the world is unloaded, with saving, because it becomes the backup.
3. Its folder is renamed into `plugins/soulplots/backups/*/<X>_<Z>/<time>`: one step on the same disk, however large it is. On another disk it is copied first.
4. The work is crossed off. The world is made anew when somebody goes there.

| Crash | What is there afterwards |
|---|---|
| after 1 | the work begins again; the world is whole |
| after 2 | the same |
| after 3 | no folder, the work finds nothing to do and is crossed off |
| **later** | **Open:** Soulshale writes the last changes of all worlds into one journal and replays it after a crash. Whether that can bring back parts of a folder already moved is what OW1 tries, and what `World::delete` settles for deleting |

- **Copy, move, swap:** unload, then copy or rename folders. The world's own id (`metadata.dat`, `uid.dat`) must not be copied, or the server refuses the second world. Beings in the copy need new ids, as in 7.2; until OW1 has shown how, `copy` leaves them out **[A]**.
- **Claiming** writes the plot first and makes the world afterwards. After a crash in between, the first visit makes it.
- **Disk:** a player can fly and make chunks without end. `plot.size` stops that; it is off by default, as in the original, and named among the stricter settings.

**Joining:** the plot somebody leaves the game in is noted in their data (8.4). At the next login the world is asked for and waited for at most 5 seconds on the login's own thread, no tick waits. Then `PLAYER_SPAWN_LOCATION` names the place, or the main world's spawn.

### 15.5 Native and WASM

- **Native** has everything.
- **WASM** could do without a generator of its own, because Soulshale's `flat` and `void` would nearly do. But it cannot touch the folders of worlds, so there would be no `clear` and no `delete`. `World::delete` closes half of that; the settings of the ground need gap 8. Until then the setting is refused there with that reason. One switch at compile time, as for plot worlds (`generator::IS_POSSIBLE`).

### 15.6 Targets

| | Target |
|---|---|
| **T17** Setting off | nothing: no handler, no entry, no comparison beyond the one in 15.2 |
| **T18** 100,000 such plots, nobody online | as T2 and T13; no world loaded |
| **T19** From `/plot auto` or `/plot home` until the player stands there | below 1 s; no tick longer than 50 ms because of it |
| **T20** Load and unload 1,000 worlds one after the other | memory afterwards at most 5 % above that before |
| **T21** 100 players in 100 worlds | tick time and memory stated beside 100 players in one plot world |
| **T22** Clear, whatever was built | below 1 s after the world is unloaded |

### 15.7 Packages

| Package | Goal, files | Needs | Test cases |
|---|---|---|---|
| **OW1** Trial | throwaway plugin. How long do opening and unloading hold up the server, empty and with 500 changed chunks? T20. 25, 50, 100, 200 worlds with threads of their own, on a machine nobody else needs. Crash after a folder was moved. Folder copied with beings. Waiting in `PLAYER_PRE_LOGIN` | beta.38 | the questions themselves |
| **OW2** State | `core/view/areas.rs`, `decide`, `visit`, `settings/worlds.rs`, `blank`; all callers of `world_of` | beta.38, OW1 | every place of a world is the same plot; with `plot.size` beyond it nothing; two worlds of `*`, one unloaded; T3 to T5 before and after |
| **OW3** Keeper | `plugin/own_worlds/`, `travel`, `generator`, `borders`; settings `own-worlds.*`; claims these worlds from SoulWorlds (`soulplots:soulworlds`, its `docs/api.md`) | OW2 | visit an unloaded world; two at the same moment; unload while somebody is on the way; `most-loaded` with and without players in all of them; loading fails; join after leaving in a plot, in a deleted one, in one that fails to load |
| **OW4** Commands | `commands/{claim,find,member,merge,ground,setup}`: ids, reasons for refusals, sending out | OW2, beside OW3 | each row of the table in 16.6; no plot of `*` reaches code that asks for corners |
| **OW5** Folders | `plugin/own_worlds/shelf`, `core/work`: `clear`, `delete`, `copy`, `move`, `swap`, `backup`, limits and hours | OW3; `World::delete` makes it simpler | cut off after each step of 15.4; backup and back; another disk; folder in use; items counted before and after |
| **OW6** Setup and import | `/plot setup`, worlds brought in, `core/import`: section `'*'`, names `X_Z` and `X.Z` | OW4 | data written by the original in this mode; a world with ground of its own keeps it |
| **OW7** Neighbours | SoulEdit: `WorldUnload` cancelled while an edit runs, undo after loading again. SoulGuard: forgets worlds that are gone | OW3; each in its own repository | an edit runs, the player leaves the world; 1,000 worlds come and go, SoulGuard's memory stays |
| **OW8** Measurements and documentation | T17 to T22, `for-operators.md`: memory per player, `view-distance`, `plot.size` | all | |

```mermaid
flowchart LR
    OW1["OW1 Trial"] --> OW2["OW2 State"]
    OW2 --> OW3["OW3 Keeper"] --> OW5["OW5 Folders"] --> OW8["OW8 Release"]
    OW2 --> OW4["OW4 Commands"] --> OW6["OW6 Setup, import"] --> OW8
    OW3 --> OW7["OW7 Neighbours"] --> OW8
```

**On beta.38:** OW1 to OW7 can be built and tried. **Newer Soulshale:** the release needs gap 17 if OW1 shows that ticks are held up.

### 15.8 Is it worth it?

- **For:** a server that uses it cannot move over otherwise. Most of SoulPlots is ready for it.
- **Against:** few seem to use it: the original does not explain it, and in its present version a `clear` with default settings ends the server **[O17]**. Each player alone in a world costs many times the memory. 
- **There is another way for "everybody a world of their own":** Soulshale's proxy has personal worlds (`/world`), each a small server started when needed. It has no plots, flags or ratings, but does what most such servers want.

***Proposal:*** do not build it now. Begin with OW1 once somebody asks for this kind of area.

### 15.9 Open assumptions

| Assumption | Confirmed by |
|---|---|
| Opening and unloading a small world holds up a tick by less than 50 ms | OW1; otherwise gap 17 |
| A folder that was moved stays gone after a crash | OW1; for deleting `World::delete` |
| Memory of an unloaded world is given back | OW1, T20 |
| SoulGuard has read the files of a world before the player arrives | OW3 |
| Undo works in a world that was loaded again | OW7 |

---

## 16. The interface for other plugins (PL25)

*State: 2026-12-24. All packages (16.6) are built. The [reference for authors](api.md) is written from the code and says what there is; "As built" says where it differs from what was planned.* Names, versions, encoding, refusals, orders, extensions, crates and settings are the same for all plugins of this project: [SoulKit, section 13](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#13-interfaces-for-other-plugins). Here is what SoulPlots offers with them.

### 16.1 What plugins use of the original

From PlotSquared's public documentation ([API](https://intellectualsites.gitbook.io/plotsquared/api/api-documentation), [flags](https://intellectualsites.gitbook.io/plotsquared/api/flag-api), [reference of the interface](https://intellectualsites.github.io/plotsquared-javadocs/core/com/plotsquared/core/PlotAPI.html)) and the plugins section 22.4 of the specification names (HoloPlots, Plot2Dynmap, PlotHider). How often each is used is our estimate **[A]**.

| Use | How often | With SoulPlots |
|---|---|---|
| Which plot is here, who owns it, who belongs to it: shops, pets, holograms | very | `plots.at`, `plot.get`; may somebody build: `services::may` |
| Enter and leave, claim, delete, merge, flags: hear it or stop it | very | there: the events `soulplots:*` |
| All plots, all of a player: maps, menus | often | `plots.list` |
| Add, trust, deny, remove people; owner | often | `plot.change` |
| Read and set flags | often | `flags.at`, `plot.change` |
| Flags of their own, also hidden ones as a place for data | sometimes | extension (16.4) |
| Claim for a player, `/plot auto` from a menu | sometimes | `plot.claim` |
| Clear, delete, merge, paste a schematic | sometimes | `plot.work` |
| Teleport to a plot | sometimes | `/plot visit` through the server; a function later |
| Own kinds of areas and generators | rare | no: an area is a section in `worlds.toml` |
| Block queue, chunk manager, schematic handler | rare, for work on blocks | SoulEdit's interface |

### 16.2 Functions

API `soulplots`, version 1.2. The events with fields came with 1.1; versions, `plots.saved` and `soulplots:saved` with 1.2. A plot is named by `area` and `plot` (`3;-2`); any part of a merged plot stands for the whole.

| Function | Request | Answer |
|---|---|---|
| `plots.at` (open) | `world`, `at` or `places`: up to 1,000 | `place` or `places` with `area`, `plot`, `on` (`plot`, `road`), `owned`; nothing outside of areas |
| `flags.at` (open) | `flags`, and `world`, `at`, or `area`, `plot` | the value of each flag for this plot as text, the default of the area included |
| `areas.list` | | names, worlds, kind, sizes, heights, the first and last plot there can be, how many have an owner |
| `plot.get` | `area`, `plot` | everything the event `soulplots:plot` has, as fields, and the box of each part; also for a plot without an owner |
| `plots.list` | `area`, `owner`, `member`, `after`, `count`, `only` | a page of plots |
| `player.limit` | `player`, `area` | how many plots the player has and may have, and grants; `offline` if they are not in the game |
| **`plot.change`** | `area`, `plot`; `flags` (text or `null`), `trust`, `add`, `deny`, `remove`, `alias`, `home`, `owner` | what has changed, or a refusal with `field`: which of the fields is to blame |
| **`plots.saved`** (1.2) | `plots`: up to 1,000, with versions | for each one `saved`, `waiting`, `failed` or `different`; `all` and `text` for the file |
| **`plot.claim`** | `player`, `area`; `plot`, or `auto` with `x` and `z`; `free` | `plot`, `paying`; or `exists`, `limit`, `no-money`, `refused-by-plugin` |
| **`plot.work`** (order) | `id`, `area`, `plot`, `work` and what it needs | `end` if the order is over already |
| `work.get` | `id` | `state`: `waiting`, `running`, `failing` with the reason and the time of the next try, `ended` with the end |

**Works:** `clear`, `delete`, `merge` (`way`), `unlink`, `copy`, `move`, `swap` (`to`), `paste` (`schematic`), `set` (`component`, `blocks`), `biome`. They are exactly those of section 7, with their locks, backups and repetition after a crash.

- **A claim follows the rules of `/plot claim`:** limit, price, one plot after the other. `free = true` leaves limit and price away.
- **Money:** `plot.claim` pays through the same ledger as the command (7.6), after the answer: "As built (SP3)" in 16.5. No function pays anything back.
- **Everything goes the one way changes go already:** first `soulplots:ask`, which other plugins can refuse, then the change, then `soulplots:plot`. Both get a key `by` with the id of the calling plugin, and `player` stays empty unless the call names one. The calling plugin itself does not hear the question it has caused.
- **The end of an order** is the event `soulplots:done` with `id`, `plugin`, `end`, `text`, `work`, `area` and `plot`. `soulplots:ground` stays what it is, the news of every work for everybody.
- **The id of an order is written down with the work,** so that `work.get` still knows it after a crash. A work that cannot write its files goes on trying (7.2); it is `failing`, not ended.
- **A plot in work** answers changes of its data as for a command.

**Versions** (1.2) have the form of [SoulKit, 13.17](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#1317-versions-and-whether-a-change-is-saved), which also says why they are made of the content and why saving is asked with them.

- **What is other than in SoulGuard:** `plot.change` is about one plot, so `expects` stands in the request itself and a conflict has no `index`; the answer has the one plot in a list all the same, which `plots.saved` takes as it is. One file has the plots of all areas, so `plots.saved` and `soulplots:saved` name none. Nobody is told as `file`, because `plots.log` is not read again while its plots count.
- **`foreign/values.rs`** is the only place that says what a value of a plot is and how it looks: answers, versions and conflicts come from it. A flag of another plugin has the same version before its plugin is there, since its text is kept as it is told. `flags` has only those that `plot.get` tells: neither hidden ones nor those nobody has described.
- **Compared twice:** before other plugins are asked, so that nobody is asked about what will not happen, and under the lock of the change, where nothing can slip in between. A mismatch takes the state along (a copy of a few pointers); what the refusal says is put together afterwards, without the lock.
- **`changers.rs`** notes for each change which values are different and who it was, by each id of a plot, as merging makes two plots one. A change of more than 1,000 plots makes it forget everything. It rests until a call asks for versions.
- **`Store::written`** has the plots as the file has them and why the last attempt has failed. Whoever writes the file locks it only to put the new state in, so `plots.saved` can ask it on any thread. The memory is shared with the plots in force. If somebody else has changed the file, nothing counts as saved until the new one is whole.
- **Homes are read to the last digit** (`float_roundtrip` of `serde_json`), or their version could be another one after a start.

**Later, each as an addition:** clusters, comments, ratings, teleporting, making areas, limits that a plugin decides instead of permissions.

### 16.3 What is not offered

- **No blocks.** Whoever wants to build on plots gives the edit to SoulEdit with `player`; the plots protect themselves.
- **No generators.** What the ground of an area is stands in one place, from which clearing and unlinking make it again (6). A foreign generator would have to answer for every block for ever.
- **No answers of the protection by plugins.** `soulplots:ask` refuses, permissions and flags permit.

### 16.4 Flags of other plugins

An extension `my-shop:soulplots`, version 1.0, with `describe`: `flags`, each with `name`, `kind`, `default`, `help`, `hidden`. Kinds in the first version: `switch`, `whole`, `decimal`, `text`, `words`, `blocks`.

- **They are flags like ours:** `/plot flag`, suggestions, `/plot info`, placeholders, defaults of an area in `worlds.toml`, permissions `soulplots.set.flag.<flag>`.
- **`hidden`** flags are for data that a plugin keeps with a plot. They appear nowhere, no command sets them, and they go with the plot when it is deleted. At most 32 KiB for a plot.
- **Two plots become one:** as with ours; lists are joined, otherwise the value of the plot that takes in the other one stays.
- **Unknown again,** because the plugin is gone: the value stays in the file and comes back with the plugin.
- **They lie behind the pointer `More`** (3.1), away from what a decision reads, so they cost nothing there.

As built (SP1):

- **A value is always kept as text** and read by the table each time (`AnyFlag`). Nothing has to be changed when a plugin comes or goes, and a value that does not fit any more, because the plugin has given its flag another kind, is passed over: what the area says counts then, or the default.
- **The 32 KiB are for all values** of such flags of a plot together, because nobody knows which ones are hidden while their plugin is gone. What a file has, or two plots together, is never cut; only more is refused.
- **Lists of ours are not joined** when two plots become one, as before; those of other plugins are, if somebody describes them at that moment.
- **Each part of a merged plot keeps them** when it is taken apart, and a copy has them as well, as with our flags.
- **There is no `category`:** `/plot flag list` sorts by kind of value. It could be added later as a field that may be missing.
- **A flag stays described** until the server stops, also if its plugin stops before. A plugin that describes its flags again replaces its own.

As built (SP5):

- **SoulPlots looks for such plugins in `enable`, before the plots are read,** so that the console names no flag of an area as unknown that is known a moment later. The WASM build needs WebAssembly layer 0.1.5 for it. After `/plot reload` those are asked again that had no good answer.
- **Nothing is read again when flags come,** as values are text all the time. Only the settings of areas are looked through once more: a value that does not fit the new flag is named on the console.
- **What is wrong with a flag** is one line, once for each plugin, however often it is asked.

### 16.5 The way through the code

| Part | Holds |
|---|---|
| `crates/soulplots-api` | requests, answers, `Plot`, the events, a function for each call; `Flag<T>`, a flag of a plugin's own with the type of its values, and `add_flags`. Its test writes `docs/api.md` |
| `soulplots-commands/src/foreign/` | without a server: what a call may do, through the same functions as the commands |
| `soulplots-commands/src/foreign/behalf.rs` | a plugin in the name of a player: the commands themselves, without the permissions only admins have |
| `soulplots/src/foreign/agents/` | the functions for AI agents, `soulplots:tools`, by [SoulKit's agreement](https://github.com/hthoene/SoulKit/blob/main/docs/tools.md): for the server through the functions here, for a player through `behalf`; the work a command has begun becomes an order afterwards |
| `soulplots-core/src/flag/foreign.rs` | the table of foreign flags; values in `More` |
| `soulplots-core/src/outside/authors.rs` | which plugin has changed a plot, for the key `by` |
| `soulplots-core/src/work/record.rs` | the id of the order in the line of a work |
| `soulplots-core/src/work/ended.rs` | how orders have ended |
| `soulplots/src/changers.rs` | who has changed which value |
| `soulplots/src/foreign/page/` | the pages for a panel, `soulplots:panel`, by [SoulKit's agreement](https://github.com/hthoene/SoulKit/blob/main/docs/panel.md): plots are changed by the commands themselves through `behalf`, on a copy that counts only if all of them agree; works begin as orders and are over once their end is on the disk; settings and areas change through `files` |
| `soulplots/src/foreign/` | `mod`: the functions and what they are offered with. `here`: a place. `list`: areas and plots. `change`: claiming and changing. `values`: the values of a plot and their versions. `saved`: whether they are on the disk. `caller`: the server as the functions of the commands see it. `orders`: works and their ends. `flags`: takes in the flags of others |

As built (SP2), `soulplots_commands::foreign` has `claim`, `change` and `work`:

- **They call the same functions as the commands**, with the plugin in place of the sender (`By`). All permissions count as given, but for a claim that is not free: there limit and price are those of the player, who has to be in the game.
- **`Reply::Later`** holds what waits for a file, a payment or a schematic. It must run off the tick.
- **A refusal has a word** beside the text a command would say; one table assigns them (`foreign/reply.rs`). Besides those of SoulKit there are `busy`, `changed`, `no-money`, `not-invited`, `no-room`, `not-ready`, `unfit` and `failed`.
- **A change is one step.** Others are asked once for each thing that would be different: `flag`, `owner`, `remove`, `trust`, `add`, `deny`; not about name, home and hidden flags.
- **An order gets its number in the step that begins its work.** The same one again is answered with that work or its end.
- **Giving a plot to nobody** is no change, but the work `delete`. `merge` joins only plots of the same owners.

As built (SP3), with the reasons where it differs from what was planned:

- **A claim that costs money answers before it is paid,** with `paying = true`. A payment is on the disk before any money moves (7.6), and no function waits for a disk ([SoulKit, 13](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#13-interfaces-for-other-plugins)). Limit, money and other plugins have allowed the claim by then; the rest runs off the tick, as for the command. `soulplots:plot` tells that the plot is claimed. If it fails after all, the money goes back and the log says why.
- **`plots.list` goes on by the numbers plots have in memory,** not by their ids. So nothing is sorted, and a part costs what it holds. A plot that is there all the time is never left out, whatever is claimed meanwhile. The mark `next` counts until the plots are read again.
- **Areas whose plots are not read,** or whose file is broken, refuse with `closed`. Lists leave them out, and `areas.list` says it with `open`.
- **Hidden flags** of other plugins are told by `flags.at` to whoever knows the name, and never by `plot.get` or `plots.list`.
- **`boxes` are the parts of a plot** without heights and without the former road between them. Heights are the same in a whole area.
- **Functions that change nothing may be called from a handler of `soulplots:ask`,** those that change something answer `BUSY` there: the change that asks is not over yet. In the WASM build all of them answer `BUSY`, because Soulshale lets nobody into a sandbox twice.

As built (SP4), with the reasons where it differs from what was planned:

- **The plots are the list of orders.** An order is open as long as its work is noted, and the step that settles or gives up the work writes its end: one line, so a crash leaves either the open work or the end. The list SoulKit has for orders lives in memory and would be a second truth here; only its way of telling an end is used.
- **Ends are the kind `orders` in `plots.log`** (8.2), the last 1,024 of each plugin. So `work.get` and the same id again are answered after a restart as before it.
- **`soulplots:done` is told when the end is on the disk,** not when the ground is done: what has been told cannot be taken back by a crash. If the server ends between the two, nobody is told, and the plugin asks `work.get` at its start. For `copy`, `move` and `swap` that is once the ground is on the disk as well.
- **A work that is over can run once more** after a crash, for chunks the world had not saved (7.2). That belongs to the work and tells nothing again.
- **Ends are `done` and `failed`.** There is none for a server that stops, as with SoulEdit's edits: works go on after the start. `failed` has changed nothing.
- **`paste` fails later than the others,** because its file is read after the answer. Until then the order is only in memory. A crash forgets it before anything has changed, as it forgets everything of the last half second.
- **`api.max-open-orders` counts works that are noted and files being read.** Calls at the same moment from several threads can go one over it.
- **A copy a plugin orders** belongs to the owners of the original, as there is no player who could be the owner.

As built (SP6):

- **Events go out through `BothForms` of SoulKit** (`events.publish`), so the server vouches for SoulPlots as their source, and the crate hears only genuine ones. Each has two names, `soulplots:plot` with lines and `soulplots:plot-fields` with fields (1.1), after [SoulKit, 13.5](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#135-encoding). The fields come from the lines, so there is one place that says what an event tells. `soulplots:ask` goes to the listeners with lines first; if one of them cancels it, that is decided.
- **Without a listener nothing is prepared:** no comparison of old and new plots, no text, no question about a teleport. A call that goes on in the background waits for no tick then.
- **`by` belongs to the plot, not to the event as a whole.** Changes that meet are told as one comparison, whoever makes them. So the step in which a plugin changes something notes which plots it was (`Authors`), under a number that goes along with the state, and whoever tells takes out what the state has. This is done only while somebody listens to `soulplots:plot`.
- **`soulplots:ground` has `by`, too,** which was not planned: the plugin stands with the work already.
- **Events of clusters have none,** since no function changes clusters.

### 16.6 Work packages

| Package | Holds | Needs |
|---|---|---|
| **SP1** Foreign flags, *done* | table, values, files, hidden ones, merging | nothing, works on beta.38 |
| **SP2** Changes without a sender, *done* | claiming, changing and works for a plugin instead of a player; the id in the line | nothing, works on beta.38 |
| **SP3** Reading and changing, *done* | the crate, all of 16.2 but `plot.work` | AP3 of SoulKit, SP2 |
| **SP4** Works, *done* | `plot.work`, `work.get`, `soulplots:done` | SP3 |
| **SP5** Extension, *done* | `describe` | SP1, SP3 |
| **SP6** Events, *done* | `crossed` as soon as somebody listens (`plot-crossing-events` is gone, and a file that still has it gets a note), `events.publish`, key `by` | `LineEvent` of SoulKit |

**Test cases**

- **SP1:** a value before, with and after its plugin; merging and unlinking; 32 KiB and one byte more; deleting a plot leaves nothing; memory of a plot without such flags stays at 249 bytes.
- **SP2:** two claims for one plot at the same moment; limit and price with and without `free`; refused by `soulplots:ask`: no money moved; the server is stopped between payment and claim.
- **SP3:** each part of a merged plot answers the same; roads, crossings, outside; 100,000 plots in pages while others are claimed; a handler of `soulplots:ask` that asks `plot.get`.
- **SP4:** each work once with a crash in the middle: the order ends once, no item doubled or lost; the same id again after the restart; a plot already in work.
- **SP5, SP6:** as SG4 and SG5 of SoulGuard's plan.
