"""What plots cost a server, for the targets of docs/architecture.md, section 10. `server.py costs`.

Times depend on what else the machine does, so the load stands beside each. Where it is possible,
instructions and bytes are counted under valgrind instead, which are the same on every machine.
"""

import hashlib
import json
import os
import pathlib
import random
import re
import sqlite3
import statistics
import subprocess
import sys
import threading
import time
import uuid
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

import tester
from trial_players import Player
from trial_works import FIRST, GROUND, TOP, WORLD, Works

MANY = 100_000
# Plot worlds of 42 + 7 blocks, and the flat world.
AREA = f"[worlds.{WORLD}]\n"
CONFIG = "op-permissions = true\n[messages]\nrepeat-after-ms = 0\n"
CHUNKS = 32


def say(*words):
    print(*words, f"(load {os.getloadavg()[0]:.0f})", flush=True)


def middle(numbers, unit="s", digits=2):
    low, high = min(numbers), max(numbers)
    return f"{statistics.median(numbers):.{digits}f} {unit}, {low:.{digits}f} to {high:.{digits}f}"


def offline(name):
    return str(uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{name}".encode()).digest(), version=3))


def somebody(dice):
    return str(uuid.UUID(int=dice.getrandbits(128), version=4))


def places(count):
    """The plots around the middle, about as `/plot auto` gives them away."""
    edge = int(count**0.5) + 1
    low = -(edge // 2)
    return [(x, z) for x in range(low, low + edge) for z in range(low, low + edge)][:count]


def plots_log(area, count, special=None):
    """So many plots with three members and three flags each, or what is `special` about some."""
    dice, lines = random.Random(1), []
    for x, z in places(count):
        plot = {"owner": somebody(dice), "flags": {name: dice.random() < 0.5 for name in ("pvp", "pve", "vehicle-use")}}
        plot |= {role: [somebody(dice)] for role in ("added", "trusted", "denied")}
        plot |= (special or {}).get((x, z), {})
        lines.append(json.dumps({"plots": {f"{area};{x};{z}": plot}}, separators=(",", ":")))
    return "\n".join(lines) + "\n"


class Calls:
    """A file of callgrind: what each library did itself, and each function with all it called."""

    def __init__(self, file):
        self.own, self.whole, self.calls = Counter(), Counter(), Counter()
        self.names, objects = {}, {}
        library = called_library = called = function = None
        is_call = False

        def named(text, names):
            number, _, name = text.partition(" ")
            if name:
                names[number] = name
            return number

        with open(file) as lines:
            for line in lines:
                if line[0] in "0123456789+-*":
                    cost = int(line.split()[-1])
                    if is_call:
                        # A function that calls itself would count twice.
                        self.whole[function] += cost if called != function else 0
                        is_call = False
                    else:
                        self.own[library] += cost
                        self.whole[function] += cost
                elif line.startswith("fn="):
                    number = named(line[3:].strip(), self.names)
                    function = library, number
                elif line.startswith("ob="):
                    library = objects[named(line[3:].strip(), objects)].rsplit("/", 1)[-1]
                elif line.startswith("cob="):
                    called_library = objects[named(line[4:].strip(), objects)].rsplit("/", 1)[-1]
                elif line.startswith("cfn="):
                    called = called_library or library, named(line[4:].strip(), self.names)
                    called_library = None
                elif line.startswith("calls="):
                    self.calls[called] += int(line[6:].split()[0])
                    is_call = True

    def handlers(self, library):
        """By event: how often our handlers were called, and the instructions of each on average."""
        found = {}
        for (owner, number), whole in self.whole.items():
            match = re.search(r"run_event::<.*?::event::\w+::(\w+),", self.names[number])
            if owner and library in owner and match:
                calls, cost = found.get(match[1], (0, 0))
                found[match[1]] = calls + self.calls[owner, number], cost + whole
        return {event: (calls, cost // max(calls, 1)) for event, (calls, cost) in sorted(found.items())}


class Counted:
    """A server under callgrind."""

    def __init__(self, new_server, name, files, **more):
        under = ("valgrind", "--tool=callgrind", "--callgrind-out-file=callgrind.out")
        self.server = new_server(f"-costs-{name}", files, under=under, **more)

    def control(self, what):
        subprocess.run(["callgrind_control", what, str(self.server.process.pid)], check=True, capture_output=True)

    def count(self, act):
        self.control("-z")
        act()
        self.control("-d")
        files = self.server.folder.glob("callgrind.out.*")
        return Calls(max(files, key=lambda file: int(file.suffix[1:])))


def sprint(server, ticks):
    server.ask(f"tick sprint {ticks}", "Sprint completed", 600)


def tick_length(server):
    """Of the last 100 ticks."""
    return server.ask("tick query", "[Pp]ercentiles", 60).split(": ", 1)[1]


def tick_threads(server):
    """How many seconds the threads that tick have run so far, and waited for a core while others had it."""
    found = [0, 0]
    for task in pathlib.Path(f"/proc/{server.process.pid}/task").iterdir():
        if (task / "comm").read_text().startswith(("Server thread", "World ")):
            for place, ns in enumerate((task / "schedstat").read_text().split()[:2]):
                found[place] += int(ns) / 1e9
    return found


def load(server, world, chunks=CHUNKS):
    """Keeps so many chunks to each side of the middle loaded."""
    half = chunks // 2
    for x in range(-half, half, 16):
        for z in range(-half, half, 16):
            ends = f"{x * 16} {z * 16} {x * 16 + 255} {z * 16 + 255}"
            server.ask(f"execute in minecraft:{world} run forceload add {ends}", "force loaded", 300)
    for x in range(-half * 16, half * 16, 16):
        for z in (-half * 16, half * 16 - 1):
            while "failed" in server.ask(f"execute in minecraft:{world} if loaded {x} 0 {z}", r"Test (passed|failed)", 300):
                time.sleep(0.2)


def idle(new_server, _):
    """T1, T2 and T13: what the plugin does and holds while nobody is there."""
    kinds = {
        "no plugin": ("alone", {}, {"has_plugin": False}),
        "no area": ("empty", {}, {}),
        f"an area with {MANY} plots": ("full", {"worlds.toml": "[worlds.world]\n", "plots.log": plots_log("world", MANY)}, {}),
    }
    ticks = 400

    def work(kind):
        name, files, more = kinds[kind]
        counted = Counted(new_server, name, files, **more)
        server = counted.server
        load(server, "overworld")
        server.ask("tick freeze", "frozen|[Tt]ick")
        # What is left to do after the start shall not count.
        sprint(server, 200)
        found = [counted.count(lambda: sprint(server, ticks)) for _ in range(3)]
        server.kill()
        whole = [sum(one.own.values()) // ticks for one in found]
        ours = [sum(cost for library, cost in one.own.items() if library and "soulplots" in library) // ticks for one in found]
        calls = [sum(n for (library, _), n in one.calls.items() if library and "soulplots" in library) for one in found]
        return kind, whole, ours, calls

    def held(kind):
        name, files, more = kinds[kind]
        server = new_server(f"-costs-held-{name}", files, under=("valgrind", "--tool=massif"), **more)
        time.sleep(20)
        file = server.folder / "massif.now"
        subprocess.run(["vgdb", f"--pid={server.process.pid}", "snapshot", str(file)], check=True, capture_output=True)
        server.kill()
        # The server has an allocator of its own, so nearly all that is counted is the plugin's.
        text = file.read_text()
        return kind, sum(int(re.search(rf"{part}=(\d+)", text)[1]) for part in ("mem_heap_B", "mem_heap_extra_B"))

    with ThreadPoolExecutor(3) as pool:
        for kind, whole, ours, calls in pool.map(work, kinds):
            say(f"{kind}: {whole} instructions a tick, in the plugin itself {ours}, calls within {ticks} ticks {calls}")
        for kind, size in pool.map(held, kinds):
            say(f"{kind}: {size / 1e6:.2f} MB allocated with the system's allocator")


class Timed(Player):
    """A player who knows when each line came, in seconds."""

    def __init__(self, program, server, name):
        self.times = []
        super().__init__(program, server, name)

    def read(self):
        for line in self.process.stdout:
            at, _, text = line.rstrip("\n").partition(" ")
            with self.news:
                self.times.append(int(at) / 1e6)
                self.heard.append(text)
                self.news.notify_all()

    def when(self, pattern, start, seconds=120):
        find = lambda: next((n for n in range(start, len(self.heard)) if re.search(pattern, self.heard[n])), None)
        with self.news:
            if not self.news.wait_for(lambda: find() is not None, seconds):
                raise ValueError(f"{self.name} got no {pattern!r}: {self.heard[start:]}")
            return self.times[find()]


def claims(new_server, player):
    """T12: 50 players type `/plot auto` at once; their plots lie in chunks nobody has ever seen."""
    server = new_server("-costs-claims", {"worlds.toml": AREA, "plots.log": plots_log(WORLD, MANY), "config.toml": CONFIG})
    file = next((server.folder / "plugins").rglob("plots.log"))
    server.wait_for(f"Loaded world {WORLD}", 60)
    players = [Timed(player, server, f"P{number}") for number in range(50)]
    for one in players:
        server.ask(f"op {one.name}", "operator")
    written, begin, is_over = {}, file.stat().st_size, threading.Event()

    def watch():
        """When each plot is in the file."""
        with open(file) as lines:
            lines.seek(begin)
            while not is_over.is_set():
                now, new = time.time(), lines.read()
                for plot in re.findall(rf"{WORLD};(-?\d+;-?\d+)", new):
                    written.setdefault(plot, now)
                time.sleep(0.002)

    watcher = threading.Thread(target=watch)
    watcher.start()

    def all_type(line):
        starts = [len(one.heard) for one in players]
        for one in players:
            one.process.stdin.write(line + "\n")
            one.process.stdin.flush()
        return starts

    for turn in range(3):
        # As a control something that changes nothing.
        starts, took = all_type("/plot confirm"), []
        for one, start in zip(players, starts):
            took.append(1000 * (one.when(r"^chat SoulPlots »", start) - one.when("^sent", start)))
        say(f"50 commands that do nothing: answered after {middle(took, 'ms', 0)}")
        starts = all_type("/plot auto")
        answered, saved, there = [], [], []
        for one, start in zip(players, starts):
            sent = one.when("^sent", start)
            answered.append(1000 * (one.when("is yours now", start) - sent))
            plot = next(re.search(r"Plot (\S+) is yours", l)[1] for l in one.heard[start:] if "is yours now" in l)
            there.append(1000 * (one.when("You are at plot", start) - sent))
            while plot not in written:
                time.sleep(0.01)
            saved.append(1000 * (written[plot] - sent))
        say(f"50 claims at once, turn {turn + 1}: answered after {middle(answered, 'ms', 0)};",
            f"on the disk after {middle(saved, 'ms', 0)}; there after {middle(there, 'ms', 0)}")
    is_over.set()
    watcher.join()
    server.kill()


def works(new_server, player):
    """T7 to T11: seconds from the command to the moment the ground is ready."""
    files = {"config.toml": CONFIG, "worlds.toml": f"{AREA}[worlds.large]\nplot.size = 256\n"}
    server = new_server("-costs-works", files)

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)

    at = Works(server, player, check)
    at.ready(WORLD, "large")
    server.ask("gamerule max_block_modifications 100000000", "max_block")
    at.load(0, 160)
    olga = Player(player, server, "Olga")
    server.ask("op Olga", "operator")
    server.say("gamemode creative @a")
    at.go(olga, 20, TOP, 20)
    at.types(olga, "claim", "1;1 is yours now")
    for id in ("2;1", "1;2"):
        server.ask(f"plot {WORLD};{id} setowner Olga", "belongs to Olga")
    end = FIRST + 41

    def fill(x, block):
        at.ask(f"fill {x} {TOP} {FIRST} {x + 41} {TOP + 17} {end} {block}", "filled", seconds=60)
        time.sleep(2)

    def turns(what, line, *wanted, before=lambda: None, after=lambda: None):
        took = []
        for _ in range(5):
            before()
            took.append(at.types(olga, line, *wanted, seconds=120))
            after()
        say(f"{what}: {middle(took)}")

    def unlink():
        server.ask(f"plot {WORLD};1;1 unlink", "plot confirm")
        begin = time.time()
        server.ask("plot confirm", "single plots again")
        at.until("the road is back", f"if block 48 {GROUND} 20 quartz_block")
        at.idle(WORLD, "1;1")
        unlinked.append(time.time() - begin)

    unlinked = []
    turns("T7 clear 42 x 42, 18 high", "1;1 clear", "The plot is cleared", before=lambda: fill(FIRST, "stone"))
    turns("T9 clear a plot nobody has built on", "1;1 clear", "The plot is cleared")
    turns("T10 merge two", "1;1 merge e", "The road between the plots is gone", after=unlink)
    say(f"T10 unlink them: {middle(unlinked)}")
    # The plots open once the server has written them to the disk, which is no work of SoulPlots.
    turns("T10 swap two, one 18 high", "1;1 swap 1;2", "The ground is done", before=lambda: fill(FIRST, "stone"), after=lambda: at.idle(WORLD, "1;1"))

    # Four plots of 256 as one, half of their height full.
    for id in ("1;1", "2;1", "1;2", "2;2"):
        server.ask(f"plot large;{id} setowner Olga", "belongs to Olga")
    at.load(0, 530, "large")
    at.go(olga, 100, TOP, 100, "large")
    at.types(olga, "merge all", "The road between the plots is gone", seconds=300)
    # That has joined the first with its neighbours only.
    at.types(olga, "2;1 merge s", "The road between the plots is gone", seconds=300)
    check(at.passes("if block 263 62 263 grass_block", "large"), "all four are one plot")
    took = []
    for _ in range(3):
        for y in range(TOP, 129, 11):
            at.ask(f"fill 4 {y} 4 522 {min(y + 10, 128)} 522 stone", "filled", "large", 600)
        # Until the light is there.
        time.sleep(10)
        before = server.memory_mb("VmRSS")
        server.reset_peak()
        took.append(at.types(olga, "clear", "The plot is cleared", seconds=600))
        ticks = server.ask("tick query", "[Pp]ercentiles", 60).split(": ", 1)[1]
        say(f"T8 clear 519 x 519 up to y 128: {took[-1]:.1f} s, {ticks}; the server {before} MiB before, at most {server.memory_mb('VmHWM')} MiB")
    server.kill()


def storage(file, scheme, count):
    """A database as PlotSquared keeps it, with so many plots of three members and three flags."""
    dice = random.Random(1)
    with sqlite3.connect(f"file:{scheme}?mode=ro", uri=True) as old:
        tables = [sql for (sql,) in old.execute("SELECT sql FROM sqlite_master WHERE sql LIKE 'CREATE TABLE%' AND name NOT LIKE 'sqlite_%'")]
    with sqlite3.connect(file) as new:
        for sql in tables:
            new.execute(sql)
        for number, (x, z) in enumerate(places(count), 1):
            new.execute("INSERT INTO plot VALUES (?, ?, ?, ?, ?, ?)", (number, x, z, somebody(dice), WORLD, 1_700_000_000_000 + number))
            new.execute("INSERT INTO plot_settings (plot_plot_id) VALUES (?)", (number,))
            for table in ("plot_denied", "plot_helpers", "plot_trusted"):
                new.execute(f"INSERT INTO {table} VALUES (?, ?)", (number, somebody(dice)))
            for flag in ("pvp", "pve", "vehicle-use"):
                new.execute("INSERT INTO plot_flags (plot_id, flag, value) VALUES (?, ?, ?)", (number, flag, "true"))
    new.close()


def moving_over(new_server, _):
    """T14: `/plot import` of 100,000 plots, and the start that brings them in."""
    from project import ROOT

    server = new_server("-costs-import", {"config.toml": CONFIG})
    own = next((server.folder / "plugins").rglob("config.toml")).parent
    old = own.parent / "PlotSquared"
    (old / "config").mkdir(parents=True)
    storage(old / "storage.db", ROOT / "crates/soulplots-core/src/import/tests/original.db", MANY)
    (old / "config/worlds.yml").write_text(f"worlds:\n  {WORLD}: {{plot: {{size: 42}}, road: {{width: 7}}}}\n")
    size = (old / "storage.db").stat().st_size

    def ask(command, pattern):
        server.reset_peak()
        before, begin = server.memory_mb("VmRSS"), time.time()
        server.ask(command, pattern, 300)
        took = time.time() - begin
        time.sleep(1)
        ticks = server.ask("tick query", "[Pp]ercentiles", 60).split(": ", 1)[1]
        say(f"{command}: {took:.2f} s, the server {before} MiB before, at most {server.memory_mb('VmHWM')} MiB; ticks {ticks}")

    say(f"a database of {size / 1e6:.0f} MB")
    for _ in range(3):
        ask("plot import -n", "Nothing has changed yet")
    ask("plot import", "comes into its place at the next start")
    server.stop()
    for what in ("the start that takes them over", "a later start"):
        begin = time.time()
        server.start()
        server.wait_for(f"{MANY} plots in 1 areas", 300)
        done = next(line for line in server.lines if "Done (" in line)
        say(f"{what}: {time.time() - begin:.2f} s until all is ready, at most {server.memory_mb('VmHWM')} MiB;", re.search(r"Done \(.*?\)", done)[0])
        server.stop()


def single(new_server, player):
    """The largest single plot, 1000 x 1000: writing down the ground it had, and laying it again."""
    server = new_server("-costs-single", {"config.toml": CONFIG}, examples=["neighbour"])

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)

    at = Works(server, player, check)
    server.ask("gamerule random_tick_speed 0", "random_tick_speed")
    load(server, "overworld", 64)
    olga = Player(player, server, "Olga")
    server.ask("op Olga", "operator")
    server.say("gamemode creative Olga")
    server.ask("neighbour select cuboid minecraft:overworld -500,-61,-500 499,-61,499", "selects")
    for what, line, wanted in (
        ("writing down the ground", "area single shop", "is written down"),
        ("laying it again", "clear", "The plot is cleared"),
    ):
        # Until the light is there, or the claim is over.
        time.sleep(6)
        # The same server with nothing to do: how long its ticks are on this machine now.
        say(f"before {what}: {tick_length(server)}")
        before, so_far = server.memory_mb("VmRSS"), tick_threads(server)
        server.reset_peak()
        took = at.types(olga, line, wanted, seconds=600)
        ran, waited = (now - old for now, old in zip(tick_threads(server), so_far))
        size = sum(file.stat().st_size for file in server.folder.glob("plugins/**/originals/*")) / 1024
        say(f"{what}: {took:.1f} s, {tick_length(server)}; the threads that tick ran {ran:.1f} s and waited {waited:.1f} s for a core; the server {before} MiB before, at most {server.memory_mb('VmHWM')} MiB; {size:.0f} KiB on the disk")
        if line != "clear":
            at.go(olga, 0, -60, 0, "overworld")
            at.types(olga, "claim", "is yours now")
    server.kill()


def beside(new_server, _):
    """T4 and T16: what a handler of each plugin costs while both protect the same machines."""
    sys.path.insert(0, str(tester.source(CACHE) / "scripts"))
    import costs

    package = pathlib.Path(os.environ["SOULGUARD"]) / "soulguard.soul"
    more = {package: {"worlds/world/regions.yml": costs.regions(), "worlds/world/config.toml": costs.SETTINGS}}
    files = {"worlds.toml": "[worlds.world]\nflags = { explosion = true }\n", "plots.log": plots_log("world", MANY)}
    settings = "view-distance=3\nsimulation-distance=3\n"
    counted = Counted(new_server, "beside", files, beside=more, properties=settings)
    server = counted.server
    for rule in ("spawn_mobs false", "random_tick_speed 0", "max_block_modifications 100000"):
        server.say(f"gamerule {rule}")
    server.say("save-off")
    server.say("tick freeze")
    server.ask(f"forceload add {costs.LOW} {costs.LOW} {costs.HIGH} {costs.HIGH}", "force loaded", 300)
    while "failed" in server.ask(f"execute if loaded {costs.HIGH} 0 {costs.HIGH}", r"Test (passed|failed)", 300):
        time.sleep(0.5)
    for kind in ("hoppers", "pistons", "fluids", "explosions"):
        machines = costs.KINDS[kind](server)
        machines.build()
        # What the first time has left to do shall not count.
        machines.work()
        found = []
        machines.counted = lambda act: found.append(counted.count(act))
        machines.work()
        for library in ("soulplots", "soulguard"):
            events = {}
            for one in found:
                for event, (calls, each) in one.handlers(library).items():
                    before = events.get(event, (0, 0))
                    events[event] = before[0] + calls, before[1] + calls * each
            text = ", ".join(f"{event} {cost // max(calls, 1):,} ({calls:,} times)" for event, (calls, cost) in events.items())
            say(f"{kind}, {library}, instructions of an event: {text}")
    server.kill()


class Town:
    """100 players who build on their plots, each beside hoppers, a clock with a piston, and water."""

    COUNT, CELL, Y = 100, 49, -60
    IDS = [(x, z) for x in range(-4, 6) for z in range(-4, 6)]

    def __init__(self, new_server, player, name):
        special = {id: {"owner": offline(f"P{n}")} for n, id in enumerate(self.IDS)}
        has_plots, has_plugin = name == "plots", name != "without"
        files = {"worlds.toml": "[worlds.world]\n", "plots.log": plots_log("world", MANY, special)} if has_plots else {}
        settings = "view-distance=4\nsimulation-distance=4\n"
        self.server = server = new_server(f"-costs-town-{name.split()[0]}", files, has_plugin=has_plugin, properties=settings)
        # Fewer beings appear on plots, which would make the server with them look better.
        server.say("gamerule spawn_mobs false")
        load(server, "overworld")
        port = str(server.port)
        self.players = subprocess.Popen([player, port, "P", "localhost", str(self.COUNT)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        while "ready" not in self.players.stdout.readline():
            pass
        threading.Thread(target=self.players.stdout.read, daemon=True).start()
        self.at = [(x * self.CELL - 24, z * self.CELL - 24) for x, z in self.IDS]
        for n, (x, z) in enumerate(self.at):
            y = self.Y
            for command in (
                f"tp P{n} {x}.5 {y} {z}.5 -90 45",
                f"item replace entity P{n} weapon.mainhand with stone 64",
                *(f"setblock {x + a} {y} {z + 6 + b} hopper[facing={way}]{{Items:[{{Slot:0b,id:'stone',count:1}}]}}" for a, way in ((3, "east"), (4, "west")) for b in range(4)),
                f"setblock {x + 3} {y + 1} {z - 6} observer[facing=east]",
                f"setblock {x + 2} {y + 1} {z - 6} sticky_piston[facing=west]",
                f"setblock {x + 1} {y + 1} {z - 6} stone",
                f"setblock {x + 4} {y + 1} {z - 6} observer[facing=west]",
                f"fill {x - 8} {y} {z - 12} {x + 8} {y} {z - 10} stone",
                f"fill {x - 7} {y} {z - 11} {x + 7} {y} {z - 11} air",
            ):
                server.say(command)
        server.ask("time query gametime", "gametime|time is|Time", 300)

    def order(self, line):
        self.players.stdin.write(line + "\n")
        self.players.stdin.flush()

    def is_alive(self):
        """How many of the players place and break a block, and how many clocks run."""

        def count(offsets, kind):
            start = len(self.server.lines)
            for (x, z) in self.at:
                self.server.say(f"execute if block {x + offsets[0]} {self.Y + offsets[1]} {z + offsets[2]} {kind}")
            self.server.ask("tick query", "[Pp]ercentiles", 60)
            return sum("Test passed" in line for line in self.server.lines[start:])

        found = []
        for line, kind in (("click main 1 -1 0", "stone"), ("break 1 0 0", "air")):
            self.order(line)
            # Players on a busy machine are behind.
            time.sleep(5)
            found.append(count((1, 0, 0), kind))
        # All beat together.
        return *found, max(count((2, 1, -6), "sticky_piston[extended=true]") for _ in range(20))

    def used(self):
        """Processor time so far in ms, of the thread that ticks and of all."""
        found = {}
        for task in pathlib.Path(f"/proc/{self.server.process.pid}/task").iterdir():
            try:
                found[(task / "comm").read_text().strip(), task.name] = int((task / "schedstat").read_text().split()[0]) / 1e6
            except OSError:
                pass
        return max((time for (name, _), time in found.items() if "erver" in name), default=0), sum(found.values())

    def ticks(self):
        return int(re.findall(r"\d+", self.server.ask("time query gametime", "gametime|time is|Time", 300).rsplit("]:", 1)[-1])[-1])

    def round(self, seconds):
        """Processor time of a tick in ms, ticks a second, and how long half of the ticks take at most."""
        ticks, (main, whole) = self.ticks(), self.used()
        end = time.time() + seconds
        turn = 0
        while time.time() < end:
            line = "click main 1 -1 0" if turn % 2 == 0 else "break 1 0 0"
            self.order(f"{line}\nwalk {0.05 if turn % 2 == 0 else -0.05} 0 1")
            if turn % 20 in (0, 10):
                for x, z in self.at:
                    self.server.say(f"setblock {x} {self.Y} {z - 11} {'water' if turn % 20 == 0 else 'air'}")
            turn += 1
            time.sleep(0.125)
        now = self.used()
        passed = self.ticks() - ticks
        long = float(re.search(r"P50: ([\d.]+)", self.server.ask("tick query", "[Pp]ercentiles", 60))[1])
        return (now[0] - main) / passed, (now[1] - whole) / passed, passed / seconds, long


def town(new_server, player):
    """T15: the same town on servers side by side: without the plugin, with it but no area, and on plots."""
    names = ("without", "no area", "plots")
    with ThreadPoolExecutor(3) as pool:
        towns = list(pool.map(lambda name: Town(new_server, player, name), names))
        list(pool.map(lambda one: one.round(20), towns))
        rounds = [list(pool.map(lambda one: one.round(10), towns)) for _ in range(16)]
    for number, what in ((0, "processor time, main thread"), (1, "processor time, all threads"), (3, "length, median of 100")):
        without, *others = ([one[side][number] for one in rounds] for side in range(3))
        text = [f"{statistics.median(without):.2f} ms without"]
        for name, found in zip(names[1:], others):
            low, half, high = statistics.quantiles([a - b for a, b in zip(found, without)], n=4)
            text.append(f"{half:+.2f} ms with {name}, half of the rounds between {low:+.2f} and {high:+.2f}")
        say(f"a tick, {what}: {'; '.join(text)}")
    say("ticks a second:", [round(statistics.median(one[side][2] for one in rounds), 1) for side in range(3)])
    for one in towns:
        say("players who place, break; pistons that are out:", one.is_alive())
        one.server.kill()
        one.players.kill()


def untouched(new_server, _):
    """`chunk-processor.auto-trim`: a chunk nobody has changed as it is made and as it unloads."""
    count = 256

    def work(setting):
        config = CONFIG.replace("[", f"enabled-components.chunk-processor = true\nchunk-processor.auto-trim = {setting}\n[", 1)
        counted = Counted(new_server, f"untouched-{setting}", {"worlds.toml": AREA, "config.toml": config})
        server = counted.server
        server.wait_for(f"Loaded world {WORLD}", 120)
        forced = lambda what: server.ask(f"execute in minecraft:{WORLD} run forceload {what}", "force load", 300)

        def come():
            forced("add 16000 16000 16255 16255")
            for x in range(16000, 16256, 16):
                for z in range(16000, 16256, 16):
                    while "failed" in server.ask(f"execute in minecraft:{WORLD} if loaded {x} 0 {z}", r"Test (passed|failed)", 300):
                        time.sleep(0.2)

        def go():
            forced("remove all")
            # Chunks unload five seconds after nobody can reach them any more.
            time.sleep(40)

        found = {}
        for what, act in {"as it is made": come, "as it unloads": go}.items():
            one = counted.count(act)
            ours = sum(cost for library, cost in one.own.items() if library and "soulplots" in library)
            found[what] = ours // count, one.handlers("soulplots")
        server.kill()
        return setting, found

    with ThreadPoolExecutor(2) as pool:
        for setting, found in pool.map(work, ("false", "true")):
            for what, (ours, handlers) in found.items():
                say(f"{setting}, {what}: {ours} instructions in the plugin for each of {count} chunks; handlers with what the server does {handlers}")


def landscape(new_server, _):
    """New chunks of a world with a landscape and of the others beside it, and how long ground takes to
    come back."""
    normal = "level-type=minecraft\\:normal\n"
    count = 16
    kinds = {"no such area": AREA, "beside one": f'{AREA}[worlds.hills]\ngenerator = {{ type = "augmented", terrain = "road" }}\n'}

    def work(kind):
        files = {"worlds.toml": kinds[kind], "config.toml": CONFIG}
        counted = Counted(new_server, f"landscape-{kind.replace(' ', '-')}", files, properties=normal)
        server, found = counted.server, {}
        worlds = ["overworld"] + ["hills"] * ("hills" in kinds[kind])
        if len(worlds) > 1:
            server.wait_for("Loaded world hills", 300)
        for world in worlds:

            def come():
                server.ask(f"execute in minecraft:{world} run forceload add 1600 1600 1663 1663", "force load", 600)
                while "failed" in server.ask(f"execute in minecraft:{world} if loaded 1663 0 1663", r"Test (passed|failed)", 300):
                    time.sleep(0.2)

            one = counted.count(come)
            ours = sum(cost for library, cost in one.own.items() if library and "soulplots" in library)
            found[world] = sum(one.own.values()) // count, ours // count, one.handlers("soulplots").get("ChunkLoad")
        server.kill()
        return kind, found

    with ThreadPoolExecutor(2) as pool:
        for kind, found in pool.map(work, kinds):
            for world, (whole, ours, handler) in found.items():
                say(f"{kind}, {world}: {whole} instructions for each of {count} chunks, {ours} of them in the plugin; ChunkLoad {handler}")
    large = "".join(f'[worlds.{name}]\nplot.size = 256\ngenerator = {{ {kind} }}\n' for name, kind in {
        "flat": 'type = "normal"', "hills": 'type = "augmented", terrain = "road"', "ores": 'type = "augmented", terrain = "ore"'}.items())
    owned = json.dumps({"plots": {f"{name};1;1": {"owner": str(uuid.UUID(int=1))} for name in ("flat", "hills", "ores")}}) + "\n"
    server = new_server("-costs-landscape", {"worlds.toml": large, "config.toml": CONFIG + "[backup]\nautomatic-backups = false\n", "plots.log": owned}, properties=normal)
    for world in ("flat", "hills", "ores"):
        server.wait_for(f"Loaded world {world}", 60)
        for x in range(0, 272, 64):
            for z in range(0, 272, 64):
                server.ask(f"execute in minecraft:{world} run forceload add {x} {z} {x + 63} {z + 63}", "force load", 300)
    for world in ("flat", "hills", "ores") * 2:
        line = f"plot {world};1;1 clear"
        server.ask(line, "Clear plot", 60)
        server.reset_peak()
        before, began = server.memory_mb("VmRSS"), time.time()
        server.say("plot confirm")
        while "Clear plot" not in server.ask(line, r"Clear plot|still running", 60):
            time.sleep(0.05)
        took = time.time() - began
        say(f"{world}: a plot of 256 x 256 is cleared in {took:.1f} s, with {server.memory_mb('VmHWM') - before} MB more at its peak than the {before} before")
    server.stop()


KINDS = {"idle": idle, "claims": claims, "works": works, "import": moving_over, "single": single, "beside": beside, "town": town, "untouched": untouched, "landscape": landscape}
CACHE = None


def measure(new_server, cache, root, names):
    """All of them or those named, one after the other."""
    global CACHE
    CACHE = cache
    program = tester.build(root, cache) / "player"
    for name in names or KINDS:
        if name == "beside" and "SOULGUARD" not in os.environ:
            print("beside needs SOULGUARD=<folder with its packages>")
            continue
        print(f"-- {name}: {KINDS[name].__doc__}", flush=True)
        KINDS[name](new_server, program)
