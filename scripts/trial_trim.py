"""Removing the chunks no plot needs on a real server, also when it is killed in between."""

import json
import os
import re
import time

# Plots of 42 blocks and roads of 7: 1;1 begins at 4, 4. Grass lies at 62.
WORLD = "town"
OWNER = "00000000-0000-0000-0000-000000000001"
FILES = {
    "config.toml": "op-permissions = true\nmessages.repeat-after-ms = 0\n",
    "worlds.toml": f"[worlds.{WORLD}]\n",
    "plots.log": json.dumps({"plots": {f"{WORLD};{id}": {"owner": OWNER} for id in ("1;1", "2;1", "13;13")}}) + "\n",
}
# On the plots 1;1 and 2;1, on what was the road between them, and on their wall. 13;13 lies in another
# region, and its chunks touch two more.
OWN = [(4, 63, 4), (45, 63, 45), (94, 90, 4), (50, 63, 20), (60, 61, 45), (3, 64, 20), (592, 63, 592), (633, 100, 633)]
# On free ground in chunks that belong to a plot as well, on free ground in others, and in one that is
# kept loaded.
SHARED = [(10, 63, 60), (-9, 63, 20), (103, 64, 10)]
FREE = [(10, 63, 70), (-20, 63, 20), (300, 63, 300), (1100, 63, 1100), (1100, 90, -700)]
LOADED = (800, 63, 800)
# Squares of 256 chunks in regions of their own.
MANY = [(x * 512, z * 512) for x in (-4, -3, 3, 4) for z in (-3, 3)]
MARK = "diamond_block"
# In each of the squares one plot with an owner, one somebody claims while it is trimmed, and a free one.
# That one is not next to them: a chunk with the road beside a claimed plot stays.
FIRST = [(x // 49 + 2, z // 49 + 2) for x, z in MANY]
OWNED, CLAIMED, SPARE = ([(x + by, z) for x, z in FIRST] for by in (0, 2, 4))
TOWNS = {**FILES, "plots.log": json.dumps({"plots": {f"{WORLD};{x};{z}": {"owner": OWNER} for x, z in OWNED}}) + "\n"}


def test_trim(new_server, report):
    """`new_server` starts one with a name and these files."""
    if keeps_plots(new_server("trim", FILES), report):
        survives_crashes(new_server("trim-crash", FILES), report)
        for wanted in ("done", "stop"):
            keeps_changes(new_server(f"trim-changes-{wanted}", TOWNS), report, wanted)


class Trial:
    def __init__(self, server, report):
        self.server, self.report = server, report

    def check(self, is_right, what):
        if not is_right:
            raise ValueError(what)
        self.report("ok ", what)

    def ask(self, command, pattern, seconds=10):
        return self.server.ask(f"execute in minecraft:{WORLD} {command}", pattern, seconds)

    def says(self, line, *patterns, seconds=20):
        start = len(self.server.lines)
        self.server.say(line)
        for pattern in patterns:
            self.report("ok ", self.server.wait_for(pattern, seconds, start).split("]: ", 1)[-1])

    def load(self, places):
        """Keeps these chunks loaded, and waits for them."""
        for x, _, z in places:
            self.ask(f"run forceload add {x} {z}", "force load")
        for x, _, z in places:
            while "passed" not in self.ask(f"if loaded {x} 0 {z}", "Test (passed|failed)"):
                time.sleep(0.05)

    def leave(self):
        self.ask("run forceload remove all", "force load")

    def put(self, places):
        for x, y, z in places:
            self.ask(f"run setblock {x} {y} {z} {MARK}", "Changed the block")

    def there(self, places):
        return [at for at in places if "passed" in self.ask(f"if block {at[0]} {at[1]} {at[2]} {MARK}", "Test (passed|failed)")]

    def save(self):
        # What the server has not saved would be gone with a crash.
        self.server.ask("save-all flush", "Saved")

    def restart(self):
        self.server.start()
        self.server.wait_for(f"Loaded world {WORLD}", 20)

    def beings(self):
        """What the stand and the chest on the plot hold."""
        stand = self.ask("run data get entity @e[type=armor_stand,limit=1,name=Kim] Pos", "entity data|No entity")
        chest = self.ask("run data get block 20 63 20 Items", "block data|not a block entity")
        return [line.split("]: ", 1)[-1] for line in (stand, chest)]

    def progress(self):
        """How many parts are done and how many there are; `None` once it is over."""
        line = self.server.ask(f"plot trim {WORLD}", "parts are done|Remove all chunks")
        found = re.search(r"(\d+) of (\d+) parts", line)
        return found and [int(number) for number in found.groups()]

    def stores(self):
        """The stores of chunks that are being removed, also those a crash has left unfinished."""
        return [folder for folder, _, files in os.walk(self.server.folder / "trim") if files]

    def end(self):
        self.server.stop()
        log = (self.server.folder / "console.log").read_text()
        wrong = re.findall(r".*(?:/ERROR\]|panicked).*", log)
        self.check(not wrong, f"nothing went wrong: {wrong[:3]}")


def keeps_plots(server, report):
    """Answers whether the server can do it at all."""
    it = Trial(server, report)
    server.wait_for(f"Loaded world {WORLD}", 20)
    it.says(f"plot {WORLD};1;1 merge east", "consists of 2 plots now")
    it.load([*OWN, *SHARED, *FREE, LOADED, (20, 63, 20)])
    # The road between them becomes part of the plot.
    while "passed" not in it.ask("if block 50 62 20 grass_block", "Test (passed|failed)"):
        time.sleep(0.05)
    it.put([*OWN, *SHARED, *FREE, LOADED])
    it.ask('run summon armor_stand 30.5 63 30.5 {CustomName:"Kim",NoGravity:1b}', "Summoned")
    it.ask("run setblock 20 63 20 chest{Items:[{Slot:3b,id:\"minecraft:diamond\",count:7}]}", "Changed the block")
    it.ask("run summon armor_stand 300.5 63 310.5 {CustomName:\"Bo\",NoGravity:1b}", "Summoned")
    beings = it.beings()
    it.save()
    it.leave()
    it.load([LOADED])

    it.says(f"plot trim {WORLD}", "Remove all chunks of town that no claimed plot needs")
    start = len(server.lines)
    server.say("plot confirm")
    if "cannot" in server.wait_for("cannot remove chunks from worlds|is being trimmed in", 20, start):
        report("ok ", "this Soulshale cannot do it, and SoulPlots says so")
        server.stop()
        it.restart()
        it.says(f"plot trim {WORLD}", "Remove all chunks")
        it.says("plot confirm", "cannot remove chunks from worlds")
        it.load([*OWN, *SHARED, *FREE])
        it.check(it.there([*SHARED, *FREE]) == [*SHARED, *FREE], "nothing has changed")
        it.check(not it.stores(), "no store is left behind")
        it.end()
        return False
    done = server.wait_for(r"is trimmed: \d+ chunks", 60, start)
    report("ok ", done.split("]: ", 1)[-1])
    it.check(int(re.search(r"trimmed: (\d+)", done)[1]) >= len(FREE), "chunks are gone")
    kept = server.wait_for("free chunks stay", 5, start)
    it.check(int(re.search(r"(\d+) free chunks", kept)[1]) >= 1, "the one that is loaded stays")
    it.check(not it.stores(), "no store is left behind")
    server.stop()
    it.restart()
    every = [*OWN, *SHARED, *FREE, LOADED]
    it.load([*every, (20, 63, 20)])
    it.check(it.there(OWN) == OWN, "everything on the plots is there")
    it.check(it.beings() == beings, f"stand and chest are there: {beings}")
    it.check(it.there(SHARED) == SHARED, "so is what stands beside them in the same chunks")
    it.check(it.there([LOADED]) == [LOADED], "and in the chunk that was loaded")
    it.check(it.there(FREE) == [], "free ground is as it was made")
    for x, _, z in FREE:
        block = "quartz_block" if min((x % 49), (z % 49)) < 3 else "grass_block"
        it.check("passed" in it.ask(f"if block {x} 62 {z} {block}", "Test (passed|failed)"), f"{x} {z} has its {block}")
    it.check("No entity" in it.ask("run data get entity @e[type=armor_stand,limit=1,name=Bo] Pos", "entity data|No entity"), "the stand on free ground is gone")

    it.save()
    it.leave()
    it.says(f"plot trim {WORLD} regenerate", "make the free ground beside plots anew")
    it.says("plot confirm", "is being trimmed in", r"is trimmed: \d+ chunks", seconds=90)
    it.load([*every, (20, 63, 20)])
    it.check(it.there(OWN) == OWN and it.beings() == beings, "everything on the plots is still there")
    it.check(it.there([*SHARED, *FREE, LOADED]) == [], "all free ground is as it was made")
    it.says(f"plot {WORLD};2;2 info", "2;2")
    it.end()
    return True


def survives_crashes(server, report):
    it = Trial(server, report)
    server.wait_for(f"Loaded world {WORLD}", 20)
    # Two in each chunk that is looked at: it has both or none.
    marks = [[(x + by + 5, 63, z + by + 5), (x + by + 5, 100, z + by + 9)] for x, z in MANY for by in (0, 80, 240)]
    it.load(OWN)
    it.put(OWN)
    for x, z in MANY:
        it.ask(f"run forceload add {x} {z} {x + 255} {z + 255}", "force load")
    for pair in marks:
        it.load(pair[:1])
        it.put(pair)
    it.save()
    it.leave()

    # The first parts are the chunks around the squares, which came with them.
    for least in (6, 3):
        it.says(f"plot trim {WORLD}", "Remove all chunks")
        it.says("plot confirm", "is being trimmed in")
        while (now := it.progress()) and now[0] < least:
            pass
        while now and not it.stores() and (now := it.progress()):
            pass
        it.check(now is not None, f"it is killed after {now} parts")
        server.kill()
        it.restart()
        it.load([*OWN, *(pair[0] for pair in marks)])
        it.check(it.there(OWN) == OWN, "everything on the plots is there")
        left = [len(it.there(pair)) for pair in marks]
        it.check(set(left) <= {0, 2} and 0 in left, f"each chunk is there or gone as a whole: {left}")
        it.leave()
    it.says(f"plot trim {WORLD}", "Remove all chunks")
    it.says("plot confirm", "is being trimmed in", r"is trimmed: \d+ chunks", seconds=90)
    it.check(not it.stores(), "no store is left behind")
    it.load([*OWN, *(pair[0] for pair in marks)])
    it.check(it.there(OWN) == OWN, "everything on the plots is there")
    it.check(not any(it.there(pair) for pair in marks), "all other chunks are made anew")
    it.end()


def inside(id, block=0):
    """Two places in a chunk of a plot that belongs to no other plot."""
    x, z = (-(-(4 + 49 * (at - 1)) // 16) * 16 + 5 for at in id)
    return [(x + block, 63, z), (x + block, 100, z + 4)]


def keeps_changes(server, report, wanted):
    """Plots are claimed and built on while the world is trimmed. Then it goes on to its end, or the
    server stops in the middle and starts again."""
    it = Trial(server, report)
    server.wait_for(f"Loaded world {WORLD}", 20)
    for x, z in MANY:
        it.ask(f"run forceload add {x} {z} {x + 255} {z + 255}", "force load")
    old = [pair for ids in (OWNED, CLAIMED, SPARE) for pair in map(inside, ids)]
    it.load([pair[0] for pair in old])
    it.put([at for pair in old for at in pair])
    it.save()
    it.leave()

    it.says(f"plot trim {WORLD}", "Remove all chunks")
    start = len(server.lines)
    server.say("plot confirm")
    server.wait_for("is being trimmed in", 20, start)
    is_over = lambda: any("is trimmed: " in line for line in server.lines[start:])
    # From the last region to the first, so that some come before the trim and some after it.
    built, meanwhile = [], 0
    for own, new in list(zip(OWNED, CLAIMED))[::-1]:
        end = time.time() + 20
        while "belongs to" not in server.ask(f"plot {WORLD};{new[0]};{new[1]} setowner Olga", f"{new[0]};{new[1]}|still|trimmed"):
            if time.time() > end:
                it.check(False, f"{new} can be claimed again")
        meanwhile += not is_over()
        places = inside(own, 2) + inside(new, 2)
        it.load(places[::2])
        it.put(places)
        built += places
        if wanted == "stop" and len(built) >= 8:
            break
    it.check(meanwhile > 0, f"{meanwhile} plots are claimed while it is trimmed")
    if wanted == "stop":
        while (now := it.progress()) and now[0] < now[1] // 2:
            pass
        it.check(now is not None, f"the server stops after {now} parts")
    else:
        server.wait_for(r"is trimmed: \d+ chunks", 90, start)
    server.stop()
    wrong = re.findall(r".*(?:/ERROR\]|panicked).*", (server.folder / "console.log").read_text())
    it.check(not wrong, f"nothing went wrong until the stop: {wrong[:3]}")
    it.restart()
    it.load([pair[0] for pair in old] + built[::2])
    it.check(it.there(built) == built, f"all {len(built)} blocks that were built meanwhile are there")
    kept = [at for pair in map(inside, OWNED) for at in pair]
    it.check(it.there(kept) == kept, "plots with an owner are as they were")
    left = [len(it.there(inside(id))) for id in CLAIMED + SPARE]
    it.check(set(left) <= {0, 2}, f"each chunk is there or gone as a whole: {left}")
    for id in CLAIMED[-len(built) // 4 :]:
        server.ask(f"plot {WORLD};{id[0]};{id[1]} info owner", "Owner: (Olga|unknown)")
    it.leave()
    it.save()
    it.says(f"plot trim {WORLD}", "Remove all chunks")
    it.says("plot confirm", "is being trimmed in", r"is trimmed: \d+ chunks", seconds=90)
    it.check(not it.stores(), "no store is left behind")
    it.load([pair[0] for pair in map(inside, SPARE)] + built[::2] + kept[::2])
    it.check(not any(it.there(inside(id)) for id in SPARE), "free plots are as they were made")
    it.check(it.there(built + kept) == built + kept, "and all others as they were")
    it.end()
