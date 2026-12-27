<!-- Written from the code by a test, see its end for how. Do not edit. -->

# Reference

Every command, permission, flag, placeholder and setting of SoulPlots. How they work together is in
the [specification](specification.md).

`<name>` has to be typed, `[name]` can be left out, `[name=2]` counts as 2 then, and of `[name…]`
there can be several.

## Getting and giving up plots

How many plots a player can have, a permission such as `soulplots.plot.5` says.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot [plot] claim [schematic]`

Claims the plot you are on, if nobody owns it. If the area offers schematics, one can be named.

- Also: `/plot c`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `schematic` – the name of a schematic this area offers
- Permission: `soulplots.claim`
- Only for players in the game

### `/plot auto [size] [schematic]`

Claims the next plot nobody owns. With 2,2 behind it four at once, joined to one.

- Also: `/plot a`
- `size` – how many plots in x and z, such as 2,2
- `schematic` – the name of a schematic this area offers
- Permission: `soulplots.auto`
- Only for players in the game

### `/plot [plot] buy`

Buys the plot you are on, if it is for sale.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.buy`
- Only for players in the game

### `/plot [plot] delete`

Gives up a plot: nobody owns it any more, and everything on it is gone.

- Also: `/plot dispose`, `/plot del`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.delete`

### `/plot [plot] setowner <owner>`

Gives a plot to another player, or to nobody.

- Also: `/plot owner`, `/plot so`, `/plot seto`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `owner` – a player, or none for nobody
- Permission: `soulplots.admin.command.setowner`

### `/plot grant <what> [player]`

Lets a player have one plot more than their limit, or shows how many of these are left.

- `what` – one of: check, add
- `player` – the name or UUID of a player
- Permission: `soulplots.grant`

## The ground of a plot

Commands that destroy something ask first.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot [plot] clear`

Puts the ground of a plot back as it was before anybody built on it.

- Also: `/plot reset`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.clear`

### `/plot [plot] set <component> <blocks>`

Gives a part of a plot other blocks.

- Also: `/plot s`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `component` – one of: main, floor, air, all, border, wall, outline, middle
- `blocks` – blocks such as stone,andesite or stone:50,andesite:30
- Permission: `soulplots.set`

### `/plot [plot] setbiome [biome]`

Gives a plot another biome. Without one, all biomes are listed.

- Also: `/plot biome`, `/plot sb`, `/plot setb`, `/plot b`, `/plot set biome`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `biome` – the name of a biome
- Permission: `soulplots.set.biome`

### `/plot [plot] copy <goal>`

Copies a plot with everything on it to one nobody owns, which is yours then.

- Also: `/plot copypaste`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `goal` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.copy`

### `/plot [plot] move <goal>`

Moves a plot with everything that belongs to it to one nobody owns.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `goal` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.move`

### `/plot [plot] swap <goal>`

Swaps two plots with everything that belongs to them.

- Also: `/plot switch`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `goal` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.swap`

### `/plot [plot] components [preset]`

Shows blocks you can choose for the parts of your plot.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `preset` – an entry of the menu
- Permission: `soulplots.components`

### `/plot confirm`

Agrees to what you were asked last.

- Permission: `soulplots.confirm`

## Schematics and downloads

The files lie in the folder of the plugin, the settings below `paths` say where.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot schematic [page]`

Lists all schematics.

- Also: `/plot sch`, `/plot schem`
- `page` – a whole number from 1 to 100000
- Permission: `soulplots.schematic`

### `/plot [plot] schematic save`

Saves a plot as a schematic, named after its area, id and owner.

- Also: `/plot sch save`, `/plot schem save`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.schematic.save`

### `/plot [plot] schematic paste <name>`

Puts a schematic on a plot. What sticks out beyond the plot is left out.

- Also: `/plot sch paste`, `/plot schem paste`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `name` – the name of a schematic, such as house.schem
- Permission: `soulplots.schematic.paste`

### `/plot schematic list [page]`

Lists all schematics.

- Also: `/plot sch list`, `/plot schem list`
- `page` – a whole number from 1 to 100000
- Permission: `soulplots.schematic.list`

### `/plot schematic saveall <area>`

Saves all plots of an area as schematics.

- Also: `/plot sch saveall`, `/plot schem saveall`, `/plot schematic exportall`, `/plot exportall`
- `area` – the name of an area or of its world
- Permission: `soulplots.schematic.saveall`

### `/plot [plot] download [form]`

Writes a plot into a file to take home: a schematic, or a world for the game.

- Also: `/plot dl`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `form` – one of: schematic, world
- Permission: `soulplots.download`

## Backups

They have blocks with contents, biomes and beings. How many are kept and how long, the settings below `backup` say.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot [plot] backup`

Lists the backups of a plot, the newest first.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.backup`

### `/plot [plot] backup save`

Makes a backup of a plot. If there are too many, the oldest one goes.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.backup.save`

### `/plot [plot] backup list`

Lists the backups of a plot, the newest first.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.backup.list`

### `/plot [plot] backup load <number> [missing]`

Brings back the blocks, biomes and beings of a backup. Members and flags stay as they are. With missing, only beings come back that were lost when the server crashed after the plot had come here.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `number` – a whole number from 1 to 100000
- `missing` – one of: missing
- Permission: `soulplots.backup.load`

## Merging

How many plots a merged one can have, a permission such as `soulplots.merge.4` says.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot [plot] merge [way] [removes_roads]`

Joins a plot with its neighbours of the same owner, or with that of another player who agrees. Without a direction, it is the one you look at.

- Also: `/plot m`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `way` – one of: all, n, e, s, w, auto
- `removes_roads` – one of: true, false
- Permission: `soulplots.merge`

### `/plot [plot] unlink [creates_roads]`

Makes single plots of a merged one again, with the roads between them.

- Also: `/plot u`, `/plot unmerge`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `creates_roads` – one of: true, false
- Permission: `soulplots.unlink`

## Members

How long each list can be, a permission such as `soulplots.trust.5` says.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot [plot] trust <players>`

Lets players build on the plot at any time.

- Also: `/plot t`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `players` – players by name or UUID, several with commas: Kim,Lee; \* is everybody
- Permission: `soulplots.trust`

### `/plot [plot] add <players>`

Lets players build on the plot while one of its owners is online.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `players` – players by name or UUID, several with commas: Kim,Lee; \* is everybody
- Permission: `soulplots.add`

### `/plot [plot] deny <players>`

Keeps players off the plot, and brings out those who are there.

- Also: `/plot d`, `/plot ban`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `players` – players by name or UUID, several with commas: Kim,Lee; \* is everybody
- Permission: `soulplots.deny`

### `/plot [plot] remove <players>`

Takes players off all lists of the plot: added, trusted and denied.

- Also: `/plot r`, `/plot untrust`, `/plot ut`, `/plot undeny`, `/plot ud`, `/plot unban`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `players` – players by name or UUID, several with commas: Kim,Lee; \* is everybody
- Permission: `soulplots.remove`

### `/plot [plot] kick <players>`

Brings players off the plot. They can come back.

- Also: `/plot k`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `players` – players by name or UUID, several with commas: Kim,Lee; \* is everybody
- Permission: `soulplots.kick`

### `/plot [plot] leave`

Takes you off somebody else's plot you were added to.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.leave`
- Only for players in the game

## Finding and visiting

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot [plot] info [category] [id] [-f]`

Shows whose a plot is and what holds there. With a word behind it only that part.

- Also: `/plot i`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `category` – one of: id, alias, owner, biome, size, seen, flags, trusted, members, denied, rating
- `id` – a plot such as 3;-2 or plotworld;3;-2
- `-f` – Also what the owner hides.
- Permission: `soulplots.info`

### `/plot list [filter] [text] [page]`

Shows plots: your own, those of a player or a world, and many others.

- Also: `/plot l`, `/plot find`, `/plot search`
- `filter` – mine, shared, world, area, all, top, forsale, unowned, unknown, done, fuzzy, a world, or a player
- `text` – part of a name or id
- `page` – a whole number from 1 to 100000
- Permission: `soulplots.list`

### `/plot visit <plot> [area] [number]`

Takes you to a plot: by its id or name, or to one of a player.

- Also: `/plot v`, `/plot tp`, `/plot teleport`, `/plot goto`, `/plot warp`
- `plot` – a player, or the id or name of a plot
- `area` – the name of an area or of its world
- `number` – which one: 1 is the oldest, last the newest
- Permission: `soulplots.visit`
- Only for players in the game

### `/plot home [area] [plot]`

Takes you to your plot.

- Also: `/plot h`
- `area` – the name of an area or of its world
- `plot` – the number, id or name of one of your plots
- Permission: `soulplots.home`
- Only for players in the game

### `/plot [plot] middle`

Takes you to the middle of the plot.

- Also: `/plot center`, `/plot centre`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.middle`
- Only for players in the game

### `/plot near`

Shows who else is on the plot you are on.

- Permission: `soulplots.near`
- Only for players in the game

### `/plot target <plot>`

Points your compass to a plot, or with nearest to the nearest one that has an owner. It does so until you respawn or change the world.

- `plot` – a plot such as 3;-2, or nearest
- Permission: `soulplots.target`
- Only for players in the game

### `/plot [plot] caps`

Shows how many beings the plot has, and how many it may have.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.caps`

### `/plot help [subject] [page]`

Shows what you can do, by subject, or explains one command.

- Also: `/plot ?`
- `subject` – a subject, all, or a command
- `page` – a whole number from 1 to 100000
- Permission: `soulplots.use`

### `/plot plugin`

Shows version and origin of SoulPlots.

- Also: `/plot version`
- Permission: `soulplots.use`

## Flags of a plot

What flags there are, is [below](#flags).

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot flag`

Shows which commands for flags there are.

- Also: `/plot setflag`, `/plot f`
- Permission: `soulplots.flag`

### `/plot [plot] flag set <flag> <value>`

Gives a flag a value.

- Also: `/plot setflag set`, `/plot f set`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `flag` – the name of a flag
- `value` – a value that fits the flag
- Permission: `soulplots.set.flag`

### `/plot [plot] flag add <flag> <value>`

Adds entries to the list of a flag. For all other flags it is the same as set.

- Also: `/plot setflag add`, `/plot f add`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `flag` – the name of a flag
- `value` – a value that fits the flag
- Permission: `soulplots.flag.add`

### `/plot [plot] flag remove <flag> [value]`

Takes a flag off the plot, or entries out of its list. What the area says holds again then.

- Also: `/plot setflag remove`, `/plot f remove`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `flag` – the name of a flag
- `value` – entries of the list, separated by commas
- Permission: `soulplots.flag.remove`

### `/plot flag list`

Shows all flags.

- Also: `/plot setflag list`, `/plot f list`
- Permission: `soulplots.flag.list`

### `/plot [plot] flag info <flag>`

Shows what a flag does and what it says on this plot.

- Also: `/plot setflag info`, `/plot f info`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `flag` – the name of a flag
- Permission: `soulplots.flag.info`

### `/plot [plot] music [disc]`

Shows the music discs. The one you click on plays on your plot.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `disc` – a music disc such as cat, or none
- Permission: `soulplots.music`

## Settings of a plot and of a player

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot [plot] alias [what] [name]`

Gives the plot a name, which works wherever a plot is asked for.

- Also: `/plot setalias`, `/plot sa`, `/plot name`, `/plot rename`, `/plot setname`, `/plot seta`, `/plot nameplot`, `/plot set alias`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `what` – one of: set, remove
- `name` – a text; put it in quotes if it contains spaces
- Permission: `soulplots.alias.set`

### `/plot [plot] desc [text]`

Describes the plot in /plot info. Without a text the description goes.

- Also: `/plot setdescription`, `/plot setdesc`, `/plot setd`, `/plot description`, `/plot set desc`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `text` – a text up to the end of the line
- Permission: `soulplots.set.desc`

### `/plot [plot] sethome [none]`

Has everybody arrive at the plot where you stand now. With none they arrive where the area says.

- Also: `/plot sh`, `/plot seth`, `/plot set home`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `none` – one of: none
- Permission: `soulplots.set.home`
- Only for players in the game

### `/plot [plot] done`

Marks the plot as done.

- Also: `/plot submit`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.done`

### `/plot [plot] continue`

Takes back that the plot is done.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.continue`

### `/plot toggle [switch]`

Turns something on or off for you alone. Without a name it shows what there is.

- `switch` – one of: chat, chatspy, clear-confirmation, time, titles, worldedit
- Permission: `soulplots.toggle`
- Only for players in the game

### `/plot chat`

Has you write only to players in the same plot, or to everybody again.

- Permission: `soulplots.toggle`
- Only for players in the game

### `/plot wea`

Lets you edit with SoulEdit wherever you may build by hand, too, or no longer.

- Permission: `soulplots.toggle`
- Only for players in the game

## Ratings and comments

Whether plots are rated with points or with likes, the section `ratings` of the settings says.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot [plot] rate [rating]`

Rates the plot, once and for good. next leads to one you have not rated yet.

- Also: `/plot rt`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `rating` – points, or next for a plot you have not rated yet, or purge to delete all ratings
- Permission: `soulplots.rate`
- Only for players in the game

### `/plot [plot] like [what]`

Says that you like the plot. next leads to one you have not rated yet.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `what` – one of: next, purge
- Permission: `soulplots.like`
- Only for players in the game

### `/plot [plot] dislike [what]`

Says that you do not like the plot. next leads to one you have not rated yet.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `what` – one of: next, purge
- Permission: `soulplots.dislike`
- Only for players in the game

### `/plot [plot] comment <inbox> <text>`

Writes something about the plot: to its owner, for everybody, or to the staff.

- Also: `/plot msg`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `inbox` – one of: owner, public, report
- `text` – a text up to the end of the line
- Permission: `soulplots.comment`

### `/plot [plot] inbox [inbox] [what] [number]`

Shows what was written about the plot. With delete and a number, or with clear, comments go.

- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `inbox` – one of: owner, public, report
- `what` – one of: delete, clear
- `number` – a whole number from 1 to 100000
- Permission: `soulplots.inbox`

## Roads from schematics

Saved roads are in new chunks at once. Old ones are made anew only by these commands.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot createroadschematic`

Saves the road west of the plot you are on and the crossing beside it. All roads of new chunks look like them.

- Also: `/plot crs`
- Permission: `soulplots.createroadschematic`
- Only for players in the game

### `/plot debugroadregen <near> [height]`

Makes the roads beside the plot you are on anew, or those of the region, to try them out. The number says how many layers of air come above them.

- `near` – one of: plot, region
- `height` – a whole number from 0 to 4096
- Permission: `soulplots.debugroadregen`
- Only for players in the game

### `/plot regenallroads <area> [height]`

Makes all roads and walls of an area anew. The number says how many layers of air come above them.

- Also: `/plot rgar`
- `area` – the name of an area or of its world
- `height` – a whole number from 0 to 4096
- Permission: `soulplots.regenallroads`

### `/plot regenallroads stop`

Leaves the roads that are still to be made anew as they are.

- Also: `/plot rgar stop`
- Permission: `soulplots.regenallroads`

## Setting up areas

A world of plots, or some plots inside of another world.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot setup [answer]`

Sets up an area, one question after the other.

- Also: `/plot create`
- `answer` – the answer to the open question
- Permission: `soulplots.admin.command.setup`
- Only for players in the game

### `/plot area`

Shows the commands for areas.

- Also: `/plot world`
- Permission: `soulplots.area`

### `/plot area create [wanted]`

Sets up an area with everything in one line.

- Also: `/plot world create`
- `wanted` – a world such as plotworld or world:town, then what differs, such as size=30 gap=5
- Permission: `soulplots.area.create`

### `/plot area single <name>`

Makes one plot of what you have selected with SoulEdit. The ground stays as it is.

- Also: `/plot world single`
- `name` – a text; put it in quotes if it contains spaces
- Permission: `soulplots.area.single`
- Only for players in the game

### `/plot template export <area>`

Writes the settings and schematics of an area into a folder, to set up the same one elsewhere.

- `area` – the name of an area or of its world
- Permission: `soulplots.admin`

### `/plot template import <area> <template>`

Sets up a new area like the one a template was made of.

- `area` – a text; put it in quotes if it contains spaces
- `template` – a text; put it in quotes if it contains spaces
- Permission: `soulplots.admin`

### `/plot area list [page]`

Lists all areas.

- Also: `/plot world list`
- `page` – a whole number from 1 to 100000
- Permission: `soulplots.area.list`

### `/plot area info [area]`

Shows what an area is like.

- Also: `/plot world info`
- `area` – the name of an area or of its world
- Permission: `soulplots.area.info`

### `/plot area tp <area>`

Takes you to an area.

- Also: `/plot world tp`
- `area` – the name of an area or of its world
- Permission: `soulplots.area.tp`
- Only for players in the game

### `/plot area regen`

Makes the ground of the area you are in anew, if it lies inside of another world.

- Also: `/plot world regen`
- Permission: `soulplots.area.regen`
- Only for players in the game

## Clusters

Rectangles of plots in which only their owner, helpers and invited players claim. How many a player can have, a permission such as `soulplots.cluster.2` says.

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot cluster`

Shows the commands for clusters, in which only invited players can claim.

- Also: `/plot clusters`
- Permission: `soulplots.cluster`

### `/plot cluster list [area] [page]`

Shows the clusters of the area you are in, or of the one named.

- Also: `/plot clusters list`
- `area` – the name of an area or of its world
- `page` – a whole number from 1 to 100000
- Permission: `soulplots.cluster.list`

### `/plot [plot] cluster info [name]`

Shows whose a cluster is, where it lies and who can claim there.

- Also: `/plot clusters info`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `name` – the name of a cluster
- Permission: `soulplots.cluster.info`

### `/plot cluster create <name> <from> <to>`

Makes a cluster of the plots between two ids: only its owner and invited players can claim there.

- Also: `/plot clusters create`
- `name` – a text; put it in quotes if it contains spaces
- `from` – a plot such as 3;-2 or plotworld;3;-2
- `to` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.cluster.create`
- Only for players in the game

### `/plot [plot] cluster delete [name]`

Takes a cluster away. The plots in it stay whose they are.

- Also: `/plot clusters delete`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `name` – the name of a cluster
- Permission: `soulplots.cluster.delete`

### `/plot [plot] cluster resize <from> <to>`

Gives the cluster you stand in other ends. Its owner and helpers can do that.

- Also: `/plot clusters resize`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `from` – a plot such as 3;-2 or plotworld;3;-2
- `to` – a plot such as 3;-2 or plotworld;3;-2
- Permission: `soulplots.cluster.resize`

### `/plot [plot] cluster invite <players>`

Lets players claim plots in the cluster you stand in.

- Also: `/plot clusters invite`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `players` – players by name or UUID, several with commas: Kim,Lee
- Permission: `soulplots.cluster.invite`

### `/plot [plot] cluster kick <players>`

Takes players off the lists of the cluster you stand in. Plots they have there stay theirs.

- Also: `/plot clusters kick`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `players` – players by name or UUID, several with commas: Kim,Lee
- Permission: `soulplots.cluster.kick`

### `/plot [plot] cluster leave [name]`

Takes you off somebody else's cluster. Plots you have there stay yours.

- Also: `/plot clusters leave`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `name` – the name of a cluster
- Permission: `soulplots.cluster.leave`
- Only for players in the game

### `/plot [plot] cluster helpers <way> <players>`

Says who manages the cluster you stand in besides you: they invite, kick and resize.

- Also: `/plot clusters helpers`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `way` – one of: add, remove
- `players` – players by name or UUID, several with commas: Kim,Lee
- Permission: `soulplots.cluster.helpers`

### `/plot [plot] cluster tp [name]`

Brings you to a cluster.

- Also: `/plot clusters tp`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `name` – the name of a cluster
- Permission: `soulplots.cluster.tp`
- Only for players in the game

### `/plot cluster sethome [none]`

Has everybody arrive at the cluster where you stand now. With none they arrive at the plot in its middle.

- Also: `/plot clusters sethome`
- `none` – one of: none
- Permission: `soulplots.cluster.sethome`
- Only for players in the game

## Administration

`/plot` can also be typed as `/soulplots`, `/plots`, `/p`.

### `/plot import [-n] [-f] [folder]`

Takes over areas, plots, settings and schematics from the folder of PlotSquared, which stays as it is. Everything is there from the next start on.

- `-n` – Only shows what would happen
- `-f` – Adds the missing plots to areas that have some, and never replaces one
- `folder` – a text up to the end of the line
- Permission: `soulplots.admin`

### `/plot import areas [-n] <file>`

Takes over the areas of a worlds.yml of PlotSquared, such as one from a guide. They are there from the next start on.

- `-n` – Only shows what would happen
- `file` – a text up to the end of the line
- Permission: `soulplots.admin`

### `/plot import agree <area>`

Lets works on plots put untouched ground back in an area that was taken over although its old roads look different. Of a single plot, the ground as it is now counts from then on as the one from before.

- `area` – the name of an area or of its world
- Permission: `soulplots.admin`

### `/plot import generator <area>`

Gives a world that was taken over the generator of SoulPlots. Its chunks stay as they are, and new ones follow the settings of the area.

- `area` – the name of an area or of its world
- Permission: `soulplots.admin`

### `/plot reload`

Reads settings, areas and texts again, and tries work on plots that has failed at once. If one of the files has a mistake, all settings stay as they are.

- Also: `/plot rl`
- Permission: `soulplots.admin.command.reload`

### `/plot purge [conditions…]`

Gives up all plots that fulfil every condition, after a question. With clear:true everything on them goes, too.

- `conditions` – a condition such as owner:Kim, one of: world, area, id, owner, shared, unknown, clear
- Permission: `soulplots.admin`

### `/plot condense <area> <way> [radius]`

Moves plots outside of a radius to free places inside: info says how many there are, start moves them, stop ends it.

- `area` – the name of an area or of its world
- `way` – one of: info, start, stop
- `radius` – a whole number from 0 to 30000000
- Permission: `soulplots.admin`

### `/plot trim <world> [regenerate]`

Removes all chunks of a world of plots that no claimed plot needs, so that its files become smaller. They are generated again when somebody comes. With regenerate, the free ground beside plots is made anew as well.

- `world` – the name of an area or of its world
- `regenerate` – one of: regenerate
- Permission: `soulplots.admin`

### `/plot [plot] debugexec <what> [percent]`

analyze measures how much work is in a plot, for the threshold of auto-clear. calibrate-analysis \<percent> finds weights with which about so many percent of the rated plots lie below the threshold.

- Also: `/plot exec`, `/plot $`
- `plot` – a plot such as 3;-2 or plotworld;3;-2
- `what` – one of: analyze, calibrate-analysis
- `percent` – a whole number from 0 to 100
- Permission: `soulplots.admin`

### `/plot debug`

Shows versions, areas, works, why some of them fail, and which handlers are awake.

- Permission: `soulplots.admin`

### `/plot database <what>`

Writes all plots into a readable file, makes a copy of them that stays, or compares the file on the disk with the plots in use.

- Also: `/plot convert`
- `what` – one of: export, backup, check
- Permission: `soulplots.database`

### `/plot takeback <area>`

Brings back the plots of an area that were put aside because another world has the name now, such as after a move or from a backup.

- `area` – the name of an area or of its world
- Permission: `soulplots.admin.command.takeback`

### `/plot debugallowunsafe`

Lets you change plots while work is running on them, until you type it again or leave.

- Permission: `soulplots.debugallowunsafe`
- Only for players in the game

## Permissions

As shipped nobody has any of them by themselves. "operators" holds only with
`op-permissions = true`.

| Permission | Default | Allows |
|---|---|---|
| `soulplots.add` | operators | `/plot add` |
| `soulplots.add.<number>` | operators | How many players one can add to a plot; `*` for no limit |
| `soulplots.add.everyone` | operators | Adding `*`, which is everybody |
| `soulplots.admin` | operators | `/plot template export`, `/plot template import`, `/plot import`, `/plot import areas`, `/plot import agree`, `/plot import generator`, `/plot purge`, `/plot condense`, `/plot trim`, `/plot debugexec`, `/plot debug`, All permissions that begin with soulplots.admin |
| `soulplots.admin.alias.remove` | operators | Taking the name of other people's plots away |
| `soulplots.admin.alias.set` | operators | Naming other people's plots |
| `soulplots.admin.backup.other` | operators | Backups of other people's plots, and of plots that were given up |
| `soulplots.admin.border.bypass` | operators | Going beyond the border of an area (`world.border`) |
| `soulplots.admin.build.heightlimit` | operators | Building above and below the heights of the area |
| `soulplots.admin.build.other` | operators | Building on other people's plots |
| `soulplots.admin.build.road` | operators | Building on roads |
| `soulplots.admin.build.unowned` | operators | Building on plots without an owner |
| `soulplots.admin.caps.other` | operators | Seeing the limits for beings on other people's plots |
| `soulplots.admin.chat.bypass` | operators | Talking to everybody where `chat.forced` allows only plot chat |
| `soulplots.admin.command.add` | operators | Adding players to other people's plots |
| `soulplots.admin.command.autoclear` | operators | Turning off being asked before something is destroyed |
| `soulplots.admin.command.chat` | operators | Reading what is written in the chat of plots |
| `soulplots.admin.command.clear` | operators | Clearing other people's plots |
| `soulplots.admin.command.continue` | operators | Taking back that other people's plots are done |
| `soulplots.admin.command.copy` | operators | Copying other people's plots |
| `soulplots.admin.command.delete` | operators | Giving up other people's plots |
| `soulplots.admin.command.deny` | operators | Denying players on other people's plots |
| `soulplots.admin.command.done` | operators | Marking other people's plots as done |
| `soulplots.admin.command.download` | operators | Downloading other people's plots, and those that are not done |
| `soulplots.admin.command.kick` | operators | Bringing players off other people's plots |
| `soulplots.admin.command.merge` | operators | Joining other people's plots |
| `soulplots.admin.command.merge.other.offline` | operators | Joining with other people's plots while they are not there |
| `soulplots.admin.command.move` | operators | Moving other people's plots |
| `soulplots.admin.command.rate` | operators | Deleting the ratings of a plot by `purge` |
| `soulplots.admin.command.reload` | operators | `/plot reload` |
| `soulplots.admin.command.remove` | operators | Taking players off the lists of other people's plots |
| `soulplots.admin.command.schematic` | operators | Choosing any schematic the area offers for a new plot |
| `soulplots.admin.command.schematic.paste` | operators | Putting schematics on other people's plots |
| `soulplots.admin.command.schematic.save` | operators | Saving other people's plots as schematics |
| `soulplots.admin.command.set` | operators | Changing the blocks of other people's plots |
| `soulplots.admin.command.setbiome` | operators | Changing the biome of other people's plots |
| `soulplots.admin.command.sethome` | operators | Saying where one arrives at other people's plots |
| `soulplots.admin.command.setowner` | operators | `/plot setowner` |
| `soulplots.admin.command.setup` | operators | `/plot setup` |
| `soulplots.admin.command.swap` | operators | Swapping other people's plots |
| `soulplots.admin.command.takeback` | operators | `/plot takeback` |
| `soulplots.admin.command.trust` | operators | Trusting players on other people's plots |
| `soulplots.admin.command.unlink` | operators | Unlinking other people's plots |
| `soulplots.admin.components.other` | operators | Using `/plot components` on other people's plots |
| `soulplots.admin.destroy.groundlevel` | operators | Breaking the lowest layer |
| `soulplots.admin.destroy.other` | operators | Breaking on other people's plots |
| `soulplots.admin.destroy.road` | operators | Breaking on roads |
| `soulplots.admin.destroy.unowned` | operators | Breaking on plots without an owner |
| `soulplots.admin.economy.bypass` | operators | Paying nothing for claiming and joining plots |
| `soulplots.admin.entry.denied` | operators | Entering plots although denied there, and not being brought out |
| `soulplots.admin.entry.forcefield` | operators | Not being pushed away by the flag `forcefield` |
| `soulplots.admin.exit.denied` | operators | Leaving plots with the flag `deny-exit` |
| `soulplots.admin.flight` | operators | Flying on plots with `fly disabled`, as far as the game mode lets one |
| `soulplots.admin.inbox.other` | operators | Reading and tidying up the boxes of other people's plots |
| `soulplots.admin.info.force` | operators | Reading with -f what an owner hides |
| `soulplots.admin.interact.blockedcommands` | operators | Using commands that the flag `blocked-cmds` blocks |
| `soulplots.admin.interact.other` | operators | Using blocks, beings and things on other people's plots |
| `soulplots.admin.interact.road` | operators | Using blocks, beings and things on roads |
| `soulplots.admin.interact.unowned` | operators | Using blocks, beings and things on plots without an owner |
| `soulplots.admin.music.other` | operators | Choosing the music of other people's plots |
| `soulplots.admin.projectile.other` | operators | Shooting, throwing and fishing on other people's plots |
| `soulplots.admin.projectile.road` | operators | Shooting, throwing and fishing on roads |
| `soulplots.admin.projectile.unowned` | operators | Shooting, throwing and fishing on plots without an owner |
| `soulplots.admin.pve.other` | operators | Hurting beings on other people's plots |
| `soulplots.admin.pve.road` | operators | Hurting beings on roads |
| `soulplots.admin.pve.unowned` | operators | Hurting beings on plots without an owner |
| `soulplots.admin.pvp` | operators | Hurting players where it is off |
| `soulplots.admin.unsafe` | operators | Using the blocks of `general.invalid-blocks` |
| `soulplots.admin.vehicle.break.other` | operators | Breaking boats and minecarts on other people's plots |
| `soulplots.admin.vehicle.break.road` | operators | Breaking boats and minecarts on roads |
| `soulplots.admin.vehicle.break.unowned` | operators | Breaking boats and minecarts on plots without an owner |
| `soulplots.admin.visit.untrusted` | operators | Visiting plots that take no strangers |
| `soulplots.alias.remove` | operators | Taking the name of a plot away |
| `soulplots.alias.set` | operators | `/plot alias` |
| `soulplots.area` | operators | `/plot area` |
| `soulplots.area.create` | operators | `/plot area create` |
| `soulplots.area.info` | operators | `/plot area info` |
| `soulplots.area.list` | operators | `/plot area list` |
| `soulplots.area.regen` | operators | `/plot area regen` |
| `soulplots.area.single` | operators | `/plot area single` |
| `soulplots.area.tp` | operators | `/plot area tp` |
| `soulplots.auto` | operators | `/plot auto` |
| `soulplots.auto.mega` | operators | Claiming several plots at once by `auto 2,2`, as many as `soulplots.merge.<number>` allows |
| `soulplots.backup` | operators | `/plot backup` |
| `soulplots.backup.list` | operators | `/plot backup list` |
| `soulplots.backup.load` | operators | `/plot backup load` |
| `soulplots.backup.save` | operators | `/plot backup save` |
| `soulplots.buy` | operators | `/plot buy` |
| `soulplots.caps` | operators | `/plot caps` |
| `soulplots.claim` | operators | `/plot claim` |
| `soulplots.claim.<schematic>` | operators | Choosing this schematic for a new plot, if the area offers it |
| `soulplots.clear` | operators | `/plot clear` |
| `soulplots.cluster` | operators | `/plot cluster` |
| `soulplots.cluster.<number>` | operators | How many clusters one can have; `*` for no limit |
| `soulplots.cluster.create` | operators | `/plot cluster create` |
| `soulplots.cluster.create.other` | operators | Making clusters around other people's plots |
| `soulplots.cluster.delete` | operators | `/plot cluster delete` |
| `soulplots.cluster.delete.other` | operators | Giving up other people's clusters |
| `soulplots.cluster.helpers` | operators | `/plot cluster helpers` |
| `soulplots.cluster.helpers.other` | operators | Naming helpers of other people's clusters |
| `soulplots.cluster.info` | operators | `/plot cluster info` |
| `soulplots.cluster.invite` | operators | `/plot cluster invite` |
| `soulplots.cluster.invite.other` | operators | Inviting players into other people's clusters |
| `soulplots.cluster.kick` | operators | `/plot cluster kick` |
| `soulplots.cluster.kick.other` | operators | Taking players off the lists of other people's clusters |
| `soulplots.cluster.leave` | operators | `/plot cluster leave` |
| `soulplots.cluster.list` | operators | `/plot cluster list` |
| `soulplots.cluster.resize` | operators | `/plot cluster resize` |
| `soulplots.cluster.resize.expand` | operators | Taking more plots into a cluster |
| `soulplots.cluster.resize.other` | operators | Changing the ends of other people's clusters, and taking in plots of others |
| `soulplots.cluster.resize.shrink` | operators | Leaving plots out of a cluster |
| `soulplots.cluster.sethome` | operators | `/plot cluster sethome` |
| `soulplots.cluster.sethome.other` | operators | Saying where one arrives at other people's clusters |
| `soulplots.cluster.tp` | operators | `/plot cluster tp` |
| `soulplots.cluster.tp.other` | operators | Going to clusters one does not belong to |
| `soulplots.comment` | operators | `/plot comment` |
| `soulplots.comments.notifications.enabled` | operators | Hearing on the own plot how many comments are new (`comment-notifier`) |
| `soulplots.components` | operators | `/plot components` |
| `soulplots.confirm` | operators | `/plot confirm` |
| `soulplots.confirm.bypass` | operators | Never being asked before something is destroyed |
| `soulplots.continue` | operators | `/plot continue` |
| `soulplots.copy` | operators | `/plot copy` |
| `soulplots.createroadschematic` | operators | `/plot createroadschematic` |
| `soulplots.database` | operators | `/plot database` |
| `soulplots.debugallowunsafe` | operators | `/plot debugallowunsafe` |
| `soulplots.debugroadregen` | operators | `/plot debugroadregen` |
| `soulplots.delete` | operators | `/plot delete` |
| `soulplots.deny` | operators | `/plot deny` |
| `soulplots.deny.<number>` | operators | How many players one can deny on a plot; `*` for no limit |
| `soulplots.deny.everyone` | operators | Denying `*`, which is everybody |
| `soulplots.dislike` | operators | `/plot dislike` |
| `soulplots.done` | operators | `/plot done` |
| `soulplots.download` | operators | `/plot download` |
| `soulplots.download.world` | operators | Downloading a plot as a small world, which is not possible yet |
| `soulplots.flag` | operators | `/plot flag` |
| `soulplots.flag.add` | operators | `/plot flag add` |
| `soulplots.flag.info` | operators | `/plot flag info` |
| `soulplots.flag.list` | operators | `/plot flag list` |
| `soulplots.flag.notify-enter.bypass` | operators | Entering plots without their owners being told |
| `soulplots.flag.notify-leave.bypass` | operators | Leaving plots without their owners being told |
| `soulplots.flag.remove` | operators | `/plot flag remove` |
| `soulplots.gamemode.bypass` | operators | Keeping the own game mode on plots and in areas that set one |
| `soulplots.grant` | operators | `/plot grant` |
| `soulplots.grant.add` | operators | Letting somebody have one plot beyond the limit |
| `soulplots.grant.check` | operators | Seeing how many plots beyond the limit somebody has left |
| `soulplots.home` | operators | `/plot home` |
| `soulplots.inbox` | operators | `/plot inbox` |
| `soulplots.inbox.modify.<box>` | operators | Deleting from this box, `owner` and `public` on one's own plots |
| `soulplots.inbox.read.<box>` | operators | Reading this box: `owner` of one's own plots, `public`, `report` |
| `soulplots.inbox.write.<box>` | operators | Writing into this box |
| `soulplots.info` | operators | `/plot info` |
| `soulplots.kick` | operators | `/plot kick` |
| `soulplots.leave` | operators | `/plot leave` |
| `soulplots.like` | operators | `/plot like` |
| `soulplots.list` | operators | `/plot list` |
| `soulplots.list.<filter>` | operators | Each list by its own name, such as `soulplots.list.mine` |
| `soulplots.list.player` | operators | The plots of a player by name |
| `soulplots.list.world.<world>` | operators | The plots of a world by name |
| `soulplots.merge` | operators | `/plot merge` |
| `soulplots.merge.<number>` | operators | How many plots a merged one can have; `*` for no limit |
| `soulplots.merge.all` | operators | Joining a plot with all neighbours at once by `all` |
| `soulplots.merge.keeproad` | operators | Joining plots without removing the road |
| `soulplots.merge.other` | operators | Joining with other people's plots, if they agree |
| `soulplots.middle` | operators | `/plot middle` |
| `soulplots.move` | operators | `/plot move` |
| `soulplots.music` | operators | `/plot music` |
| `soulplots.near` | operators | `/plot near` |
| `soulplots.permpack.basic` | operators | Most of what players need, [listed below](#permission-packs) |
| `soulplots.permpack.basicflags` | operators | Setting the harmless flags, [listed below](#permission-packs) |
| `soulplots.permpack.basicinbox` | operators | Comments, [listed below](#permission-packs) |
| `soulplots.plot` | operators | Nothing by itself: with a number behind it, how many plots one can have |
| `soulplots.plot.<number>` | operators | How many plots one can have, each part of a merged one counted; `*` for no limit |
| `soulplots.projectile.other` | operators | Shooting and throwing on other people's plots |
| `soulplots.projectile.unowned` | operators | Shooting and throwing on plots without an owner |
| `soulplots.rate` | operators | `/plot rate` |
| `soulplots.regenallroads` | operators | `/plot regenallroads`, `/plot regenallroads stop` |
| `soulplots.remove` | operators | `/plot remove` |
| `soulplots.schematic` | operators | `/plot schematic` |
| `soulplots.schematic.list` | operators | `/plot schematic list` |
| `soulplots.schematic.paste` | operators | `/plot schematic paste` |
| `soulplots.schematic.save` | operators | `/plot schematic save` |
| `soulplots.schematic.saveall` | operators | `/plot schematic saveall` |
| `soulplots.set` | operators | `/plot set` |
| `soulplots.set.<component>` | operators | Changing this part of a plot, such as `soulplots.set.floor` |
| `soulplots.set.biome` | operators | `/plot setbiome` |
| `soulplots.set.desc` | operators | `/plot desc` |
| `soulplots.set.flag` | operators | `/plot flag set` |
| `soulplots.set.flag.<flag>` | operators | Changing this flag |
| `soulplots.set.flag.<flag>.<value>` | operators | Giving it this value, a number up to this one, or this entry of a list; `*` for every value |
| `soulplots.set.flag.other` | operators | Changing flags on other people's plots |
| `soulplots.set.home` | operators | `/plot sethome` |
| `soulplots.swap` | operators | `/plot swap` |
| `soulplots.target` | operators | `/plot target` |
| `soulplots.teleport.delay.bypass` | operators | Not having to stand still before going to a plot |
| `soulplots.toggle` | operators | `/plot toggle`, `/plot chat`, `/plot wea` |
| `soulplots.toggle.chat` | operators | Turning the chat of plots on and off |
| `soulplots.toggle.time` | operators | Turning the time and weather of plots on and off |
| `soulplots.toggle.titles` | operators | Turning the titles of plots on and off |
| `soulplots.trust` | operators | `/plot trust` |
| `soulplots.trust.<number>` | operators | How many players one can trust on a plot; `*` for no limit |
| `soulplots.trust.everyone` | operators | Trusting `*`, which is everybody |
| `soulplots.unlink` | operators | `/plot unlink` |
| `soulplots.use` | operators | `/plot help`, `/plot plugin` |
| `soulplots.visit` | operators | `/plot visit` |
| `soulplots.visit.other` | operators | Going to other people's plots |
| `soulplots.visit.owned` | operators | Going to one's own plots |
| `soulplots.visit.shared` | operators | Going to plots one is added to or trusted on |
| `soulplots.visit.unowned` | operators | Going to plots without an owner |
| `soulplots.worldedit.bypass` | operators | Turning the limits for SoulEdit on and off |

## Permission packs

One permission that brings many others. One that is denied to a player stays denied, and a number that
somebody has set stays the limit. With `soulplots.permpack.basic` a merged plot can have 4 plots if no
`soulplots.merge.<number>` says otherwise. With `soulplots.permpack.basicflags` the flags can have
every value but `gamemode spectator`.

**`soulplots.permpack.basic`:** `soulplots.add`, `soulplots.alias.remove`, `soulplots.alias.set`, `soulplots.auto`, `soulplots.buy`, `soulplots.claim`, `soulplots.clear`, `soulplots.confirm`, `soulplots.continue`, `soulplots.delete`, `soulplots.deny`, `soulplots.done`, `soulplots.download`, `soulplots.flag`, `soulplots.flag.add`, `soulplots.flag.info`, `soulplots.flag.list`, `soulplots.flag.remove`, `soulplots.home`, `soulplots.info`, `soulplots.kick`, `soulplots.list`, `soulplots.list.all`, `soulplots.list.forsale`, `soulplots.list.mine`, `soulplots.list.shared`, `soulplots.list.unowned`, `soulplots.list.world`, `soulplots.merge`, `soulplots.merge.other`, `soulplots.middle`, `soulplots.music`, `soulplots.remove`, `soulplots.set`, `soulplots.set.biome`, `soulplots.set.desc`, `soulplots.set.flag`, `soulplots.set.home`, `soulplots.toggle`, `soulplots.toggle.chat`, `soulplots.toggle.time`, `soulplots.toggle.titles`, `soulplots.trust`, `soulplots.unlink`, `soulplots.use`, `soulplots.visit`, `soulplots.visit.owned`, `soulplots.visit.shared`

**`soulplots.permpack.basicflags`:** `soulplots.flag`, `soulplots.flag.add`, `soulplots.flag.info`, `soulplots.flag.list`, `soulplots.flag.remove`, `soulplots.set.flag`, `soulplots.set.flag.animal-attack`, `soulplots.set.flag.animal-interact`, `soulplots.set.flag.break`, `soulplots.set.flag.description`, `soulplots.set.flag.disable-physics`, `soulplots.set.flag.explosion`, `soulplots.set.flag.farewell`, `soulplots.set.flag.feed`, `soulplots.set.flag.fly`, `soulplots.set.flag.forcefield`, `soulplots.set.flag.gamemode`, `soulplots.set.flag.greeting`, `soulplots.set.flag.hanging-break`, `soulplots.set.flag.hanging-place`, `soulplots.set.flag.heal`, `soulplots.set.flag.hostile-attack`, `soulplots.set.flag.hostile-interact`, `soulplots.set.flag.instabreak`, `soulplots.set.flag.invincible`, `soulplots.set.flag.misc-interact`, `soulplots.set.flag.music`, `soulplots.set.flag.no-worldedit`, `soulplots.set.flag.notify-enter`, `soulplots.set.flag.notify-leave`, `soulplots.set.flag.place`, `soulplots.set.flag.player-interact`, `soulplots.set.flag.price`, `soulplots.set.flag.pve`, `soulplots.set.flag.pvp`, `soulplots.set.flag.tamed-attack`, `soulplots.set.flag.tamed-interact`, `soulplots.set.flag.time`, `soulplots.set.flag.titles`, `soulplots.set.flag.use`, `soulplots.set.flag.vehicle-break`, `soulplots.set.flag.vehicle-place`, `soulplots.set.flag.vehicle-use`, `soulplots.set.flag.weather`

**`soulplots.permpack.basicinbox`:** `soulplots.comment`, `soulplots.inbox`, `soulplots.inbox.modify.owner`, `soulplots.inbox.modify.public`, `soulplots.inbox.read.owner`, `soulplots.inbox.read.public`, `soulplots.inbox.read.report`, `soulplots.inbox.write.owner`, `soulplots.inbox.write.public`, `soulplots.inbox.write.report`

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

## Placeholders

What other plugins can write into their texts, such as those for chat, tab list or scoreboard. Each
is there as `%plotsquared_…%` too, so that texts made for the original stay as they are.
[For developers](for-developers.md) says more about them.

| Placeholder | Value |
|---|---|
| `%soulplots_currentplot_alias%` | Its name |
| `%soulplots_currentplot_owner%` | Its owner, the one of the lowest id if there are several |
| `%soulplots_currentplot_owners%` | All of its owners |
| `%soulplots_currentplot_members%` | How many players are added or trusted |
| `%soulplots_currentplot_members_added%` | How many players are added |
| `%soulplots_currentplot_members_added_list%` | Who is added |
| `%soulplots_currentplot_members_trusted%` | How many players are trusted |
| `%soulplots_currentplot_members_trusted_list%` | Who is trusted |
| `%soulplots_currentplot_members_denied%` | How many players are denied |
| `%soulplots_currentplot_members_denied_list%` | Who is denied |
| `%soulplots_currentplot_can_build%` | Whether the player may build here: `true` or `false` |
| `%soulplots_currentplot_xy%` | Its id, such as `1;2`; of a merged plot the lowest one |
| `%soulplots_currentplot_x%` | The first number of this id |
| `%soulplots_currentplot_y%` | The second number of this id |
| `%soulplots_currentplot_abs_xy%` | The id of that part of a merged plot the player is in |
| `%soulplots_currentplot_abs_x%` | The first number of this id |
| `%soulplots_currentplot_abs_y%` | The second number of this id |
| `%soulplots_currentplot_rating%` | The average of its ratings, such as `7.5` |
| `%soulplots_currentplot_biome%` | The biome the player is in. It follows a moment after they have reached another one |
| `%soulplots_currentplot_size%` | How many plots a merged one consists of |
| `%soulplots_currentplot_cluster%` | The name of the cluster it lies in |
| `%soulplots_currentplot_creationdate%` | When it was claimed, as the section `timeformat` of the settings writes it |
| `%soulplots_currentplot_flag_<flag>%` | The value of a flag that holds on the plot |
| `%soulplots_currentplot_localflag_<flag>%` | The value of a flag if it is set on the plot itself |
| `%soulplots_world_name%` | The name of the world they are in |
| `%soulplots_allowed_plot_count%` | How many plots they can have, `infinite` without a limit |
| `%soulplots_total_grants%` | How many plots beyond that they can still claim |
| `%soulplots_has_plot%` | Whether the player has a plot: `true` or `false` |
| `%soulplots_plot_count%` | How many plots the player has, each part of a merged one counted |
| `%soulplots_base_plot_count%` | The same with a merged plot counted once |
| `%soulplots_server_plot_count%` | How many plots have an owner, each part of a merged one counted |
| `%soulplots_server_base_plot_count%` | The same with a merged plot counted once |

## Settings

They are in `plugins/soulplots/config.toml`.

SoulPlots' settings. A wrong value is reported with its line, and its default stays in force.

| Setting | Default | What it does |
|---|---|---|
| `op-permissions` | `false` | Whether operators have all permissions of SoulPlots as long as a plugin for permissions says nothing about them. false: they need them like everybody else. **Counts after a restart.** |

### `[commands]`

| Setting | Default | What it does |
|---|---|---|
| `familiar-names` | `true` | Whether /plot also answers to /plots and /p. A name another plugin has already taken stays with it. **Counts after a restart.** |

### `[enabled-components]`

| Setting | Default | What it does |
|---|---|---|
| `economy` | `false` | Whether plots can cost money. It needs a plugin that provides an economy, and economy.use of the area. |
| `component-presets` | `true` | Whether /plot components offers the entries of components.toml. |
| `disable-beacon-effect-overflow` | `true` | Whether a beacon acts only on players in its own plot. |
| `comment-notifier` | `true` | Whether owners hear on entering their plot how many new comments there are, if they have the permission soulplots.comments.notifications.enabled. |
| `plot-expiry` | `false` | Whether plots of players who stay away expire: [auto-clear-defaults]. |
| `chunk-processor` | `false` | Whether chunks of plot worlds and areas hold only so many blocks and beings: [chunk-processor]. |
| `ban-deleter` | `false` | Whether staff are asked about the plots of banned players on entering them, as about expired ones. A plot of several owners counts when all of them are banned. The WebAssembly package has to be allowed to read the list: /wasm grant soulplots server.lists. |
| `kill-road-mobs` | `false` | Whether animals, villagers and monsters on roads are removed. Looked at is what is near players. Whoever carries a player stays. |
| `kill-road-items` | `false` | The same for items lying around. |
| `kill-road-vehicles` | `false` | The same for boats and minecarts without a player. What lies in their chests goes with them. |
| `kill-owned-road-mobs` | `false` | Whether that includes tamed and leashed mobs. |
| `kill-named-road-mobs` | `false` | Whether that includes mobs with a name of their own. |
| `kill-road-interval-ticks` | `10` | Ticks between two such looks at the roads. Unit: ticks. |
| `external-placeholders` | `true` | Whether placeholders are filled in: those of SoulPlots, such as %soulplots_currentplot_owner%, in the texts of other plugins, and those of other plugins in greetings, farewells and titles of plots. |

### `[chunk-processor]`

What a single chunk may hold, once enabled-components.chunk-processor is on. Roads count as well. The flags for beings, such as entity-cap, limit whole plots and need none of this.

| Setting | Default | What it does |
|---|---|---|
| `max-tiles` | `4096` | Blocks with contents or data of their own, such as chests, signs, heads and hoppers. Players cannot place more of them, and /plot set takes none at all. Those there already stay. |
| `max-entities` | `512` | Animals, monsters, vehicles, armour stands, frames and the like. More do not appear. If a chunk with more is loaded, animals, villagers, monsters and shots go until so many are left: none with a name, tame or on a leash. Items lying around do not count. |
| `disable-physics` | `false` | Whether blocks are not updated by their neighbours at all, as with the flag disable-physics on every plot and road. |
| `auto-trim` | `false` | Whether chunks that no claimed plot needs, by the same rule as for /plot trim, are left out of the saves as long as nobody has changed anything in them: they are made again when somebody comes. That keeps the files of plot worlds small. What is on the disk already stays there. Needs a Soulshale that can leave chunks out of the saves; the console says if not. |

### `[paper-components]`

| Setting | Default | What it does |
|---|---|---|
| `entity-pathing` | `true` | Whether mobs look for no way out of their plot. That keeps most animals and monsters in, but not those that fly or drift, such as ghasts, bats and squids, nor endermen. |

### `[redstone]`

| Setting | Default | What it does |
|---|---|---|
| `disable-unoccupied` | `false` | Whether redstone and pistons stand still on plots nobody is on at the moment. |
| `disable-offline` | `false` | Whether they stand still while neither an owner nor anybody trusted or added is online. Not on plots of the server. |

### `[limit]`

Permissions such as soulplots.plot.5 say how many plots a player can have, and soulplots.trust.5, soulplots.add.5 and soulplots.deny.5 how long the lists of a plot can be. Without any number it is 0.

| Setting | Default | What it does |
|---|---|---|
| `global` | `false` | Whether the plots of all areas count together. false: each area by itself. |
| `max-plots` | `127` | The highest number that is looked for in such a permission. More is only possible without a limit, with \* instead of the number. Unit: plots. |

### `[claim]`

| Setting | Default | What it does |
|---|---|---|
| `max-auto-area` | `4` | How many plots /plot auto 2,2 can claim at once, at most. Unit: plots. |

### `[single-plots]`

Plots that /plot area single makes of what a player has selected.

| Setting | Default | What it does |
|---|---|---|
| `max-size` | `1000` | How many blocks one can have along each side. All ground in it is written into a file. Unit: blocks. |

### `[done]`

Plots their owner has marked with /plot done.

| Setting | Default | What it does |
|---|---|---|
| `required-for-ratings` | `false` | Whether only such plots can be rated. |
| `counts-towards-limit` | `true` | Whether they count towards the number of plots a player can have. |
| `restrict-building` | `false` | Whether nobody can build any more on them. |
| `required-for-download` | `false` | Whether players can download only such plots. |

### `[ratings]`

| Setting | Default | What it does |
|---|---|---|
| `use-likes` | `false` | Whether players say with /plot like and /plot dislike what they think of a plot, instead of giving points with /plot rate. |
| `categories` | `[]` | What is rated, such as ["Idea", "Style"]: a menu asks for one after the other, each from 0 to 8 points. Without any, /plot rate takes a number from 1 to 10. |
| `block-0` | `"minecraft:brown_wool"` | The item in the menu for 0 points. |
| `block-1` | `"minecraft:red_wool"` | The same for 1 point. |
| `block-2` | `"minecraft:orange_wool"` | For 2 points. |
| `block-3` | `"minecraft:yellow_wool"` | For 3 points. |
| `block-4` | `"minecraft:lime_wool"` | For 4 points. |
| `block-5` | `"minecraft:cyan_wool"` | For 5 points. |
| `block-6` | `"minecraft:blue_wool"` | For 6 points. |
| `block-7` | `"minecraft:purple_wool"` | For 7 points. |
| `block-8` | `"minecraft:magenta_wool"` | For 8 points. |

### `[comments]`

| Setting | Default | What it does |
|---|---|---|
| `max-per-box` | `100` | How many comments each of the three boxes of a plot holds. The oldest one of a full box goes when another comes. |

### `[teleport]`

| Setting | Default | What it does |
|---|---|---|
| `on-claim` | `true` | Whether /plot claim takes the player to the plot. |
| `on-auto` | `true` | The same for /plot auto. |
| `on-clear` | `false` | Whether everybody on a plot is brought to the road when it is cleared. |
| `on-delete` | `false` | The same for /plot delete. |
| `on-login` | `false` | Whether players come to their own first plot whenever they join the server. |
| `on-death` | `false` | The same when they come back to life. |
| `delay` | `0` | Seconds one has to stand still before a command takes one to a plot. Not for players with the permission soulplots.teleport.delay.bypass. Unit: seconds. |
| `per-world-visit` | `false` | Whether plots of several worlds are counted world by world instead of by age alone, as in /plot home 2. |
| `visit-merged-owners` | `true` | Whether a merged plot is found by the names of all of its owners. false: only by that of the owner of its lowest id. |

### `[confirmation]`

Whoever clears, deletes or unlinks a plot or gives it away is asked first, and agrees with /plot confirm. Not players with the permission soulplots.confirm.bypass.

| Setting | Default | What it does |
|---|---|---|
| `confirmation-timeout-seconds` | `20` | Seconds until a question does not count any more. Unit: seconds. |

### `[titles]`

The title players see when they enter a plot. The flag titles of a plot decides otherwise, and every player can turn titles off for themselves with /plot toggle titles.

| Setting | Default | What it does |
|---|---|---|
| `display-titles` | `true` | Whether plots show one. |
| `titles-fade-in` | `10` | Ticks until it is there. A second has 20. Unit: ticks. |
| `titles-stay` | `50` | Ticks it stays. Unit: ticks. |
| `titles-fade-out` | `20` | Ticks until it is gone. Unit: ticks. |
| `titles-as-actionbar` | `false` | Whether it is written above the hotbar instead of in the middle of the screen. |
| `display-default-on-server-plot` | `false` | Whether plots of the server show one, too, if they have none of their own (plot-title). |

### `[chat]`

Whether there is plot chat at all, each area says for itself: chat.enabled and chat.forced.

| Setting | Default | What it does |
|---|---|---|
| `notification-as-actionbar` | `false` | Whether greetings, farewells and the news who comes and goes are written above the hotbar instead of in the chat. |
| `log-plotchat-to-console` | `true` | Whether the console shows what is said in plot chat. |

### `[forcefield]`

Plots with the flag forcefield push strangers away from everybody who belongs to them.

| Setting | Default | What it does |
|---|---|---|
| `radius` | `5.0` | How near a stranger can come, in blocks. Unit: blocks. |
| `strength` | `0.5` | How hard they are pushed, in blocks per tick. Unit: blocks per tick. |

### `[timeformat]`

How the time is written at which a plot was claimed.

| Setting | Default | What it does |
|---|---|---|
| `time-format` | `"MM/dd/yyyy HH:mm"` | yyyy, MM and dd stand for the date, HH, mm and ss for the time. |
| `time-zone` | `"GMT"` | GMT, or how far a zone is ahead of it, such as GMT+2 or GMT-3:30. |

### `[messages]`

| Setting | Default | What it does |
|---|---|---|
| `prefix` | `"SoulPlots"` | The name in front of messages to players; its colours are in the section "colors". Or a whole beginning with colours of its own, such as "\<gold>Name\</gold> \<gray>:". "": none. |
| `default-language` | `"en_us"` | What players read whose own language has no texts, as its file is called: "de". |
| `repeat-after-ms` | `5000` | After how many thousandths of a second a player reads the same line again at the earliest if nothing else came in between: refusals and answers to commands. Another line and answers of several lines come at once. 0: every time. Unit: ms. **Counts after a restart.** |

### `[general]`

| Setting | Default | What it does |
|---|---|---|
| `invalid-blocks` | `["#doors", "#trapdoors", "#fence_gates", "#buttons", "#pressure_plates", "#beds", "#all_signs", "#banners", "#rails", "#shulker_boxes", "#flowers", "#saplings", "#crops", "#candles", "#corals", "#wall_corals", "#climbable", "#fire", "#portals", "#anvil", "#campfires", "#cauldrons", "short_grass", "tall_grass", "fern", "large_fern", "dead_bush", "seagrass", "tall_seagrass", "kelp", "kelp_plant", "lily_pad", "sugar_cane", "bamboo", "bamboo_sapling", "cactus", "brown_mushroom", "red_mushroom", "nether_wart", "chorus_plant", "chorus_flower", "torch", "wall_torch", "soul_torch", "soul_wall_torch", "copper_torch", "copper_wall_torch", "redstone_torch", "redstone_wall_torch", "redstone_wire", "repeater", "comparator", "lever", "tripwire", "tripwire_hook", "chest", "trapped_chest", "ender_chest", "barrel", "furnace", "blast_furnace", "smoker", "dispenser", "dropper", "hopper", "crafter", "brewing_stand", "beacon", "jukebox", "lectern", "spawner", "trial_spawner", "vault", "tnt", "observer", "piston", "sticky_piston", "piston_head", "moving_piston", "command_block", "chain_command_block", "repeating_command_block", "structure_block", "jigsaw", "dragon_egg", "cake"]` | Blocks and tags of blocks that /plot set does not take, because they fall off, open something or bring machines to life. The permission soulplots.admin.unsafe allows them. What a version of the game does not have is passed over. |
| `merge-replace-wall` | `true` | Whether the wall around joined plots is closed with the blocks of the present one. false: with those of the area. |

### `[queue]`

How plots are cleared, deleted, joined and changed. That runs in the background, and the server goes on meanwhile.

| Setting | Default | What it does |
|---|---|---|
| `notify-progress` | `true` | Whether players are told how far their work is. |
| `notify-wait` | `5000` | Milliseconds until the first such message. Unit: ms. |
| `notify-interval` | `5000` | Milliseconds between two of them. Unit: ms. |
| `max-iteration-time` | `10` | Milliseconds of a tick that all works in a world may take together. When ticks are slow, they take less. Unit: ms. **Counts after a restart.** |
| `disk-warning` | `120` | Plots that were copied, moved or swapped stay closed until the server has their ground on the disk, usually for less than a minute. After so many seconds the console names those that still wait, and again each time that has doubled. Unit: seconds. |

### `[colors]`

The colours of messages, and those of signs. Signs that hang already get another colour when SoulPlots writes them again. Each is black, dark_blue, dark_green, dark_aqua, dark_red, dark_purple, gold, gray, dark_gray, blue, green, aqua, red, light_purple, yellow, white, any other as "#ffaa00", or "none" for the colour of the text around it. With " bold" behind it the text is bold.

| Setting | Default | What it does |
|---|---|---|
| `text` | `"gray"` | Texts. |
| `hint` | `"gray"` | Hints, and the way out behind a refusal. |
| `value` | `"white"` | Values in texts: numbers, names, places. |
| `heading` | `"white"` | Titles of lists. |
| `name` | `"#e6b04a"` | The name in front of messages, and entries of lists that can be clicked. |
| `command` | `"#e6b04a"` | Commands and words to type or click. |
| `separator` | `"dark_gray"` | What separates parts: the sign behind the name, dots, arrows beside pages. |
| `error` | `"red"` | Refusals and mistakes. The faulty word is underlined as well. |
| `sign-label` | `"gold"` | On the signs of plots: the words "ID:" and "Owner:". For signs "none" is black. |
| `sign-id` | `"gray"` | On the signs of plots: the id. |
| `sign-owner` | `"gray"` | On the signs of plots: the names of the owners. |
| `sign-claimed` | `"dark_gray"` | On the signs of plots: the last line, "Claimed". |

### `[storage]`

| Setting | Default | What it does |
|---|---|---|
| `daily-copies` | `7` | How many daily copies of plots.log are kept in the folder copies. 0: none are made. Unit: copies. |

### `[backup]`

Backups of plots: their blocks with contents, biomes and beings. Players bring them back with /plot backup load.

| Setting | Default | What it does |
|---|---|---|
| `automatic-backups` | `true` | Whether one is made before a plot is cleared, deleted or unlinked, and before /plot set. |
| `backup-limit` | `3` | How many are kept for each plot. The oldest one goes. |
| `most-days` | `0` | Days until a backup is deleted. 0: never because of its age. Unit: days. |
| `delete-on-unclaim` | `true` | Whether backups go when their plot is deleted or loses its owner. false: whoever claims it next can bring them back. |
| `keep-deleted-hours` | `24` | Hours for which admins with the permission soulplots.admin.backup.other can still bring them back then. 0: they are deleted at once. Unit: hours. |
| `keep-arrived-hours` | `24` | Hours for which the ground of a plot that was copied, moved, swapped or brought back is kept beside that, as it came. If the server crashes within that time, SoulPlots looks whether something of it is missing, and says so on the console. 0: not at all. Unit: hours. |
| `arrived-megabytes` | `1024` | How many megabytes that may take for all plots together. The oldest ones go. Unit: MB. |

### `[schematics]`

Files with buildings: .schem and .nbt.

| Setting | Default | What it does |
|---|---|---|
| `paste-on-top` | `true` | Whether a schematic begins at the height of the plot's floor. false: at the lowest layer that is not bedrock. One as tall as the whole area begins at its bottom in any case. **Counts after a restart.** |
| `paste-road-on-top` | `true` | Whether schematics of roads begin at the height of the plots' floor, or of the road if that is lower. false: at the lowest layer that is not bedrock, so that they need the whole road below its surface. **Counts after a restart.** |
| `use-wall-in-road-schem-height` | `false` | Whether the wall counts for that as well if it is lower. **Counts after a restart.** |
| `paste-mismatches` | `true` | Whether schematics can be put on plots that have not their size. What is beyond the plot is left out. |
| `max-megabytes` | `64` | Megabytes a schematic may take in the memory, and those of an area's roads together. Unit: MB. |
| `upgrade-megabytes` | `200` | Megabytes of memory that the server may need at the same time to upgrade schematics and backups of older versions of the game. 200 are enough for the largest chest, sign or being that it takes, one with 2 MB of data. With less, the largest ones lose their data. Unit: MB. |

### `[paths]`

Folders, below that of SoulPlots or as whole paths.

| Setting | Default | What it does |
|---|---|---|
| `schematics` | `"schematics"` | Schematics, also those of roads in GEN_ROAD_SCHEMATIC. |
| `templates` | `"templates"` | What /plot template writes and reads. |
| `downloads` | `"downloads"` | What /plot download writes. |

### `[downloads]`

What /plot download tells the player.

| Setting | Default | What it does |
|---|---|---|
| `address` | `""` | Where a web server offers the folder of downloads, such as "https://example.org/plots/". The name of the file, which nobody can guess, comes behind it. "": the name of the file is told alone. |
| `keep-days` | `30` | Days until files in that folder are deleted. 0: never. Unit: days. |

### `[auto-clear-defaults]`

Which plots expire, once enabled-components.plot-expiry is on. A plot expires when all of its owners have been away long enough; never while one of them is online, while the server does not know when they were there last, or while the flag keep holds, and never a plot of the server.

| Setting | Default | What it does |
|---|---|---|
| `days` | `90` | Days since the last of its owners was online. Unit: days. |
| `worlds` | `["*"]` | The worlds in which this holds; "\*": all of them. |
| `skip-account-age-days` | `-1` | Plots of owners who came to the server for the first time at least so many days ago do not expire. -1: the age of an account does not matter. Unit: days. `-1`: none. |
| `delete-if-owner-is-unknown` | `false` | Whether owners the server knows neither a name nor any data of count as away. Leave this off after moving to another server without the data of the players, or every plot expires. |
| `required-plots` | `-1` | Plots expire only while an area has more plots than this, the oldest first. -1: always. `-1`: none. |
| `confirmation` | `true` | Whether staff with the permission soulplots.admin.command.autoclear decide about each one on entering it. false: the plots are deleted by themselves, with everything on them. |
| `threshold` | `-1` | Only expired plots with less work in them than this go: the sum of what is measured with the weights in calibration. /plot debugexec analyze shows it for a plot. -1: every expired plot goes, whatever is built on it, and nothing is measured. `-1`: none. |

### `[auto-clear-defaults.calibration]`

How much each value of a plot weighs when a threshold is set. Each is a hundred times what the columns of the plot have on average, or, with -sd, a hundred times the standard deviation. /plot debugexec calibrate-analysis finds weights and a threshold from what players have rated.

| Setting | Default | What it does |
|---|---|---|
| `variety` | `0` | Different blocks in a column. |
| `variety-sd` | `0` | The standard deviation of that. |
| `changes` | `0` | Blocks that untouched ground does not have there. |
| `changes-sd` | `1` | The standard deviation of that. |
| `faces` | `0` | Sides of blocks that air touches. |
| `faces-sd` | `0` | The standard deviation of that. |
| `data` | `0` | Different states of blocks in a column. |
| `data-sd` | `0` | The standard deviation of that. |
| `air` | `0` | Blocks of air. |
| `air-sd` | `0` | The standard deviation of that. |

### `[auto-clear.<name>]`

Rules of their own for some worlds, or several for the same: [auto-clear.creative] with worlds = ["creative"] and days = 180. A plot expires as soon as one of them says so. What such a section does not say is as in [auto-clear-defaults], which holds everywhere as long as there is no such section.

### `[api]`

What other plugins may do with this one.

| Setting | Default | What it does |
|---|---|---|
| `enabled` | `true` | Whether other plugins may use the functions of this one, and add things to it. Without them it still answers whether something is allowed, fills in placeholders and tells its events. |
| `denied-plugins` | `[]` | The ids of plugins that may not, each in quotes. |
| `max-open-orders` | `64` | How many orders of one plugin may wait or run at a time. An order is what takes longer than a moment. |
| `log-changes` | `false` | Whether each change another plugin makes is a line in the log. |

### `[area-defaults]`

What shapes the ground (plot, wall, road, and the heights of generation) cannot change any more once the world exists: new chunks would not fit the old ones. Therefore it is written into the section of each area when its world is made. Everything else can change at any time.

| Setting | Default | What it does |
|---|---|---|
| `natural_mob_spawning` | `false` | Whether animals and monsters appear by themselves. |
| `mob_spawner_spawning` | `false` | Whether spawners make beings. |
| `misc_spawn_unowned` | `false` | Whether item frames, armour stands and the like can be put up on plots nobody owns. |
| `new_world_starts_empty` | `false` | Whether another world that is loaded under a known name begins without plots, such as one that was deleted and made anew. Those of the old one are put aside then, and are back once it is; /plot takeback brings them back, too. Otherwise plots go by the name of the world. |
| `flags` | `{}` | Flags for all plots that do not say otherwise, such as { pvp = true, use = "stone_button" }. |

### `[area-defaults.generator]`

Where the area lies.

| Setting | Default | What it does |
|---|---|---|
| `type` | `"normal"` | "normal" for a world of its own, which has the name of the area. "augmented" for a whole world of the server's own generator, also with the name of the area: new chunks get what the terrain below says, and those that are there already stay as they are. "partial" for some plots in a world that is there already; such an area is called [worlds."world:name"]. "single" for one plot in such a world, which /plot area single makes; the ground it had is kept in a file. |
| `terrain` | `"none"` | "none": the ground is what the settings below say. "ore": the same, with the ores the world has there below the floor of the plots. "road": plots have the landscape of the world, with the roads and walls of the settings through it. "all": all of it stays as the world has it, and the plots are only borders in it. Everything but "none" is only for "augmented" and "partial". |
| `restore_terrain` | `false` | Only for the terrain "all": whether clearing and deleting a plot bring back the landscape as the generator of the world makes it. Otherwise what is there stays, since nobody knows whether the landscape was built by hand. Areas made with a command have this on. In the WASM build only with /wasm grant soulplots worldgen.areas. |
| `min` | `"1;1"` | The lowest plot of a "partial" area. |
| `max` | `"1;1"` | Its highest plot. |

### `[area-defaults.plot]`

Blocks are given as one, as several in equal parts ("stone,andesite"), or by weight ("stone:50,andesite:30"). Which one comes where depends only on the place. Chests, signs and other blocks with data stay without it in new chunks, so that a chest cannot be opened.

| Setting | Default | What it does |
|---|---|---|
| `size` | `42` | Blocks along each side of a plot. Unit: blocks. |
| `depth` | `0` | Blocks along the sides from north to south, if there are not as many. 0: there are. Only for "single", whose north-west corner is road.offset. Unit: blocks. |
| `height` | `62` | The height of the floor. |
| `filling` | `"minecraft:stone"` | The blocks below the floor. |
| `floor` | `"minecraft:grass_block"` | The blocks of the floor. |
| `bedrock` | `true` | Whether the lowest layer of the whole area is bedrock. |
| `biome` | `"minecraft:forest"` | The biome of the whole area. |
| `auto_merge` | `false` | Whether a plot is joined with those of the same owner beside it as soon as it is claimed, for economy.prices.merge and with at most as many as the player may join. If that is refused, the plot is claimed all the same. |
| `create_signs` | `true` | Whether a sign at the corner of each claimed plot names its owner. |
| `sign_material` | `"minecraft:oak_wall_sign"` | The block of that sign, one that hangs on a wall. |

### `[area-defaults.wall]`

The outermost line of the road around each plot.

| Setting | Default | What it does |
|---|---|---|
| `filling` | `"minecraft:stone"` | The blocks from the bottom up to the height. |
| `height` | `62` | Up to where the wall is filled. |
| `block` | `"minecraft:stone_slab"` | The blocks on top of it while nobody owns the plot. |
| `block_claimed` | `"minecraft:sandstone_slab"` | The same as soon as somebody owns it. |
| `place_top_block` | `true` | Whether there is anything on top of it. |

### `[area-defaults.road]`

| Setting | Default | What it does |
|---|---|---|
| `block` | `"minecraft:quartz_block"` | The blocks from the bottom up to the height. |
| `height` | `62` | The height of its surface. |
| `width` | `7` | Blocks from one plot to the next, walls included. 0: no roads and no walls. Unit: blocks. |
| `flags` | `{}` | Flags for the roads. Without them nothing is permitted there. |

### `[area-defaults.road.offset]`

Where the grid begins, in blocks: 0, 0 is the outer corner of the road around plot 1;1.

| Setting | Default | What it does |
|---|---|---|
| `x` | `0` | To the east. |
| `z` | `0` | To the south. |

### `[area-defaults.world]`

| Setting | Default | What it does |
|---|---|---|
| `min_gen_height` | `-64` | The lowest layer that is generated. |
| `max_gen_height` | `319` | The highest layer that may be generated. |
| `min_height` | `-63` | The lowest layer where players may build. |
| `max_height` | `320` | The highest layer where players may build. |
| `gamemode` | `"creative"` | The game mode of everybody in the area: "survival", "creative", "adventure" or "spectator". Whoever leaves gets back the one they had. "none": everybody keeps their own. Not for players with the permission soulplots.gamemode.bypass. |
| `border` | `false` | Whether the world ends somewhere: it grows with the plots that are claimed. Players with the permission soulplots.admin.border.bypass can go further. |
| `border_size` | `1` | How many plots there are between the farthest one that has an owner and the end. Unit: plots. |

### `[area-defaults.home]`

Where one arrives at a plot without a home of its own: "side" for the road in front of it, "center" for its middle, or a place such as "5,5" or "5,63,5". That is x and z from its corner in the north-west, and the height between them. Without a height it is the highest block.

| Setting | Default | What it does |
|---|---|---|
| `default` | `"side"` | For its owner and members. |
| `nonmembers` | `"side"` | For everybody else. |

### `[area-defaults.chat]`

Plot chat: what somebody says is heard only in the same plot.

| Setting | Default | What it does |
|---|---|---|
| `enabled` | `true` | Whether players can turn it on for themselves, with /plot toggle chat. |
| `forced` | `false` | Whether it is on for everybody. Not for players with the permission soulplots.admin.chat.bypass. |

### `[area-defaults.event.spawn]`

Which other beings may appear.

| Setting | Default | What it does |
|---|---|---|
| `egg` | `false` | From spawn eggs, also out of dispensers. |
| `breeding` | `false` | By breeding. |
| `custom` | `true` | Made by plugins. |

### `[area-defaults.economy]`

| Setting | Default | What it does |
|---|---|---|
| `use` | `false` | Whether plots cost something here. It also needs enabled-components.economy in config.toml. |

### `[area-defaults.economy.prices]`

Each one is a number, or a formula such as "100 \* {plots}", where {plots} is the number of plots the player has.

| Setting | Default | What it does |
|---|---|---|
| `claim` | `100` | What a plot costs. |
| `merge` | `100` | What joining costs, for each plot that is joined. |
| `sell` | `100` | What its owner gets for each plot given up. |

### `[area-defaults.schematic]`

Schematics on new plots. They lie in the folder of schematics, and are given here by their names.

| Setting | Default | What it does |
|---|---|---|
| `on_claim` | `false` | Whether each plot gets a schematic when it is claimed. Not those of /plot auto 2,2, which are joined at once. |
| `file` | `""` | That schematic. |
| `specify_on_claim` | `false` | Whether players can choose one of those below with /plot claim \<schematic>. Each needs the permission soulplots.claim.\<schematic>. |
| `schematics` | `[]` | The schematics to choose from. |

### `[area-defaults.strict]`

Switches that close gaps PlotSquared has as well.

| Setting | Default | What it does |
|---|---|---|
| `pushing-vehicles` | `false` | Whether walking into a boat or minecart moves it only if one may use it (vehicle-use). |
| `double-chests` | `false` | Whether placing a chest beside one of another plot, and breaking one half of a double chest, are asked at the other half, too. Matters only without a road between the plots. |
| `mace-pushes` | `false` | Whether the smash of a mace pushes only those beside its target whom the player may hurt. |

## Settings of plot worlds

They are in `plugins/soulplots/worlds.toml`, below the name of the world: `[worlds.plotworld]`, then
`plot.size = 42`, or `[worlds.plotworld.plot]`, then `size = 42`. A world with a mistake in its
settings is not loaded.

What shapes the ground (plot, wall, road, and the heights of generation) cannot change any more once the world exists: new chunks would not fit the old ones. Therefore it is written into the section of each area when its world is made. Everything else can change at any time.

| Setting | Default | What it does |
|---|---|---|
| `natural_mob_spawning` | `false` | Whether animals and monsters appear by themselves. |
| `mob_spawner_spawning` | `false` | Whether spawners make beings. |
| `misc_spawn_unowned` | `false` | Whether item frames, armour stands and the like can be put up on plots nobody owns. |
| `new_world_starts_empty` | `false` | Whether another world that is loaded under a known name begins without plots, such as one that was deleted and made anew. Those of the old one are put aside then, and are back once it is; /plot takeback brings them back, too. Otherwise plots go by the name of the world. |
| `flags` | `{}` | Flags for all plots that do not say otherwise, such as { pvp = true, use = "stone_button" }. |

### `[generator]`

Where the area lies.

| Setting | Default | What it does |
|---|---|---|
| `type` | `"normal"` | "normal" for a world of its own, which has the name of the area. "augmented" for a whole world of the server's own generator, also with the name of the area: new chunks get what the terrain below says, and those that are there already stay as they are. "partial" for some plots in a world that is there already; such an area is called [worlds."world:name"]. "single" for one plot in such a world, which /plot area single makes; the ground it had is kept in a file. |
| `terrain` | `"none"` | "none": the ground is what the settings below say. "ore": the same, with the ores the world has there below the floor of the plots. "road": plots have the landscape of the world, with the roads and walls of the settings through it. "all": all of it stays as the world has it, and the plots are only borders in it. Everything but "none" is only for "augmented" and "partial". |
| `restore_terrain` | `false` | Only for the terrain "all": whether clearing and deleting a plot bring back the landscape as the generator of the world makes it. Otherwise what is there stays, since nobody knows whether the landscape was built by hand. Areas made with a command have this on. In the WASM build only with /wasm grant soulplots worldgen.areas. |
| `min` | `"1;1"` | The lowest plot of a "partial" area. |
| `max` | `"1;1"` | Its highest plot. |

### `[plot]`

Blocks are given as one, as several in equal parts ("stone,andesite"), or by weight ("stone:50,andesite:30"). Which one comes where depends only on the place. Chests, signs and other blocks with data stay without it in new chunks, so that a chest cannot be opened.

| Setting | Default | What it does |
|---|---|---|
| `size` | `42` | Blocks along each side of a plot. Unit: blocks. |
| `depth` | `0` | Blocks along the sides from north to south, if there are not as many. 0: there are. Only for "single", whose north-west corner is road.offset. Unit: blocks. |
| `height` | `62` | The height of the floor. |
| `filling` | `"minecraft:stone"` | The blocks below the floor. |
| `floor` | `"minecraft:grass_block"` | The blocks of the floor. |
| `bedrock` | `true` | Whether the lowest layer of the whole area is bedrock. |
| `biome` | `"minecraft:forest"` | The biome of the whole area. |
| `auto_merge` | `false` | Whether a plot is joined with those of the same owner beside it as soon as it is claimed, for economy.prices.merge and with at most as many as the player may join. If that is refused, the plot is claimed all the same. |
| `create_signs` | `true` | Whether a sign at the corner of each claimed plot names its owner. |
| `sign_material` | `"minecraft:oak_wall_sign"` | The block of that sign, one that hangs on a wall. |

### `[wall]`

The outermost line of the road around each plot.

| Setting | Default | What it does |
|---|---|---|
| `filling` | `"minecraft:stone"` | The blocks from the bottom up to the height. |
| `height` | `62` | Up to where the wall is filled. |
| `block` | `"minecraft:stone_slab"` | The blocks on top of it while nobody owns the plot. |
| `block_claimed` | `"minecraft:sandstone_slab"` | The same as soon as somebody owns it. |
| `place_top_block` | `true` | Whether there is anything on top of it. |

### `[road]`

| Setting | Default | What it does |
|---|---|---|
| `block` | `"minecraft:quartz_block"` | The blocks from the bottom up to the height. |
| `height` | `62` | The height of its surface. |
| `width` | `7` | Blocks from one plot to the next, walls included. 0: no roads and no walls. Unit: blocks. |
| `flags` | `{}` | Flags for the roads. Without them nothing is permitted there. |

### `[road.offset]`

Where the grid begins, in blocks: 0, 0 is the outer corner of the road around plot 1;1.

| Setting | Default | What it does |
|---|---|---|
| `x` | `0` | To the east. |
| `z` | `0` | To the south. |

### `[world]`

| Setting | Default | What it does |
|---|---|---|
| `min_gen_height` | `-64` | The lowest layer that is generated. |
| `max_gen_height` | `319` | The highest layer that may be generated. |
| `min_height` | `-63` | The lowest layer where players may build. |
| `max_height` | `320` | The highest layer where players may build. |
| `gamemode` | `"creative"` | The game mode of everybody in the area: "survival", "creative", "adventure" or "spectator". Whoever leaves gets back the one they had. "none": everybody keeps their own. Not for players with the permission soulplots.gamemode.bypass. |
| `border` | `false` | Whether the world ends somewhere: it grows with the plots that are claimed. Players with the permission soulplots.admin.border.bypass can go further. |
| `border_size` | `1` | How many plots there are between the farthest one that has an owner and the end. Unit: plots. |

### `[home]`

Where one arrives at a plot without a home of its own: "side" for the road in front of it, "center" for its middle, or a place such as "5,5" or "5,63,5". That is x and z from its corner in the north-west, and the height between them. Without a height it is the highest block.

| Setting | Default | What it does |
|---|---|---|
| `default` | `"side"` | For its owner and members. |
| `nonmembers` | `"side"` | For everybody else. |

### `[chat]`

Plot chat: what somebody says is heard only in the same plot.

| Setting | Default | What it does |
|---|---|---|
| `enabled` | `true` | Whether players can turn it on for themselves, with /plot toggle chat. |
| `forced` | `false` | Whether it is on for everybody. Not for players with the permission soulplots.admin.chat.bypass. |

### `[event.spawn]`

Which other beings may appear.

| Setting | Default | What it does |
|---|---|---|
| `egg` | `false` | From spawn eggs, also out of dispensers. |
| `breeding` | `false` | By breeding. |
| `custom` | `true` | Made by plugins. |

### `[economy]`

| Setting | Default | What it does |
|---|---|---|
| `use` | `false` | Whether plots cost something here. It also needs enabled-components.economy in config.toml. |

### `[economy.prices]`

Each one is a number, or a formula such as "100 \* {plots}", where {plots} is the number of plots the player has.

| Setting | Default | What it does |
|---|---|---|
| `claim` | `100` | What a plot costs. |
| `merge` | `100` | What joining costs, for each plot that is joined. |
| `sell` | `100` | What its owner gets for each plot given up. |

### `[schematic]`

Schematics on new plots. They lie in the folder of schematics, and are given here by their names.

| Setting | Default | What it does |
|---|---|---|
| `on_claim` | `false` | Whether each plot gets a schematic when it is claimed. Not those of /plot auto 2,2, which are joined at once. |
| `file` | `""` | That schematic. |
| `specify_on_claim` | `false` | Whether players can choose one of those below with /plot claim \<schematic>. Each needs the permission soulplots.claim.\<schematic>. |
| `schematics` | `[]` | The schematics to choose from. |

### `[strict]`

Switches that close gaps PlotSquared has as well.

| Setting | Default | What it does |
|---|---|---|
| `pushing-vehicles` | `false` | Whether walking into a boat or minecart moves it only if one may use it (vehicle-use). |
| `double-chests` | `false` | Whether placing a chest beside one of another plot, and breaking one half of a double chest, are asked at the other half, too. Matters only without a road between the plots. |
| `mace-pushes` | `false` | Whether the smash of a mace pushes only those beside its target whom the player may hurt. |

## The menu of `/plot components`

They are in `plugins/soulplots/components.toml`, below a name of your own for each entry:
`[presets.oak]`. A new file has one as an example. `/plot reload` reads it again.

| Setting | Default | What it does |
|---|---|---|
| `component` | `"border"` | The part of the plot that gets other blocks: main, floor, air, all, border, wall, outline or middle. Nobody needs the permission for the part itself. |
| `pattern` | `"stone_slab"` | The blocks, as behind /plot set. |
| `cost` | `0.0` | What it costs. Only with an economy, and where plots cost something. |
| `permission` | `""` | The permission one needs to see and use it; empty for none. |
| `name` | `""` | What it is called in the menu. |
| `icon` | `"minecraft:stone_slab"` | The item in the menu. |
| `description` | `[]` | What stands below the name. |

---

Written with `UPDATE_REFERENCE=1 cargo test --package=soulplots-commands reference`.
