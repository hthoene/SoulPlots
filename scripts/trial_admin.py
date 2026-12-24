"""Plots that expire, are purged or closed to strangers, clean roads and the plots' files, on a real
server. Part of `server.py test`. The server is killed in the middle of a purge."""

import gzip
import json
import re
import struct
import time
import uuid

from trial_players import GREG, OLGA, TINA, Y, Player
from trial_works import FIRST, GROUND, TOP, Works

# Nobody has ever heard their names. The file of the second one is damaged, the third has none.
AWAY, DAMAGED, MISSING, RECENT = (f"00000000-0000-0000-0000-00000000000{n}" for n in range(1, 5))
DAY_MS = 86_400_000
PLOTS = {
    "world;1;1": {"owner": AWAY},
    "world;2;1": {"owner": DAMAGED},
    "world;3;1": {"owner": MISSING},
    "world;4;1": {"owner": RECENT},
    "world;5;1": {"owner": OLGA},
    "world;6;1": {"owner": AWAY, "flags": {"keep": "true"}},
    "world;7;1": {"lots": {"7;1": {"owner": AWAY, "joins": "e"}, "8;1": {"owner": RECENT, "joins": "w"}}},
    "world;9;1": {"owner": GREG},
}
CLUSTERS = {"world;market": {"owner": GREG, "from": [1, 3], "to": [2, 4], "invited": [TINA]}}
QUIET = "op-permissions = true\nmessages.repeat-after-ms = 0\n"
LITTER = "".join(f"enabled-components.kill-road-{what} = true\n" for what in ("mobs", "items", "vehicles"))
FILES = {
    "config.toml": QUIET + LITTER,
    "worlds.toml": "[worlds.world]\nplot.size = 20\n",
    "plots.log": json.dumps({"plots": PLOTS}) + "\n" + json.dumps({"clusters": CLUSTERS}) + "\n",
}

GROUNDS, SIZE, CELL = "grounds", 100, 107
MANY = [f"{x};{z}" for x in (1, 2, 3) for z in (1, 2, 3)]
PURGED = {
    "config.toml": QUIET,
    "worlds.toml": f"[worlds.{GROUNDS}]\nplot.size = {SIZE}\n",
    "plots.log": json.dumps({"plots": {f"{GROUNDS};{id}": {"owner": AWAY} for id in MANY}}) + "\n",
}


def saved(first_days, last_days):
    """A player's file that says nothing but when they were there."""
    now = int(time.time() * 1000)
    word = lambda text: struct.pack(">H", len(text)) + text.encode()
    long = lambda name, days: b"\x04" + word(name) + struct.pack(">q", now - days * DAY_MS)
    times = long("firstPlayed", first_days) + long("lastPlayed", last_days)
    return gzip.compress(b"\x0a\x00\x00\x0a" + word("bukkit") + times + b"\x00\x00")


class Admin:
    def __init__(self, server, program, check):
        self.server, self.program, self.check = server, program, check
        self.folder = next((server.folder / "plugins").rglob("plots.log")).parent
        self.players = server.folder / "world/players/data"

    def ask(self, command, *patterns):
        """Types it on the console and waits for each of these lines."""
        start = len(self.server.lines)
        self.server.say(command)
        for pattern in patterns:
            self.check(True, f"{command}: {self.server.wait_for(pattern, 20, start)}")

    def passes(self, condition):
        return "passed" in self.server.ask(f"execute {condition}", "Test (passed|failed)")

    def types(self, player, line, *wanted):
        """`wanted` are patterns, one for each line of the answer."""
        start = len(player.heard)
        # Without who comes and goes meanwhile.
        told = lambda: [line for line in player.told(start) if not line.startswith("multiplayer.")]
        player.do(f"/plot {line}")
        with player.news:
            player.news.wait_for(lambda: len(told()) >= len(wanted), 20)
            told = told()
        is_right = len(told) == len(wanted) and all(map(re.fullmatch, wanted, told))
        self.check(is_right, f"{player.name}: /plot {line}: {told}")

    def enters(self, player, x, pattern):
        """Comes from the road before a plot and reads this."""
        player.go(x * 27 - 24, 13)
        self.server.ask(f"data get entity {player.name} Pos", "entity data")
        start = len(player.heard)
        player.go(x * 27 - 15, 13)
        with player.news:
            is_told = player.news.wait_for(lambda: any(re.search(pattern, l) for l in player.told(start)), 20)
        self.check(is_told, f"{player.name} enters {x};1: {player.told(start)}")

    def sets(self, **values):
        """Changes settings that stand in the file, and has them read."""
        file = self.folder / "config.toml"
        text = file.read_text()
        for name, value in values.items():
            name = name.replace("_", "-")
            text, count = re.subn(rf"(?m)^((?:[\w-]+\.)?{name}) = .*$", rf"\1 = {value}", text)
            self.check(count >= 1, f"{name} = {value}")
        file.write_text(text)
        self.ask("plot reload", "Settings and texts are up to date")

    def plots(self):
        """The ids of all plots, from the file an admin can have written."""
        line = self.server.ask("plot database export", "All plots are in the file")
        text = (self.folder / re.search(r"in the file (\S+)", line)[1]).read_text()
        return sorted(name.removeprefix("world;") for name in json.loads(text)["plots"])

    def stay(self, *gone):
        left = sorted(name.removeprefix("world;") for name in PLOTS if name.removeprefix("world;") not in gone)
        found = self.plots()
        self.check(found == left, f"left are {found}")

    def run(self):
        self.players.mkdir(parents=True, exist_ok=True)
        for player, content in (
            (AWAY, saved(900, 200)),
            (DAMAGED, b"\x1f\x8bnonsense"),
            (RECENT, saved(900, 5)),
            (OLGA, saved(900, 300)),
        ):
            (self.players / f"{player}.dat").write_bytes(content)
        self.server.ask("forceload add 0 0 250 120", "force loaded")
        anna, olga, tina, greg = (Player(self.program, self.server, name) for name in ("Anna", "Olga", "Tina", "Greg"))
        self.server.ask("op Anna", "operator")
        self.files()
        self.roads(anna)
        self.clusters(olga, tina)
        self.server.ask("ban Greg", "Banned Greg")
        greg.leave()
        self.expiry(anna)
        for player in (anna, olga, tina):
            player.leave()
        self.purge()

    def files(self):
        self.ask(
            "plot debug",
            "Area world, open: 8 plots, 1 of them merged, with 9 ids; 1 clusters",
            "Works: 0 waiting, 0 running, 0 failed",
            "Handlers awake: ",
            "Expiry is off",
        )
        self.stay()
        line = self.server.ask("plot database backup", "A copy of all plots is")
        self.check((self.folder / re.search(r"plots is (\S+) in", line)[1]).stat().st_size > 500, line)
        self.ask("plot database check", r"holds all 8 plots as they are")
        file = self.folder / "plots.log"
        text = file.read_text()
        file.write_text(text.replace(RECENT, AWAY, 1))
        self.ask("plot database check", "1 things are wrong", "world;4;1: this plot is another one in memory")
        file.write_text(text)

    def roads(self, anna):
        """What lies on the road goes, except what somebody cares for."""
        anna.go(20, 13)
        road, plot = 26, 15
        owner = ",".join(map(str, struct.unpack(">4i", uuid.UUID(OLGA).bytes)))
        self.server.ask(f"setblock 27 {Y} 9 oak_fence", "Changed the block")
        beings = {
            "cow": (road, "cow", "NoAI:1b"),
            "item": (road, "item", 'Item:{id:"stone",count:1}'),
            "cart": (road, "minecart", ""),
            "named": (road, "cow", 'NoAI:1b,CustomName:"Berta"'),
            "tame": (road, "wolf", f"NoAI:1b,Owner:[I;{owner}]"),
            "led": (road, "cow", f"leash:[I;27,{Y},9]"),
            "stand": (road, "armor_stand", ""),
            "inside": (plot, "cow", "NoAI:1b"),
        }
        for tag, (x, kind, data) in beings.items():
            self.server.ask(f"summon {kind} {x} {Y} 8 {{Tags:[{tag}]{',' * bool(data)}{data}}}", "Summoned")
        end = time.time() + 20
        for tag in ("cow", "item", "cart"):
            while self.passes(f"if entity @e[tag={tag}]"):
                self.check(time.time() < end, f"the {tag} goes")
                time.sleep(0.05)
        # Everything else has been looked at by then, too.
        self.server.ask(f"summon item {road} {Y} 8 {{Tags:[last],Item:{{id:\"stone\",count:1}}}}", "Summoned")
        while self.passes("if entity @e[tag=last]"):
            self.check(time.time() < end, "the last item goes")
            time.sleep(0.05)
        for tag in ("named", "tame", "led", "stand", "inside"):
            self.check(self.passes(f"if entity @e[tag={tag}]"), f"clean roads: the being '{tag}' stays")

    def clusters(self, olga, tina):
        for player in (olga, tina):
            player.go(13, 67)
        self.server.ask("data get entity Tina Pos", "entity data")
        self.types(olga, "claim", "Plot 1;3 lies in the cluster market, and only invited players can claim there.")
        self.types(tina, "claim", "Plot 1;3 is yours now.", "You are at plot 1;3.")
        self.ask("plot world;1;3 delete", "plot confirm")
        self.ask("plot confirm", "1;3 is (given up|free)")

    def expiry(self, anna):
        """Olga is here, whatever her file says."""
        self.types(anna, "list expired", "Plots do not expire on this server.")
        self.sets(plot_expiry="true", ban_deleter="true")
        self.server.wait_for("2 plots do not expire although nobody has seen their owners", 20)
        self.ask("plot debug", "Expiry: 2 plots are due. Of 2 more nobody knows")
        self.types(anna, "list expired", ".*", "1;1 of .*", "9;1 of Greg")
        self.enters(anna, 1, "owners of plot 1;1 have been away for too long: delete it, keep it, or decide later")
        self.enters(anna, 9, "owners of plot 9;1 are banned: delete it, keep it")
        self.types(anna, "flag set keep 1d", ".*keep.*")
        self.types(anna, "list expired", ".*", "1;1 of .*")
        self.stay()
        start = len(self.server.lines)
        self.sets(confirmation="false")
        self.check(True, self.server.wait_for("Plot world;1;1 has expired and is deleted. It belonged to unknown", 20, start))
        self.types(anna, "list expired", "There are no .*|.*no plots.*")
        self.stay("1;1")
        start = len(self.server.lines)
        self.sets(delete_if_owner_is_unknown="true")
        self.check(True, self.server.wait_for("Plot world;3;1 has expired and is deleted", 20, start))
        self.stay("1;1", "3;1")

    def purge(self):
        self.ask("plot purge", "say which plots you mean")
        self.ask("plot purge owner:Greg", "Really give up 1 plots: .*9;1")
        self.ask("plot purge world:world", "Really give up 6 plots")
        self.stay("1;1", "3;1")
        self.ask("plot purge owner:Greg", "Really give up 1 plots: .*9;1")
        self.ask("plot confirm", "1 plots have no owner any more")
        self.ask("plot purge unknown:true id:2;1", "Really give up 1 plots: .*2;1")
        self.ask("plot confirm", "1 plots have no owner any more")
        self.stay("1;1", "3;1", "9;1", "2;1")
        self.ask("plot database check", "holds all 4 plots as they are")


def killed(server, program, check):
    """The ground of nine plots goes on being cleared after the crash."""
    works = Works(server, program, check)
    if not any(f"Loaded world {GROUNDS}" in line for line in server.lines):
        server.wait_for(f"Loaded world {GROUNDS}", 20)
    corners = [(FIRST + CELL * (x - 1), FIRST + CELL * (z - 1)) for x, z in (map(int, id.split(";")) for id in MANY)]
    works.ask("gamerule random_tick_speed 0", "random_tick_speed", GROUNDS)
    works.load(0, 6 * CELL, GROUNDS)
    for x, z in corners:
        works.ask(f"fill {x + 90} {TOP} {z} {x + 99} {TOP + 9} {z + 99} gold_block", "filled", GROUNDS)
    server.ask("save-all flush", "Saved")
    server.ask("plot purge clear:true unknown:true", "Really delete 9 plots for good, with everything on them")
    server.ask("plot confirm", "9 plots have no owner any more. Their ground is put back")
    at = lambda corner: f"block {corner[0] + 95} {TOP} {corner[1] + 95} gold_block"
    while all(works.passes(f"if {at(corner)}", GROUNDS) for corner in (corners[0], corners[-1])):
        time.sleep(0.01)
    is_done = not any(works.passes(f"if {at(corner)}", GROUNDS) for corner in corners)
    server.kill()
    check(not is_done, "killed in the middle of a purge")
    server.start()
    server.wait_for(f"Loaded world {GROUNDS}", 20)
    works.load(0, 6 * CELL, GROUNDS)
    end = time.time() + 60
    while "Works: 0 waiting, 0 running, 0 failed" not in server.ask("plot debug", "Works: "):
        check(time.time() < end, "the works end")
        time.sleep(0.1)
    check("0 plots" in server.ask("plot debug", f"Area {GROUNDS}"), "nobody has a plot there any more")
    for corner, id in zip(corners, MANY):
        # The walls lie one block outside.
        around = corner[0] - 1, corner[1] - 1
        check(works.is_untouched(around, SIZE + 2, GROUNDS, CELL, (GROUND - 30, TOP + 32)), f"{id} is as nobody had ever owned it")
    works.nothing_left("purged", GROUNDS)


def test_admin(new_server, program, report):
    """`new_server` starts one with a name and these files."""

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    server = new_server("admin", FILES)
    Admin(server, program, check).run()
    server.stop()


def test_purge(new_server, program, report):
    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    server = new_server("purge", PURGED)
    killed(server, program, check)
    server.stop()
