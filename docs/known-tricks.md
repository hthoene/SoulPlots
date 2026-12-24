# Known tricks on plots

How players got around plots, and what SoulPlots does about each. Collected on 2026-12-23 from public reports about PlotSquared and its release notes, in our own words. Tricks that work against any protection (TNT cannons, hopper minecarts, wind charges, doubling items by a refusal and so on) are in [SoulGuard's list](https://github.com/hthoene/SoulGuard/blob/main/docs/known-tricks.md). They are met by the same shared code, and mostly more simply here: **a thing acts only inside its own plot** (section 6), whoever set it off.

"§" is a section of the [specification](specification.md). "Seen" is the number of the issue and its year; most of them the original has fixed since. **Stopped** means by default; **setting** and **flag** are listed together in §20.4.

## 1. The tricks

### Edge, wall and road

| # | Trick | Seen | Answer |
|---|---|---|---|
| 1 | Pistons pull or push the wall away, with slime, too | [1483], [1283], 2016; [2103], 2018; [3716], 2022, open | Stopped, §6: every moved block is asked, not only the piston. *What a piston pulls, Soulshale names only from the release after beta.38 on* |
| 2 | Place pistons that are extended already or have no head | [1484], 2016; [2729], 2020 | Stopped, §6. Headless pistons: Soulshale's `exploits.headless-pistons`, off in its default profile |
| 3 | Bed, door or double chest with one half on the wall | [3483], 2022 | Stopped, §5 |
| 4 | Pour water into a slab or fence of the wall | [4639], 2025 | Stopped, §5 |
| 5 | Dispenser throws water or lava over the wall | [1950], 2018 | Stopped, §6 |
| 6 | Choose water as border or wall, so that it runs onto the road | [2598], 2019; [4925], 2026, open | Stopped, §6: on the road fluids stand still |
| 7 | With narrow roads: grow moss across, make stone from fluids below the building height | [3582], 2022 | Stopped, §6 |
| 8 | Trees grow over the edge | [585], 2015; [1480], 2016 | Stopped, §6 |
| 9 | TNT at the edge breaks the road | [1462], 2016 | Stopped, §6 |
| 10 | A wither breaks the wall, and its blocks drop | [4049], 2023 | Stopped, §6 |
| 11 | Hang or place frames and armour stands on the wall | [870], 2016 | Stopped: the wall belongs to the road. On its inner side they stand in the plot and count for its caps, §7.3 |
| 12 | Send minecarts or boats into the neighbour's plot | [1633], 2017 | Stopped, §6 |
| 13 | Leave minecarts with hoppers, chests, TNT on the road, which cleaning forgets | [4462], 2024 | `kill-road-vehicles` means every kind, §17.7 |
| 14 | Tree and brush commands of other plugins write over road and plots | [2153], 2018; [3009], 2021 | Stopped if the plugin breaks and places as the player or asks Soulshale's contract, §22.1; one that sets blocks directly is not seen by anybody. SoulEdit asks |

### Merged plots

| # | Trick | Seen | Answer |
|---|---|---|---|
| 15 | Things on the former road do not count for the caps | [4338], 2024 | Stopped, §7.3: a merged plot is one |
| 16 | The reverse: pistons on the former road stand still | [4232], 2023 | Works, §6 |
| 17 | Use the time while plots are cleared, merged or unlinked: pistons, TNT, building | our own thought | Stopped, §2.8: the plot is closed while work runs on it |

### Being a guest

| # | Trick | Seen | Answer |
|---|---|---|---|
| 18 | Empty a bucket on a block that `use` allows | [4851], 2026 | Stopped, §5 |
| 19 | Open containers with food in the hand while sneaking | [945], 2016 | Stopped, §5 |
| 20 | Fill, empty or evaporate cauldrons | [1346], 2016; [3034], 2021 | Stopped, §5 |
| 21 | Put banners and flower pots where building is not allowed | [1109], 2016 | Stopped, §5 |
| 22 | Edit signs that `use` opens for shops | [4137], 2023 | Stopped, §5: only `edit-sign` permits it |
| 23 | Spawn eggs aimed at water; eggs from dispensers | [2245], 2019; [205], 2015 | Stopped, §5, §6 |
| 24 | Shoot frames and armour stands | [432], 2015; [1417], 2016 | Stopped, §5: `projectiles`, and at the hit the flag for breaking |
| 25 | TNT minecarts blow up things although explosions are off | [3837], 2022 | Stopped, §6 |
| 26 | Push minecarts by walking into them | [3552], 2022, open | Setting `strict.pushing-vehicles` |
| 27 | Pour water and lava on plots marked as done | [2205], 2018 | Stopped for guests; the owner may go on building, as in the original [O13] |
| 28 | Copper golems, jukeboxes under chests, sulfur cubes, cushions (1.21.9 to 26.4) | SoulGuard's list | As a hopper, TNT and an armour stand, §5, §6. Golem and jukebox wait for events of Soulshale |

### Getting in and slowing down

| # | Trick | Seen | Answer |
|---|---|---|---|
| 29 | Leave inside, be denied, join again | [3070], 2021 | Stopped, §8 |
| 30 | Get onto a vehicle or pet inside, or ride in | [1297], 2016; [3008], 2021, open | Stopped, §6, §8 |
| 31 | Come as a spectator | [861], 2016 | Stopped, §6 |
| 32 | Teleport in from another world | [3782], 2022 | Stopped, §6 |
| 33 | Slip through half blocks at the edge | [1305], 2016 | Stopped, §8: asked is the block the feet are in |
| 34 | Let beings flow in with water to pass the caps | [2063], 2018 | Stopped, §7.3 |

## 2. What this changed

Missing in the specification before: 3, 4, 6, 18 to 20, 23, 25, 29 (joining and respawning), 30 (getting on and off), 34, the new things in 28, and the list of switches in §20.4. Settled already: the rest.

**For the server test:** each line answered "Stopped" is one case, tried by a guest or a denied player, with the same action on an own plot as control. 1 to 10 need roads of 1 and 6 blocks and a merged plot as well.

**One by one:** `scripts/server.py tricks` tries SoulGuard's cases of the general tricks (`scripts/trial_tricks.py` says which make no sense on plots and why) and those of this list they do not contain (`scripts/tricks_of_plots.py`): 2, 3, 6, 7, 10, 11, 12, 19, 21, 22, 34. A guest or denied player does each act at the border of somebody else's plot, and the same inside an own merged plot as control. Whatever reaches over an edge is tried without a road and with roads of 1 and 6 blocks. On 2026-12-24, 345 lines per build, native and as WASM: none without the expected answer. Found and mended by it: TNT, fireballs and wither skulls flying in from another plot blew up blocks where `explosion` is on, and bone meal did nothing near the bottom of the world.

**Still open there**, and shown as known by the script:

| What | Waits for |
|---|---|
| Pistons left extended with the head beyond the border, or without a head, remove a block there (2) | SoulKit after 0.4.1; tried with it, stopped |
| On one's own plot, too, an end crystal does not hurt boats and one's own firework does not hurt beings | the same |
| A sticky piston pulls blocks out (1); a wooden button is pressed by an arrow; wind charges and maces push beings; a dragon breaks blocks; brittle ice breaks below a player | events of Soulshale after beta.38 or still missing |
| Burning beings put out in a cauldron, and fire charges of dispensers against frames and minecarts, do nothing on one's own plot either | Soulshale names nobody behind them |

**Not on a server:** 14 except with SoulEdit (`trial_neighbour.py`), and 17, building and pistons while work runs on a plot, only in unit tests.

**Tried before that** (1 to 28): `scripts/trial_players.py` and `scripts/trial_flags.py` on a real server, native and as WASM: 1 (pushing), 3 to 6, 9, 15, 16, 18, 20, 23 (dispenser), 25. Unit tests of the core, there with roads of 0, 1 and 4 blocks: 1, 2, 5, 7 to 10, 12, 15, 16, and the rules behind 11, 18 to 24, 26 to 28.

**29 to 33:** `scripts/trial_visit.py`, native and as WASM: denied while away and while standing there, coming back to life (29); riding in on a horse and getting off (30, as far as Soulshale tells); spectators (31); from the Nether (32). Walking up to the edge asks for the block of the feet (33); unit tests of `visit`.

[205]: https://github.com/IntellectualSites/PlotSquared/issues/205
[432]: https://github.com/IntellectualSites/PlotSquared/issues/432
[585]: https://github.com/IntellectualSites/PlotSquared/issues/585
[861]: https://github.com/IntellectualSites/PlotSquared/issues/861
[870]: https://github.com/IntellectualSites/PlotSquared/issues/870
[945]: https://github.com/IntellectualSites/PlotSquared/issues/945
[1109]: https://github.com/IntellectualSites/PlotSquared/issues/1109
[1283]: https://github.com/IntellectualSites/PlotSquared/issues/1283
[1297]: https://github.com/IntellectualSites/PlotSquared/issues/1297
[1305]: https://github.com/IntellectualSites/PlotSquared/issues/1305
[1346]: https://github.com/IntellectualSites/PlotSquared/issues/1346
[1417]: https://github.com/IntellectualSites/PlotSquared/issues/1417
[1462]: https://github.com/IntellectualSites/PlotSquared/issues/1462
[1480]: https://github.com/IntellectualSites/PlotSquared/issues/1480
[1483]: https://github.com/IntellectualSites/PlotSquared/issues/1483
[1484]: https://github.com/IntellectualSites/PlotSquared/issues/1484
[1633]: https://github.com/IntellectualSites/PlotSquared/issues/1633
[1950]: https://github.com/IntellectualSites/PlotSquared/issues/1950
[2063]: https://github.com/IntellectualSites/PlotSquared/issues/2063
[2103]: https://github.com/IntellectualSites/PlotSquared/issues/2103
[2153]: https://github.com/IntellectualSites/PlotSquared/issues/2153
[2205]: https://github.com/IntellectualSites/PlotSquared/issues/2205
[2245]: https://github.com/IntellectualSites/PlotSquared/issues/2245
[2598]: https://github.com/IntellectualSites/PlotSquared/issues/2598
[2729]: https://github.com/IntellectualSites/PlotSquared/issues/2729
[3008]: https://github.com/IntellectualSites/PlotSquared/issues/3008
[3009]: https://github.com/IntellectualSites/PlotSquared/issues/3009
[3034]: https://github.com/IntellectualSites/PlotSquared/issues/3034
[3070]: https://github.com/IntellectualSites/PlotSquared/issues/3070
[3483]: https://github.com/IntellectualSites/PlotSquared/issues/3483
[3552]: https://github.com/IntellectualSites/PlotSquared/issues/3552
[3582]: https://github.com/IntellectualSites/PlotSquared/issues/3582
[3716]: https://github.com/IntellectualSites/PlotSquared/issues/3716
[3782]: https://github.com/IntellectualSites/PlotSquared/issues/3782
[3837]: https://github.com/IntellectualSites/PlotSquared/issues/3837
[4049]: https://github.com/IntellectualSites/PlotSquared/issues/4049
[4137]: https://github.com/IntellectualSites/PlotSquared/issues/4137
[4232]: https://github.com/IntellectualSites/PlotSquared/issues/4232
[4338]: https://github.com/IntellectualSites/PlotSquared/issues/4338
[4462]: https://github.com/IntellectualSites/PlotSquared/issues/4462
[4639]: https://github.com/IntellectualSites/PlotSquared/issues/4639
[4851]: https://github.com/IntellectualSites/PlotSquared/issues/4851
[4925]: https://github.com/IntellectualSites/PlotSquared/issues/4925
