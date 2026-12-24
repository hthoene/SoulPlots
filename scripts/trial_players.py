"""What players may do on plots, tried by players on a real server. Part of `server.py test`.

The area has plots of 20 blocks and roads of 7, on the flat world.
"""

import hashlib
import json
import subprocess
import threading
import time
import uuid

from trial_commands import COMMANDS, PAYING, commands, paying
from trial_flags import flags

# The player of SoulGuard's tests, built once.
REV = "8ebfefd6de4cf2aa1827082ad8507297c7538a0d"
# The ground of the flat world is one below.
Y = -60
SECONDS = 20

# On a server without accounts the UUID comes from the name.
OLGA, ALAN, TINA, DORA, GREG = (
    str(uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{name}".encode()).digest(), version=3))
    for name in ("Olga", "Alan", "Tina", "Dora", "Greg")
)
PLOTS = {
    "world;1;1": {"owner": OLGA, "added": [ALAN], "trusted": [TINA], "denied": [DORA]},
    "world;1;2": {"lots": {"1;2": {"owner": OLGA, "joins": "e"}, "2;2": {"owner": OLGA, "joins": "w"}}},
    "world;1;0": {"owner": GREG},
}
FILES = {"worlds.toml": "[worlds.world]\nplot.size = 20\n", "plots.log": json.dumps({"plots": PLOTS})}

# What the servers for the commands say before their own.
ADMINS = "op-permissions = true\nmessages.repeat-after-ms = 0\nenabled-components.economy = true\n"

PREFIX = "[Plots] "
ROAD = "This is a road."
OTHER = "This is somebody else's plot."
NODES = {"use": "interact", "place": "build", "break": "destroy"}


def build_player(root, cache, target):
    program = cache / f"player-{REV}" / "bin/player"
    if not program.exists():
        build = (
            f"cargo install --debug --locked --root {program.parent.parent} --target-dir {target / 'player'}"
            f" --git https://github.com/hthoene/SoulGuard --rev {REV} --bin player tester"
        )
        subprocess.run(["bash", "-c", f". {root}/scripts/env.sh && {build}"], check=True)
    return program


class Player:
    """A player on a server. `heard` holds what the server sent, as words."""

    def __init__(self, program, server, name):
        self.server, self.name, self.heard = server, name, []
        self.process = subprocess.Popen(
            [program, str(server.port), name], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        )
        self.news = threading.Condition()
        threading.Thread(target=self.read, daemon=True).start()
        self.wait_for("at")

    def read(self):
        for line in self.process.stdout:
            with self.news:
                self.heard.append(line.rstrip("\n").split(" ", 1)[1])
                self.news.notify_all()

    def wait_for(self, kind, start=0):
        """Until the server has sent something of this kind since `start`."""
        with self.news:
            if not self.news.wait_for(lambda: any((l + " ").startswith(kind + " ") for l in self.heard[start:]), SECONDS):
                raise ValueError(f"{self.name} got no {kind!r}; last: {self.heard[-10:]}")

    def do(self, line):
        """Does it and answers what the player reads."""
        start = len(self.heard)
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()
        if line.split()[0] in ("click", "use", "break"):
            self.wait_for("done", start)
        # What the player is told can come a moment later.
        time.sleep(0.1)
        return self.told(start)

    def told(self, start):
        """What the player has read since `start`, without the name in front."""
        lines = [l[5:] for l in self.heard[start:] if l.startswith("chat ") and "chat.type.admin" not in l]
        return [line.removeprefix(PREFIX) for line in lines]

    def go(self, x, z):
        start = len(self.heard)
        self.server.say(f"tp {self.name} {x + 0.5} {Y} {z + 0.5}")
        self.wait_for("at", start)

    def holds(self, item):
        self.server.ask(f"item replace entity {self.name} hotbar.0 with {item}", f"Replaced.*{self.name}")

    def leave(self):
        self.process.stdin.close()
        self.process.wait(10)


class Trial:
    def __init__(self, server, program, check):
        self.server, self.program, self.check = server, program, check
        self.asking = threading.Lock()
        server.ask("forceload add 0 -27 60 60", "force loaded")
        while not self.passes("if loaded 60 0 60"):
            time.sleep(0.1)

    def join(self, name):
        return Player(self.program, self.server, name)

    def passes(self, condition):
        with self.asking:
            return "passed" in self.server.ask(f"execute {condition}", r"Test (passed|failed)")

    def block(self, x, z, kind, y=Y):
        return self.passes(f"if block {x} {y} {z} {kind}")

    def tries(self, player, where, x, z, why=None):
        """Uses a lever at this place, places a stone and breaks the ground beside it. `why` it
        may not be is what the player reads first; None: it may be."""
        with self.asking:
            self.server.ask(f"setblock {x} {Y} {z} lever[face=floor]", "Changed the block")
            player.holds("stone")
        player.go(x - 2, z)
        for what, line, place in (
            ("use", "click main 2 0 0", (x, z, "lever[powered=true]")),
            ("place", "click main 2 -1 1", (x, z + 1, "stone")),
            ("break", "break 2 -1 -1", (x, z - 1, "air", Y - 1)),
        ):
            told, is_done = player.do(line), self.block(*place)
            whose = {ROAD: "road", "This plot has no owner yet.": "unowned"}.get(why, "other")
            wanted = [f"{why} You would need the permission soulplots.admin.{NODES[what]}.{whose}."] if why else []
            may = "may" if why is None else "may not"
            self.check(is_done == (why is None) and told == wanted, f"{player.name} {may} {what} {where}: {told}")

    def everybody(self):
        """Each kind of player on the plot, at the wall and on the road, all at the same time."""
        names = ("Olga", "Alan", "Tina", "Dora", "Greg")
        olga, alan, tina, dora, greg = players = [self.join(name) for name in names]
        answers = {dora: "You are denied on this plot.", greg: OTHER}
        failed = []

        def one(player, z):
            try:
                # Who is denied gets no further than the road on the other side.
                plot, wall, road = (4, 3, 0) if player is dora else (11, 24, 27)
                self.tries(player, "on the plot", plot, z, answers.get(player))
                self.tries(player, "at the wall", wall, z, ROAD)
                self.tries(player, "on the road", road, z, ROAD)
            except (SystemExit, Exception) as end:
                failed.append(end)

        threads = [threading.Thread(target=one, args=(p, 6 + 3 * number)) for number, p in enumerate(players)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        if failed:
            raise failed[0]
        self.tries(greg, "on the own plot", 11, -10)
        self.tries(olga, "on a plot without an owner", 38, 10, "This plot has no owner yet.")
        self.tries(olga, "on the former road of a merged plot", 27, 40)
        self.edges(olga, greg)
        olga.leave()
        away = "You are added to this plot and can use it only while an owner is online."
        self.tries(alan, "on the plot of somebody who has left", 11, 21, away)
        self.tries(tina, "there", 16, 21)
        for player in players[1:]:
            player.leave()

    def edges(self, olga, greg):
        """What reaches over the edge, and what is refused without a word."""
        say = self.server.say
        olga.go(22, 13)
        olga.do("look -90 45")
        olga.holds("red_bed")
        told = olga.do("click main 1 -1 0")
        self.check(self.block(23, 13, "air") and len(told) == 1 and ROAD in told[0], f"no bed half on the wall: {told}")
        say(f"setblock 24 {Y} 16 oak_slab")
        olga.go(22, 16)
        olga.do("look -90 43")
        olga.holds("water_bucket")
        told = olga.do("use main")
        is_dry = self.block(24, 16, "oak_slab[waterlogged=false]")
        self.check(is_dry and len(told) == 1 and ROAD in told[0], f"no water into a slab of the wall: {told}")

        say(f"setblock 15 {Y} 5 stone_pressure_plate")
        start = len(greg.heard)
        greg.go(15, 5)
        for x, z in ((21, -8), (22, 45)):
            say(f"setblock {x} {Y} {z} piston[facing=east]")
            say(f"setblock {x + 1} {Y} {z} gold_block")
            say(f"setblock {x - 1} {Y} {z} redstone_block")
            say(f"setblock {x} {Y} {z - 5} water")
        say(f"setblock 22 {Y} -8 air")
        say(f"setblock 22 {Y} -9 piston[facing=east]")
        say(f"setblock 23 {Y} -9 gold_block")
        say(f"setblock 22 {Y + 1} -9 redstone_block")
        time.sleep(2)
        told = [l for l in greg.heard[start:] if "permission" in l]
        self.check(self.block(15, 5, "stone_pressure_plate[powered=false]") and not told, f"a plate refuses silently: {told}")
        self.check(self.block(23, -9, "gold_block") and self.block(24, -9, "air"), "a piston does not push onto the wall")
        self.check(self.block(24, 45, "gold_block"), "it does on the former road of a merged plot")
        self.check(self.block(23, -13, "water") and self.block(24, -13, "air"), "water stops at the wall")
        self.check(self.block(24, 40, "water"), "it flows on the former road")

    def operators(self):
        """With `op-permissions`, and with the usual wait before a text comes again."""
        greg = self.join("Greg")
        greg.go(9, 10)
        greg.holds("stone")
        told = [greg.do(line) for line in ("break 1 -1 0", "break 2 -1 0", "click main 1 -1 0", "break 1 -1 0")]
        self.check([len(one) for one in told] == [1, 0, 1, 1], f"only another text comes at once: {told}")
        self.server.ask("op Greg", "operator")
        for where, x in (("on somebody's plot", 11), ("at the wall", 24), ("on a plot without an owner", 38)):
            self.tries(greg, f"{where} as an operator", x, 10)
        greg.leave()


def side_by_side(new_server, program, check, trials):
    """Each trial has a name, its config.toml, what happens, and other files if it has some."""
    failed = []

    def one(name, config, act, files=None):
        try:
            server = new_server(name, {**FILES, "config.toml": config, **(files or {})})
            act(Trial(server, program, check))
            server.stop()
        except (SystemExit, Exception) as end:
            failed.append(f"{name}: {end}")

    threads = [threading.Thread(target=one, args=args) for args in trials]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if failed:
        raise ValueError("; ".join(failed))


def test_players(new_server, program, report):
    """`new_server` starts one with this name and these files of the plugin."""

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    trials = (
        ("rights", "[messages]\nrepeat-after-ms = 0\n", Trial.everybody),
        ("operators", "op-permissions = true\n", Trial.operators),
        ("commands", ADMINS, commands, COMMANDS),
        ("paying", ADMINS + 'ratings.categories = ["Idea", "Detail"]\n', paying, PAYING),
        ("flags", "op-permissions = true\n[messages]\nrepeat-after-ms = 0\nprefix = \"\"\n", flags),
    )
    side_by_side(new_server, program, check, trials)
