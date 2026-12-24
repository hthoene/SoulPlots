"""Works other plugins order, also when the server is killed in between: each of them runs and ends
once. Part of `interface.py`."""

import json
import re
import time
import uuid

from trial_works import TOP, Works

WORLD, LARGE = "minecraft:overworld", "large"
SIZE, CELL = 256, 263


class Orders:
    def __init__(self, server, area="world", world=WORLD):
        self.server, self.here = server, f"area={area} world={world}"
        self.ids = {}

    def check(self, is_right, what):
        self.server.check(is_right, what)

    def give(self, name, plot, line, *patterns, again=False):
        """Has the market order a work. `name` is that of the order in this trial."""
        id = self.ids[name] if again else self.ids.setdefault(name, str(uuid.uuid4()))
        what = f"{name}{', the same once more' if again else ''}"
        patterns = patterns or [rf"market Work: \w+ is on the way as {id}"]
        self.server.try_it(what, f"market work {plot} do={line} id={id} {self.here}", *patterns)

    def told(self, name, plot, start=0, end="done"):
        self.server.expect(f"{name} is over", rf"market is told: {self.ids[name]} \w+ of {plot} in \w+ is {end}", start, 60)

    def state(self, name):
        """The word for how far it is, and the whole line."""
        line = self.server.ask(f"market order {self.ids[name]}", "market Order: ")
        line = line[line.index("market Order: ") + 14 :]
        return line.split()[0], line

    def runs(self, name, plot, line):
        start = len(self.server.lines)
        self.give(name, plot, line)
        self.told(name, plot, start)

    def end(self, name, seconds=120):
        """Waits for the end, whoever is told of it."""
        end = time.time() + seconds
        while (state := self.state(name))[0] != "ended" and time.time() < end:
            time.sleep(0.1)
        self.check(state[0] == "ended" and " is done" in state[1], f"{name} is remembered: {state[1]}")

    def noted(self, name, kind):
        """How many lines of the file have this order, as one of the `works` or of the `orders` that are
        over. The newest line can be half there."""
        lines = (self.server.data / "plots.log").read_text().splitlines()
        # Before each one is its checksum.
        lines = [line[line.find("{") :] for line in lines if line.endswith("}}")]
        id = uuid.UUID(self.ids[name]).hex
        return sum(id in json.dumps(json.loads(line).get(kind)) for line in lines)

    def is_noted(self, name):
        end = time.time() + 10
        while not self.noted(name, "works") and time.time() < end:
            time.sleep(0.005)
        self.check(self.noted(name, "works") > 0, f"{name} is written down")

    def again(self, name, plot, line):
        """The same id begins nothing: the end is told at once, and it is the same one."""
        before = self.state(name)[1]
        self.give(name, plot, line, rf"market is told: {self.ids[name]} \w+ of \S+ in \w+ is done", again=True)
        is_one = self.state(name)[1] == before and self.noted(name, "orders") == 1
        self.check(is_one, f"{name} has ended once")


def orders(server):
    """All works, and what is refused."""
    trial = Orders(server)
    market = server.market
    ground = Works(server, None, server.check)
    ground.ask("forceload add 112 112 180 180", "force loaded", "overworld")
    is_there = lambda x, y, z, kind: ground.block(x, y, z, kind, "overworld")
    for plot in ("6;5", "5;6"):
        market("another plot", f"open nobody free plot={plot}", f"Open: {plot} is claimed")

    trial.runs("setting", "5;5", "set component=floor blocks=gold_block")
    server.check(is_there(117, 62, 117, "gold_block"), "the floor is of gold")
    trial.end("setting")
    trial.again("setting", "5;5", "set component=floor blocks=gold_block")
    trial.runs("biome", "5;5", "biome biome=desert")
    server.check(ground.passes("if biome 117 62 117 desert", "overworld"), "it has another biome")
    trial.runs("merging", "5;5", "merge way=east")
    market("they are one", "show 6;5", r"5;5 is \[5;5 6;5\]")
    # The end names the whole plot.
    start = len(server.lines)
    trial.give("unlinking", "6;5", "unlink")
    trial.told("unlinking", "5;5", start)
    market("they are two", "show 6;5", r"6;5 is \[6;5\]")
    trial.runs("copying", "5;5", "copy to=5;7")
    server.check(is_there(117, 62, 171, "gold_block"), "the copy has the floor of gold")
    market("it has the same owner", "show 5;7", "owned true, owners 1")
    trial.runs("moving", "5;7", "move to=6;6")
    server.check(is_there(144, 62, 144, "gold_block"), "the floor has come along")
    market("where it was", "show 5;7", "owned false")
    trial.runs("swapping", "5;6", "swap to=6;6")
    server.check(is_there(117, 62, 144, "gold_block"), "now the other one has it")
    trial.runs("clearing", "5;6", "clear")
    server.check(not is_there(117, 62, 144, "gold_block"), "it is as new")
    trial.runs("giving up", "5;6", "delete")
    market("nobody owns it", "show 5;6", "owned false")

    start = len(server.lines)
    trial.give("pasting nothing", "5;5", "paste schematic=nowhere")
    trial.told("pasting nothing", "5;5", start, 'failed Some."')
    trial.give("pasting nothing", "5;5", "paste schematic=nowhere", "is failed", again=True)
    market("nobody owns this one", "work 5;6 do=clear", "SoulPlots refuses, not-found: ")
    market("no such plot", "work 5:6 do=clear", "SoulPlots refuses, not-found: ")
    market("a goal that has an owner", "work 5;5 do=copy to=6;5", "SoulPlots refuses, exists: ")
    market("no neighbour", "work 5;5 do=merge way=west", "SoulPlots refuses, ")
    market("a word is missing", "work 5;5 do=merge", "failed: .*way")
    market("no such work", "work 5;5 do=paint", "failed: .*work")
    market("no such block", "work 5;5 do=set component=floor blocks=nonsense", "SoulPlots refuses, unreadable: ")
    market("no such order", f"order {uuid.uuid4()}", "SoulPlots refuses, not-found: ")

    # Typed at once, so that the first one still runs.
    start = len(server.lines)
    for component in ("main", "floor"):
        server.say(f"market work 5;5 do=set component={component} blocks=stone {trial.here}")
    server.expect("a plot that is being worked on", "SoulPlots refuses, busy: ", start)
    server.expect("the first one goes on", "is told: .* set of 5;5 in world is done", start, 60)
    server.api("max-open-orders = 1")
    start = len(server.lines)
    for plot in ("5;5", "6;5"):
        server.say(f"market work {plot} do=clear {trial.here}")
    server.expect("too many orders", "SoulPlots refuses, limit: 1 orders are open", start)
    server.expect("the first one goes on", "is told: .* clear of 5;5 in world is done", start, 60)
    server.api("enabled = true")


def crash(server):
    """Killed with all of them just begun."""
    trial = Orders(server)
    ground = Works(server, None, server.check)
    ground.ask("forceload add 0 2700 180 2720", "force loaded", "overworld")
    works = {
        "set": ("100;100", "set component=floor blocks=gold_block"),
        "biome": ("102;100", "biome biome=desert"),
        "merge": ("104;100", "merge way=east"),
        "copy": ("107;100", "copy to=107;99"),
        "move": ("109;100", "move to=109;99"),
        "swap": ("111;100", "swap to=112;100"),
        "clear": ("114;100", "clear"),
        "delete": ("116;100", "delete"),
    }
    for kind, (plot, line) in works.items():
        trial.give(kind, plot, line)
    trial.is_noted("delete")
    server.kill()
    server.start()
    for kind, (plot, line) in works.items():
        trial.end(kind)
        trial.again(kind, plot, line)
    server.market("joined once", "show 104;100", r"104;100 is \[104;100 105;100\]")
    server.market("copied once", "show 107;99", "owned true")
    server.market("moved once", "show 109;100", "owned false")
    server.market("given up once", "show 116;100", "owned false")
    # What has been told is on the disk.
    server.kill()
    server.start()
    for kind, (plot, line) in works.items():
        trial.again(kind, plot, line)
    # Chunks the world had not saved are made once more, also those of the works before.
    ground.idle("world", "5;5")


class Middle:
    """Only the native build: it has plot worlds. Each work is killed while it changes the ground of a
    large plot with things that must neither be lost nor come twice."""

    HERE = {"world": LARGE, "size": SIZE, "cell": CELL}

    def __init__(self, server):
        self.server, self.trial = server, Orders(server, LARGE, f"minecraft:{LARGE}")
        self.ground = Works(server, None, server.check)
        self.ground.ready(LARGE)
        self.load()
        for plot in ("1;1", "2;1"):
            line = f"market open nobody free plot={plot} {self.trial.here}"
            server.try_it("a plot", line, f"Open: {plot} is claimed")
        self.one, self.two, self.three = (self.ground.corner(id, CELL) for id in ("1;1", "2;1", "1;2"))

    def load(self):
        self.server.wait_for(f"Loaded world {LARGE}", 20)
        self.ground.load(0, 2 * CELL + 16, LARGE)

    def cut(self, name, plot, line):
        """Kills it while it runs, with some of it on the disk."""
        server, trial = self.server, self.trial
        server.ask("save-all flush", "Saved", 30)
        trial.give(name, plot, line)
        end = time.time() + 30
        while (state := trial.state(name)[0]) == "waiting" and time.time() < end:
            pass
        start = len(server.lines)
        server.say("save-all flush")
        server.wait_for("Sav(ing|ed)", 10, start)
        server.kill()
        server.check(state == "running", f"killed while {name} was {state}")
        server.start()
        self.load()
        trial.end(name)
        trial.again(name, plot, line)

    def furnish(self):
        self.count = self.ground.furnish("1;1", **self.HERE)

    def has(self, what, *ids):
        self.ground.has_all(what, ids, self.count, **self.HERE)

    def is_same(self, what, one, two):
        self.server.check(self.ground.is_same(one, two, SIZE, LARGE), what)

    def is_road(self, kind, what):
        self.server.check(self.ground.block(263, TOP - 1, 200, kind, LARGE), what)

    def here(self):
        """Works on one place."""
        server, ground, one = self.server, self.ground, self.one
        self.cut("setting", "1;1", "set component=main blocks=andesite,diorite")
        server.check(not ground.block(one[0] + 250, -60, one[1] + 250, "stone", LARGE), "all has other blocks")
        self.furnish()
        self.cut("merging", "1;1", "merge way=east")
        self.is_road("grass_block", "the road is gone")
        self.cut("unlinking", "1;1", "unlink")
        self.is_road("quartz_block", "the road is back")
        self.has("joined and parted", "1;1")
        self.cut("giving up", "2;1", "delete")
        self.trial.runs("a copy to compare with", "1;1", "copy to=1;2")
        server.ask(f"plot {LARGE};1;1 schematic save", "(?i)saved")
        file = max((server.data / "schematics").rglob("*.schem"), key=lambda file: file.stat().st_mtime)
        self.cut("clearing", "1;1", "clear")
        ground.load(3 * CELL // 16 * 16, 4 * CELL, LARGE)
        server.check(ground.is_untouched(one, SIZE, LARGE, CELL), "all is cleared")
        self.has("cleared", "1;2")
        self.cut("pasting", "1;1", f"paste schematic={file.stem}")
        self.is_same("all is pasted", one, self.three)
        self.has("pasted", "1;1", "1;2")

    def away(self):
        """Works between two places."""
        self.trial.runs("the ground", "1;1", "set component=main blocks=andesite,diorite")
        self.trial.runs("a free plot", "2;1", "delete")
        self.furnish()
        self.cut("copying", "1;1", "copy to=2;1")
        self.is_same("the copy is the same", self.one, self.two)
        self.has("copied", "1;1", "2;1")
        self.cut("moving", "2;1", "move to=1;2")
        self.is_same("the moved plot is the same", self.one, self.three)
        self.has("moved", "1;1", "1;2")
        self.cut("biome", "1;2", "biome biome=desert")
        self.cut("swapping", "1;1", "swap to=1;2")
        for place in (6, 250):
            at = f"{self.one[0] + place} 70 {self.one[1] + place}"
            self.server.check(self.ground.passes(f"if biome {at} desert", LARGE), "the biome has come along")
        self.has("swapped", "1;1", "1;2")
