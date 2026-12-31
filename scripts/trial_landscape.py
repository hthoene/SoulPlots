"""Areas with something of the landscape of their world on a real server: new chunks, and what comes back
after works, a crash included. It reads the files the server has saved, block by block."""

import collections
import io
import json
import os
import re
import struct
import time
import zlib

import trial_trim
from trial_players import Player

OWNER = "00000000-0000-0000-0000-000000000001"
SIZE, CELL, FIRST, FLOOR = 42, 49, 4, 62
LOWEST, HIGHEST = -64, 319
WHOLE = {"flat": "none", "ores": "ore", "hills": "road", "wild": "all"}
AREAS = {
    **{name: f'type = "augmented", terrain = "{terrain}"' for name, terrain in WHOLE.items()},
    "world:lots": 'type = "partial", terrain = "road", min = "1;1", max = "4;4"',
    "world:mine": 'type = "partial", terrain = "ore", min = "-4;-4", max = "-2;-2"',
}
# One that no overworld landscape has by itself.
BIOME = "minecraft:nether_wastes"
FILES = {
    "config.toml": "op-permissions = true\nmessages.repeat-after-ms = 0\n[backup]\nautomatic-backups = false\n",
    "worlds.toml": "".join(
        f'[worlds."{name}"]\ngenerator = {{ {kind}, restore_terrain = {str("all" in kind).lower()} }}\nplot.biome = "{BIOME}"\n' for name, kind in AREAS.items()
    ) + '[worlds.large]\nplot.size = 256\ngenerator = { type = "augmented", terrain = "road" }\n',
    "plots.log": json.dumps({"plots": {
        **{f"{name};{id}": {"owner": OWNER} for name in (*WHOLE, "world:lots") for id in ("1;1", "2;1", "1;2")},
        "world:mine;-3;-3": {"owner": OWNER},
        "large;1;1": {"owner": OWNER},
    }}) + "\n",
}
# Mountains, trees, caves and water, not the flat world of the other trials.
PROPERTIES = "level-type=minecraft\\:normal\nlevel-seed=4\n"
ORES = re.compile(r"_ore$|ancient_debris|raw_\w+_block")


class Reader(io.BytesIO):
    """Named binary tags."""

    def number(self, kind):
        return struct.unpack(f">{kind}", self.read(struct.calcsize(kind)))[0]

    def text(self):
        return self.read(self.number("H")).decode("utf-8", "replace")

    def tag(self, kind):
        if kind <= 6:
            return self.number(" bhiqfd"[kind])
        if kind == 8:
            return self.text()
        if kind == 9:
            inner, count = self.number("b"), self.number("i")
            found = [self.tag(inner) for _ in range(count)]
            # One that is of another kind than the others is wrapped.
            return [it[""] if isinstance(it, dict) and list(it) == [""] else it for it in found]
        if kind == 10:
            found = {}
            while inner := self.number("b"):
                name = self.text()
                found[name] = self.tag(inner)
            return found
        count = self.number("i")
        size = {7: "b", 11: "i", 12: "q"}[kind]
        return struct.unpack(f">{count}{size}", self.read(count * struct.calcsize(size)))


def name_of(state):
    """Without its properties, which grow, melt or flow on by themselves."""
    name = (state if isinstance(state, str) else state["id"]).removeprefix("minecraft:")
    # The server leaves one in place of the other where a section has nothing else.
    return "air" if name == "cave_air" else name


class Chunk:
    def __init__(self, data):
        self.sections, self.biomes = {}, {}
        for section in data["sections"]:
            held = section.get("block_states") or {}
            palette = [name_of(state) for state in held.get("palette", ["air"])]
            self.sections[section["Y"]] = (palette, held.get("data"))
            self.biomes[section["Y"]] = section.get("biomes")
        self.contents = {(it["x"], it["y"], it["z"]) for it in data.get("block_entities", [])}

    def column(self, x, z):
        found, first = [], (z & 15) * 16 + (x & 15)
        for y in range(LOWEST >> 4, (HIGHEST >> 4) + 1):
            palette, data = self.sections.get(y, (["air"], None))
            if data is None:
                found += palette[:1] * 16
                continue
            bits = max(4, (len(palette) - 1).bit_length())
            each, mask = 64 // bits, (1 << bits) - 1
            found += [palette[data[at // each] >> (at % each * bits) & mask] for at in range(first, 4096, 256)]
        return found


class Saved:
    """The chunks of a world as they are on the disk."""

    def __init__(self, server, world):
        kind = "overworld" if world == "world" else world
        found = [folder for folder in server.folder.rglob("region") if folder.parent.name == kind]
        # All at once: they change with the next save.
        self.files, self.chunks = {file.name: file.read_bytes() for file in found[0].glob("*.mca")}, {}

    def chunk(self, x, z):
        if (x, z) not in self.chunks:
            file, at = self.files[f"r.{x >> 5}.{z >> 5}.mca"], 4 * ((z & 31) * 32 + (x & 31))
            at = 4096 * int.from_bytes(file[at : at + 3])
            size, kind = struct.unpack(">iB", file[at : at + 5])
            data = file[at + 5 : at + 4 + size]
            reader = Reader(zlib.decompress(data, 47) if kind in (1, 2) else data)
            reader.read(1)
            reader.text()
            self.chunks[x, z] = Chunk(reader.tag(10))
        return self.chunks[x, z]

    def column(self, x, z):
        return self.chunk(x >> 4, z >> 4).column(x, z)


def square(id, size=SIZE, first=FIRST, cell=CELL):
    corner = [first + (at - 1) * cell for at in id]
    return [(x, z) for x in range(corner[0], corner[0] + size) for z in range(corner[1], corner[1] + size)]


class Trial(trial_trim.Trial):
    def __init__(self, server, program, report):
        super().__init__(server, report)
        self.program = program
        self.worlds = [*WHOLE, "large"]

    def ready(self):
        for world in self.worlds:
            if not any(f"Loaded world {world}" in line for line in self.server.lines):
                self.server.wait_for(f"Loaded world {world}", 30)
        self.server.ask("tick freeze", "frozen")

    def within(self, world, command, pattern, seconds=20):
        world = "overworld" if world == "world" else world
        return self.server.ask(f"execute in minecraft:{world} {command}", pattern, seconds)

    def come(self, world, low, high):
        """Loads the chunks of a square and waits for all of them."""
        for x in range(low, high + 1, 64):
            for z in range(low, high + 1, 64):
                self.within(world, f"run forceload add {x} {z} {min(x + 63, high)} {min(z + 63, high)}", "force load|No chunks", 60)
        for x in range(low, high + 16, 16):
            for z in range(low, high + 16, 16):
                while "passed" not in self.within(world, f"if loaded {min(x, high)} 0 {min(z, high)}", "Test (passed|failed)"):
                    time.sleep(0.05)

    def order(self, line, question, again):
        """Has a work done and answers how many seconds it took. The console is not told when it is over, but
        then `again` is asked instead of refused."""
        self.says(line, question)
        began = time.time()
        self.server.say("plot confirm")
        self.over(*again)
        return time.time() - began

    def over(self, line, question, seconds=120):
        end = time.time() + seconds
        while not re.search(question, self.server.ask(line, r"\[soulplots\]")):
            if time.time() > end:
                self.check(False, f"{line} is over after {seconds} s")
            time.sleep(0.1)

    def saved(self, world):
        self.save()
        return Saved(self.server, world)

    def build(self, world, low, high, block="gold_block"):
        """Fills all of a square from 40 to 100 with one block."""
        for y in range(40, 100, 15):
            self.within(world, f"run fill {low} {y} {low} {high} {y + 14} {high} {block}", "filled|No blocks")
        # Plants that lose their ground to it drop something. What lies around later is of the works.
        self.within(world, "run kill @e[type=item,distance=0..]", "Killed|No entity")

    def same(self, what, one, two, columns, most=0.0):
        """How many blocks differ, which are at most this share."""
        wrong, all = collections.Counter(), 0
        for x, z in columns:
            if one.chunk(x >> 4, z >> 4).sections == two.chunk(x >> 4, z >> 4).sections:
                all += HIGHEST - LOWEST + 1
                continue
            pairs = zip(one.column(x, z), two.column(x, z))
            for old, new in pairs:
                all += 1
                wrong[old, new] += old != new
        count = sum(wrong.values())
        self.check(count <= most * all, f"{what}: {count} of {all} blocks differ {[(*pair, count) for pair, count in wrong.most_common(4) if count]}")

    def in_biome(self, what, world, places, is_own):
        """Whether these columns have the biome of the settings, high and low, or none of them."""
        asked = [(x, y, z) for x, z in places for y in (LOWEST, FLOOR, 200)]
        found = {at for at in asked if "passed" in self.within(world, "if biome {} {} {} ".format(*at) + BIOME, "Test (passed|failed)")}
        wrong = [at for at in asked if (at in found) != is_own]
        self.check(not wrong, f"{what}: {len(asked)} places have the biome of the {'settings' if is_own else 'landscape'}, {len(wrong)} not {wrong[:3]}")

    def clean(self, what, world):
        """Whether no item lies anywhere."""
        free = "passed" in self.within(world, "unless entity @e[type=item,distance=0..]", "Test (passed|failed)")
        found = "" if free else self.within(world, "as @e[type=item,distance=0..] run data get entity @s", "entity data")
        self.check(free, f"{what}: no items lie around in {world} {found}")

    def is_made(self, what, saved, columns, block):
        """Whether these columns are of the settings alone, with this block up to the floor."""
        for x, z in columns:
            column = saved.column(x, z)
            wanted = ["bedrock"] + [block] * (FLOOR - LOWEST) + ["air"] * (HIGHEST - FLOOR)
            if column != wanted:
                at = next(at for at, (old, new) in enumerate(zip(column, wanted)) if old != new)
                self.check(False, f"{what}: {x} {at + LOWEST} {z} is {column[at]}, not {wanted[at]}")
        self.check(True, f"{what}: {len(columns)} columns are as the settings say")


# Squares of four blocks on the road alone, and some with a wall and a part of a plot.
ON_ROAD, AT_WALL = [(1, 9), (3, 60), (49, 20), (51, 41), (20, 50)], [(4, 9), (45, 20), (47, 20), (20, 46)]
# The road beside the first plots, and the one between 1;1 and 2;1.
ROAD = [(x, z) for x in range(0, 3) for z in range(0, 140)]
BETWEEN = [(x, z) for x in range(FIRST + SIZE + 1, FIRST + CELL - 1) for z in range(FIRST, FIRST + SIZE)]


def test_landscape(new_server, program, report, parts=()):
    """`new_server` starts one with a name, these files and properties. Each part has a server of its own."""
    os.environ["SOULSHALE_STORAGE__WORLD_FORMAT"] = "anvil"
    for part in parts or ("works", "crash"):
        it = Trial(new_server(f"landscape-{part}", FILES, PROPERTIES), program, report)
        it.ready()
        {"works": brings_back, "crash": survives_a_crash}[part](it)
        it.server.ask("tick unfreeze", "running|normal")
        it.end()


def brings_back(it):
    places = [*((world, -16, 143) for world in (*WHOLE, "world")), ("world", -240, -80)]
    for place in places:
        it.come(*place)
    new = {world: it.saved(world) for world in (*WHOLE, "world")}
    of_plots(it, new)
    of_works(it, new)
    of_parts(it, new["world"])


def of_plots(it, new):
    """What new chunks have."""
    it.check(not any("called again" in line for line in it.server.lines), "nothing was asked while new chunks were made")
    plots = [at for id in ((1, 1), (2, 1), (1, 2), (2, 2)) for at in square(id)]
    for world in ("flat", "ores", "hills"):
        it.is_made(f"roads in {world}", new[world], ROAD, "quartz_block")
        contents = [at for x in range(-1, 9) for z in range(-1, 9) for at in new[world].chunk(x, z).contents]
        beside = [at for at in contents if at[0] % CELL < 3 or at[2] % CELL < 3]
        it.check(not beside, f"nothing is left of what was in blocks under roads in {world}: {beside[:3]}")
        it.clean("new chunks", world)
        it.in_biome(f"roads in {world}", world, ON_ROAD, True)
        it.in_biome(f"plots in {world}", world, AT_WALL, world != "hills")
    ores = collections.Counter()
    for x, z in plots:
        wanted = ["bedrock"] + ["stone"] * (FLOOR - LOWEST - 1) + ["grass_block"] + ["air"] * (HIGHEST - FLOOR)
        if new["flat"].column(x, z) != wanted:
            it.check(False, f"the plots of flat are as the settings say at {x} {z}")
        ores.update(block for old, block in zip(wanted, new["ores"].column(x, z)) if block != old)
    it.check(len(ores) > 5 and all(ORES.search(block) for block in ores), f"only ores are in the stone of plots: {ores}")
    tops = [sum(block != "air" for block in new["hills"].column(x, z)) for x, z in plots]
    it.check(max(tops) - min(tops) > 5, f"plots of a landscape are no flat ground: {min(tops)} to {max(tops)} blocks")


def of_works(it, new):
    """What commands bring back."""
    # Walls have other tops and signs beside a claimed plot.
    near = lambda at: all(FIRST - 2 <= axis < FIRST + SIZE + 2 for axis in at)
    for world in WHOLE:
        # Trees depend on the order of the chunks.
        most = {"flat": 0.0, "ores": 0.005}.get(world, 0.03)
        # Inside of the plots, over the road between them, and on the next one.
        it.build(world, 4, 20)
        it.build(world, 40, 56)
        built = it.saved(world)
        again = (f"plot {world};1;1 clear", "Clear plot")
        took = it.order(again[0], again[1], again)
        now = it.saved(world)
        it.same(f"{world}: a cleared plot ({took:.1f} s)", new[world], now, square((1, 1)), most)
        outside = [at for at in [(x, z) for x in range(-16, 144) for z in range(-16, 144)] if not near(at)]
        it.same(f"{world}: all around it", built, now, outside)
        biomes = [now.chunk(x, z).biomes == new[world].chunk(x, z).biomes for x in range(0, 4) for z in range(0, 4)]
        it.clean("a cleared plot", world)
        it.check(all(biomes), f"{world}: the biomes are as they were: {biomes.count(False)} chunks differ")
        if world == "wild":
            continue
        it.says(f"plot {world};1;1 merge east", "consists of 2 plots now")
        it.over(*again)
        joined = it.saved(world)
        if world == "hills":
            tops = {tuple(joined.column(x, z)) for x, z in BETWEEN}
            it.check(len(tops) > 5, f"{world}: the ground between joined plots is that of the landscape: {len(tops)} kinds of columns")
            it.in_biome("the ground between joined plots", world, [(49, 20), (51, 41)], False)
        it.order(f"plot {world};1;1 unlink", "gone|roads", again)
        it.is_made(f"{world}: the road that is back", it.saved(world), BETWEEN, "quartz_block")
        it.in_biome(f"{world}: the road that is back", world, ON_ROAD, True)
        it.in_biome(f"{world}: the plots beside it", world, AT_WALL, world != "hills")
        # What was built reaches into the next plot.
        it.says(f"plot {world};2;1 delete", "gone")
        it.server.say("plot confirm")
        while "passed" in it.within(world, "if block 54 99 42 gold_block", "Test (passed|failed)"):
            time.sleep(0.05)
        now = it.saved(world)
        it.same(f"{world}: a deleted plot", new[world], now, square((2, 1)), most)
        it.is_made(f"{world}: the road beside it", now, BETWEEN, "quartz_block")
        it.clean("a deleted plot", world)


def of_parts(it, new):
    """Areas inside of a world, whose ground was there before them."""
    mine = [first + (at - 1) * CELL for at in (-4, -1) for first in (FIRST,)]
    inside = [(x, z) for x in range(mine[0], mine[1] - 4) for z in range(mine[0], mine[1] - 4)]
    in_plot = lambda at: at[0] % CELL in range(FIRST, FIRST + SIZE) and at[1] % CELL in range(FIRST, FIRST + SIZE)
    # The sign of a plot stands on the last blocks of the road.
    in_road = lambda at: at[0] % CELL < 2 or at[1] % CELL < 2
    player = Player(it.program, it.server, "Olga")
    it.server.ask("op Olga", "operator")
    it.server.say("gamemode spectator Olga")
    for area, at in (("world:lots", 20), ("world:mine", -170)):
        player.go(at, at)
        for line, wanted in (("area regen", "Make the ground"), ("confirm", "ground of the area .* is done")):
            start = len(player.heard)
            player.do(f"/plot {line}")
            with player.news:
                is_there = player.news.wait_for(lambda: any(re.search(wanted, heard) for heard in player.heard[start:]), 120)
            it.check(is_there, f"{area}: {player.told(start)[-1:]}")
    player.leave()
    now = it.saved("world")
    it.is_made("roads of a part that was made anew", now, ROAD, "quartz_block")
    it.same("its plots", new, now, square((1, 1)) + square((2, 2)), 0.005)
    it.in_biome("roads of a part", "world", ON_ROAD, True)
    it.in_biome("plots of a part", "world", AT_WALL, False)
    it.is_made("roads of a part with ores", now, [at for at in inside if in_road(at)], "quartz_block")
    found = {block for at in inside if in_plot(at) for block in now.column(*at)}
    left = {block for block in found if not ORES.search(block)}
    it.check(left == {"bedrock", "stone", "grass_block", "air"} and found != left, f"its plots have ores in their stone: {found}")
    beside = [(x, z) for x in range(-16, -1) for z in range(-16, 144)]
    it.same("the world beside the areas", new, now, beside)


def survives_a_crash(it):
    """A work that is killed while ground comes back goes on after the start; new chunks still have
    roads then, also those that come after a trim."""
    far = [(at, z) for at in range(588, 591) for z in range(592, 640)]
    it.come("large", -16, 271)
    it.come("hills", 576, 655)
    new, old = it.saved("large"), it.saved("hills")
    it.build("hills", 600, 616)
    for x, z in ((4, 4), (132, 4), (4, 132), (132, 132)):
        for y in range(64, 80):
            it.within("large", f"run fill {x} {y} {z} {x + 127} {y} {z + 127} gold_block", "filled|No blocks")
    built = it.saved("large")
    # Chunks that are loaded stay.
    it.within("hills", "run forceload remove all", "force load")
    it.says("plot large;1;1 clear", "sure|Clear")
    it.server.say("plot confirm")
    # Its chunks come one square after the other.
    corner = "if block 6 66 6 gold_block"
    while "passed" in it.within("large", corner, "Test (passed|failed)"):
        time.sleep(0.02)
    it.save()
    it.server.kill()
    half = Saved(it.server, "large")
    plot = square((1, 1), size=256)
    gold = lambda saved: sum("gold_block" in saved.column(x, z) for x, z in plot)
    it.check(gold(built) == len(plot), "all of the plot was built on")
    it.check(0 < gold(half) < len(plot), f"it is killed while {gold(half)} of {len(plot)} columns are still to come")
    it.server.start()
    it.ready()
    it.come("large", -16, 271)
    it.over("plot large;1;1 clear", "Clear plot", 240)
    now = it.saved("large")
    it.same("the plot after the crash", new, now, plot, 0.005)
    outside = [(x, z) for x in range(-16, 272) for z in range(-16, 2)]
    it.same("all beside it", new, now, outside)
    it.says("plot trim hills", "Remove all chunks")
    it.says("plot confirm", r"is trimmed: \d+ chunks", seconds=90)
    it.come("hills", 576, 655)
    now = it.saved("hills")
    it.is_made("roads of trimmed chunks", now, far, "quartz_block")
    it.same("their plots", old, now, square((13, 13)), 0.01)
    it.come("hills", 1176, 1199)
    it.is_made("roads of new chunks after a start", it.saved("hills"), [(1176, z) for z in range(1176, 1200)], "quartz_block")
