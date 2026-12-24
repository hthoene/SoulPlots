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
| `soulplots.admin` | operators | All permissions that begin with soulplots.admin |
| `soulplots.admin.build.heightlimit` | operators | Building above and below the heights of the area |
| `soulplots.admin.build.other` | operators | Building on other people's plots |
| `soulplots.admin.build.road` | operators | Building on roads |
| `soulplots.admin.build.unowned` | operators | Building on plots without an owner |
| `soulplots.admin.destroy.groundlevel` | operators | Breaking the lowest layer |
| `soulplots.admin.destroy.other` | operators | Breaking on other people's plots |
| `soulplots.admin.destroy.road` | operators | Breaking on roads |
| `soulplots.admin.destroy.unowned` | operators | Breaking on plots without an owner |
| `soulplots.admin.interact.other` | operators | Using blocks, beings and things on other people's plots |
| `soulplots.admin.interact.road` | operators | Using blocks, beings and things on roads |
| `soulplots.admin.interact.unowned` | operators | Using blocks, beings and things on plots without an owner |
| `soulplots.admin.projectile.other` | operators | Shooting, throwing and fishing on other people's plots |
| `soulplots.admin.projectile.road` | operators | Shooting, throwing and fishing on roads |
| `soulplots.admin.projectile.unowned` | operators | Shooting, throwing and fishing on plots without an owner |
| `soulplots.admin.pve.other` | operators | Hurting beings on other people's plots |
| `soulplots.admin.pve.road` | operators | Hurting beings on roads |
| `soulplots.admin.pve.unowned` | operators | Hurting beings on plots without an owner |
| `soulplots.admin.pvp` | operators | Hurting players where it is off |
| `soulplots.admin.vehicle.break.other` | operators | Breaking boats and minecarts on other people's plots |
| `soulplots.admin.vehicle.break.road` | operators | Breaking boats and minecarts on roads |
| `soulplots.admin.vehicle.break.unowned` | operators | Breaking boats and minecarts on plots without an owner |
| `soulplots.use` | operators | `/plot plugin` |

## Flags

What holds on a plot besides who belongs to it. `true` or `false` is what holds where neither the
plot nor its area says anything.

| Flag | Values | Default | Concerns | Effect |
|---|---|---|---|---|
| `break` | blocks and tags, such as `stone,#signs` | none | strangers | Blocks strangers may break. |
| `place` | blocks and tags, such as `stone,#signs` | none | strangers | Blocks strangers may place. |
| `use` | blocks and tags, such as `stone,#signs` | none | strangers | Blocks strangers may use. |
| `edit-sign` | `true`, `false` | false | strangers | Strangers may write on signs and dye them. |
| `device-interact` | `true`, `false` | false | strangers | Strangers may step on pressure plates. |
| `sculk-sensor-interact` | `true`, `false` | false | strangers | Strangers may set off sculk sensors. |
| `interaction-interact` | `true`, `false` | false | strangers | Strangers may use interaction entities. |
| `lectern-read-book` | `true`, `false` | false | strangers | Strangers may not take books from lecterns, only read them. |
| `hanging-place` | `true`, `false` | false | strangers | Strangers may put up paintings, frames and leash knots. |
| `hanging-break` | `true`, `false` | false | strangers | Strangers may take down paintings, frames and leash knots. |
| `misc-place` | `true`, `false` | false | strangers | Strangers may put down armour stands and the like. |
| `misc-interact` | `true`, `false` | false | strangers | Strangers may use armour stands and the like, and turn what is in a frame. |
| `misc-break` | `true`, `false` | false | strangers | Strangers may break armour stands and the like. |
| `vehicle-place` | `true`, `false` | false | strangers | Strangers may put down boats and minecarts. |
| `vehicle-use` | `true`, `false` | false | strangers | Strangers may use boats and minecarts. |
| `vehicle-break` | `true`, `false` | false | strangers | Strangers may break boats and minecarts. |
| `animal-attack` | `true`, `false` | false | strangers | Strangers may hurt animals. |
| `animal-interact` | `true`, `false` | false | strangers | Strangers may feed, breed, shear and milk animals. |
| `tamed-attack` | `true`, `false` | false | strangers | Strangers may hurt tamed animals. |
| `tamed-interact` | `true`, `false` | false | strangers | Strangers may use tamed animals. |
| `hostile-attack` | `true`, `false` | false | strangers | Strangers may hurt monsters. |
| `hostile-interact` | `true`, `false` | false | strangers | Strangers may use monsters, such as naming them. |
| `villager-interact` | `true`, `false` | false | strangers | Strangers may trade with villagers. |
| `player-interact` | `true`, `false` | false | strangers | Strangers may right-click players. |
| `projectiles` | `true`, `false` | false | strangers | Strangers may shoot and throw. |
| `wind-charge` | `true`, `false` | false | strangers | Strangers may throw wind charges, if they may shoot. |
| `fishing` | `true`, `false` | false | strangers | Strangers may fish. |
| `prevent-creative-copy` | `true`, `false` | false | strangers | Strangers may not copy blocks with their contents. |
| `drop-protection` | `true`, `false` | false | strangers | Strangers may not pick up items. |
| `pvp` | `true`, `false` | false | everybody | Players may hurt each other. |
| `pve` | `true`, `false` | false | everybody | Strangers may hurt beings, and explosions do. |
| `invincible` | `true`, `false` | false | everybody | Players take no damage. |
| `keep-inventory` | `true`, `false` | false | everybody | Nothing is lost on dying. |
| `explosion` | `true`, `false` | false | everybody | Explosions break blocks. |
| `block-burn` | `true`, `false` | false | everybody | Fire destroys blocks. |
| `block-ignition` | `true`, `false` | true | everybody | Fire can be lit. |
| `mob-break` | `true`, `false` | false | everybody | Beings break blocks. |
| `mob-place` | `true`, `false` | false | everybody | Beings place blocks. |
| `entity-change-block` | `true`, `false` | false | everybody | Beings change blocks. |
| `projectile-change-block` | `true`, `false` | false | everybody | What is shot or thrown changes blocks. |
| `tile-drop` | `true`, `false` | true | everybody | Broken blocks drop items. |
| `item-drop` | `true`, `false` | true | everybody | Players may drop items. |
| `instabreak` | `true`, `false` | false | everybody | Blocks break at once in survival. |
| `beacon-effects` | `true`, `false` | true | everybody | Beacons act. |
| `weaving-death-place` | `true`, `false` | false | everybody | Whoever dies with the effect "weaving" leaves cobwebs. |
| `redstone` | `true`, `false` | true | everybody | Redstone works. |
| `disable-physics` | `true`, `false` | false | everybody | Blocks are not updated by their neighbours. |
| `liquid-flow` | `default`, `enabled`, `disabled` | none | everybody | Whether water and lava flow. |
| `crop-grow` | `true`, `false` | true | everybody | Crops grow. |
| `grass-grow` | `true`, `false` | true | everybody | Grass spreads. |
| `kelp-grow` | `true`, `false` | true | everybody | Kelp grows. |
| `mycel-grow` | `true`, `false` | true | everybody | Mycelium spreads. |
| `vine-grow` | `true`, `false` | true | everybody | Vines grow. |
| `concrete-harden` | `true`, `false` | true | everybody | Concrete powder hardens in water. |
| `leaf-decay` | `true`, `false` | true | everybody | Leaves without a tree decay. |
| `copper-oxide` | `true`, `false` | false | everybody | Copper weathers. |
| `coral-dry` | `true`, `false` | false | everybody | Coral dies without water. |
| `soil-dry` | `true`, `false` | false | everybody | Farmland dries. |
| `ice-form` | `true`, `false` | false | everybody | Ice forms. |
| `ice-melt` | `true`, `false` | false | everybody | Ice melts. |
| `snow-form` | `true`, `false` | false | everybody | Snow settles. |
| `snow-melt` | `true`, `false` | true | everybody | Snow melts. |
| `entity-cap` | a whole number | none | everybody | Most beings and things of all kinds. |
| `mob-cap` | a whole number | none | everybody | Most animals, villagers and monsters together. |
| `animal-cap` | a whole number | none | everybody | Most animals and villagers. |
| `hostile-cap` | a whole number | none | everybody | Most monsters. |
| `misc-cap` | a whole number | none | everybody | Most projectiles, hanging and other things. |
| `vehicle-cap` | a whole number | none | everybody | Most boats and minecarts. |
| `greeting` | a text | none | everybody | A message on entering. |
| `farewell` | a text | none | everybody | A message on leaving. |
| `plot-title` | two texts in quotes | none | everybody | The title and the line below it on entering, both in quotes. |
| `titles` | `none`, `true`, `false` | none | everybody | Whether a title is shown on entering; none: as the server's settings say. |
| `notify-enter` | `true`, `false` | false | everybody | Owners are told who comes. |
| `notify-leave` | `true`, `false` | false | everybody | Owners are told who goes. |
| `gamemode` | `survival`, `creative`, `adventure`, `spectator` | none | everybody | The game mode of everybody here. |
| `guest-gamemode` | `survival`, `creative`, `adventure`, `spectator` | none | strangers | The game mode of strangers here. |
| `fly` | `default`, `enabled`, `disabled` | none | everybody | Whether one can fly. |
| `time` | a whole number | none | everybody | The time of day players see. |
| `weather` | `clear`, `rain` | none | everybody | The weather players see. |
| `music` | an item | none | everybody | The disc that is played. |
| `feed` | seconds and an amount, such as `10 1` | none | everybody | Food every so many seconds. |
| `heal` | seconds and an amount, such as `10 1` | none | everybody | Health every so many seconds. |
| `deny-exit` | `true`, `false` | false | everybody | Nobody but owners can leave. |
| `forcefield` | `true`, `false` | false | everybody | Strangers near an owner or a member are pushed away. |
| `untrusted-visit` | `true`, `false` | true | strangers | Strangers may visit by command. |
| `deny-teleport` | `members`, `nonmembers`, `trusted`, `nontrusted`, `nonowners` | none | everybody | Who cannot teleport here. |
| `deny-portals` | `true`, `false` | false | everybody | No portals are made. |
| `deny-portal-travel` | `true`, `false` | false | everybody | Nobody travels through portals. |
| `blocked-cmds` | words with a comma in between | none | strangers | Commands strangers cannot use here. |
| `chat` | `true`, `false` | true | everybody | Plot chat is allowed. |
| `description` | a text | none | everybody | Shown by the command info. |
| `price` | a number | none | everybody | The plot is for sale. |
| `hide-info` | `true`, `false` | false | strangers | Strangers learn nothing from the command info. |
| `no-worldedit` | `true`, `false` | false | everybody | Nobody edits with SoulEdit. |
| `server-plot` | `true`, `false` | false | everybody | The plot belongs to the server. |
| `keep` | `true`, or a time such as `5w3h` | none | everybody | The plot does not expire, for a time or forever. |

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

### `[messages]`

| Setting | Default | What it does |
|---|---|---|
| `repeat-after-ms` | `5000` | After how many thousandths of a second a player who is refused something reads the same text again at the earliest. Another text comes at once. 0: every time. Takes effect after a restart. |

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

## Settings of plot worlds

They are in `plugins/soulplots/worlds.toml`, below the name of the world: `[worlds.plotworld]`, then
`plot.size = 42`, or `[worlds.plotworld.plot]`, then `size = 42`. A world with a mistake in its
settings is not loaded.

### `[plot]`

Blocks are given as one, as several in equal parts ("stone,andesite"), or by weight ("stone:50,andesite:30"). Which one comes where depends only on the place. Chests, signs and other blocks with data stay without it in new chunks, so that a chest cannot be opened.

| Setting | Default | What it does |
|---|---|---|
| `size` | `42` | Blocks along each side of a plot. |
| `height` | `62` | The height of the floor. |
| `filling` | `"minecraft:stone"` | The blocks below the floor. |
| `floor` | `"minecraft:grass_block"` | The blocks of the floor. |
| `bedrock` | `true` | Whether the lowest layer of the whole area is bedrock. |
| `biome` | `"minecraft:forest"` | The biome of the whole area. |

### `[wall]`

The outermost line of the road around each plot.

| Setting | Default | What it does |
|---|---|---|
| `filling` | `"minecraft:stone"` | The blocks from the bottom up to the height. |
| `height` | `62` | Up to where the wall is filled. |
| `block` | `"minecraft:stone_slab"` | The blocks on top of it while nobody owns the plot. |
| `place-top-block` | `true` | Whether there is anything on top of it. |

### `[road]`

| Setting | Default | What it does |
|---|---|---|
| `block` | `"minecraft:quartz_block"` | The blocks from the bottom up to the height. |
| `height` | `62` | The height of its surface. |
| `width` | `7` | Blocks from one plot to the next, walls included. 0: no roads and no walls. |

### `[world]`

| Setting | Default | What it does |
|---|---|---|
| `min-gen-height` | `-64` | The lowest layer that is generated. |
| `max-gen-height` | `319` | The highest layer that may be generated. |

---

Written with `UPDATE_REFERENCE=1 cargo test --package=soulplots-commands reference`.
