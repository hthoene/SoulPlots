"""Clusters on a real server: making one, claiming in it, its lists, its home, and what is left after a
crash. Part of `server.py test`."""

import json
import re
import time

from trial_players import GREG, OLGA, Y, Player

# Plots of 20 blocks and roads of 7: 1;1 begins at 4, 4.
PLOTS = {"world;1;1": {"owner": OLGA}, "world;2;1": {"owner": GREG}}
FILES = {
    "config.toml": "op-permissions = true\nmessages.repeat-after-ms = 0\n",
    "worlds.toml": "[worlds.world]\nplot.size = 20\n",
    "plots.log": json.dumps({"plots": PLOTS}) + "\n",
}
# An area of four plots inside of the world: 2;1 begins at 16.
INSIDE = {
    **FILES,
    "worlds.toml": """[worlds."world:yard"]
plot.size = 10
road.width = 4
generator = { type = "partial", min = "1;1", max = "2;2" }
""",
    "plots.log": json.dumps({"plots": {"world:yard;1;1": {"owner": GREG}}}) + "\n",
}


class Clusters:
    def __init__(self, server, program, check):
        self.server, self.program, self.check = server, program, check

    def types(self, player, line, *wanted):
        """`wanted` are patterns, one for each line of the answer."""
        self.reads(player, len(player.heard), f"/plot {line}", wanted, lambda: player.do(f"/plot {line}"))

    def reads(self, player, start, what, wanted, act=lambda: None):
        told = lambda: [line for line in player.told(start) if not line.startswith("multiplayer.")]
        act()
        with player.news:
            player.news.wait_for(lambda: len(told()) >= len(wanted), 20)
            lines = told()
        is_right = len(lines) == len(wanted) and all(map(re.fullmatch, wanted, lines))
        self.check(is_right, f"{player.name}: {what}: {lines}")

    def stands(self, player, x, z):
        player.go(x, z)
        self.is_at(player, x + 0.5, z + 0.5)

    def is_at(self, player, x, z):
        """Until the server has the player there, on the block."""
        end = time.time() + 20
        near = f"execute positioned {x} {Y} {z} if entity @a[name={player.name},distance=..1.5]"
        while "passed" not in self.server.ask(near, "Test (passed|failed)"):
            self.check(time.time() < end, f"{player.name} comes to {x}, {z}")
        self.check(True, f"{player.name} is at {x}, {z}")

    def hears(self, start, *parts):
        """The other plugin has heard one event with all of these in it."""
        pattern = "heard soulplots:cluster: " + "".join(f"(?=.*{re.escape(part)})" for part in parts)
        self.check(True, self.server.wait_for(pattern, 20, start).split("heard ", 1)[1])

    def run(self):
        self.server.ask("forceload add 0 0 90 90", "force loaded")
        self.server.ask("op Olga", "operator")
        olga, tina = Player(self.program, self.server, "Olga"), Player(self.program, self.server, "Tina")
        self.server.ask("op Tina", "operator")
        start = len(self.server.lines)
        self.stands(olga, 14, 14)
        self.types(olga, "cluster list", "There are no clusters.")
        self.types(olga, "cluster create market 3;3 1;1", "The cluster market is made of 9 plots. .*")
        self.hears(start, "change=made", "cluster=market", f"invited={GREG}", "from=1;1", "to=3;3")
        self.types(tina, "3;3 claim", "Plot 3;3 lies in the cluster market, and only invited .*")

        heard = len(tina.heard)
        self.types(olga, "cluster invite Tina", "Invited: Tina into the cluster market")
        self.reads(tina, heard, "is told", ["You can claim plots in the cluster market now."])
        self.types(tina, "3;3 claim", "Plot 3;3 is yours now.", "You are at plot 3;3.")

        # On the road between two of its plots.
        self.stands(olga, 27, 14)
        self.types(olga, "cluster sethome", "One arrives at the cluster market where you stand now.")
        self.types(tina, "cluster tp market", "You are at the cluster market.")
        self.is_at(tina, 27.5, 14.5)
        self.types(olga, "cluster resize 1;1 3;4", "The cluster market goes from 1;1 to 3;4 now.")
        heard = len(tina.heard)
        self.types(
            olga,
            "cluster kick Tina",
            "Taken off the lists: Tina in the cluster market",
            "Keep the plots they have there: Tina",
        )
        self.reads(tina, heard, "is told", ["You cannot claim plots in the cluster market any more."])
        self.types(olga, "cluster helpers add Tina", "Helpers now: Tina in the cluster market")

        # From the console, by a plot in it.
        for pattern in ("Plots: 1;1 to 3;4, 3 of 12 have an owner", "Helpers: Tina", f"Invited: unknown .{GREG[:8]}"):
            self.server.ask("plot world;2;2 cluster info", pattern)
        self.check(True, "the console sees the cluster")
        for x, name in ((27, ""), (14, "market")):
            self.stands(olga, x, 14)
            line = self.server.ask("neighbour read Olga %soulplots_currentplot_cluster%", "neighbour:")
            self.check(line.split("neighbour:")[1].strip() == name, f"the placeholder at {x}, 14: {line}")
        for player in (olga, tina):
            player.leave()

        # Every change is on the disk within a second.
        time.sleep(2)
        self.server.kill()
        self.server.start()
        self.server.ask("plot world;2;2 cluster info", "Helpers: Tina")
        olga = Player(self.program, self.server, "Olga")
        self.stands(olga, 80, 80)
        self.types(olga, "cluster tp market", "You are at the cluster market.")
        self.is_at(olga, 27.5, 14.5)
        self.types(olga, "cluster delete", "There is no cluster market any more. .*")
        self.types(olga, "cluster tp market", "There is no cluster market.")
        olga.leave()

    def inside(self):
        """In an area inside of a world, which has an end."""
        self.server.ask("forceload add 0 0 40 40", "force loaded")
        olga, tina = (Player(self.program, self.server, name) for name in ("Olga", "Tina"))
        for name in ("Olga", "Tina"):
            self.server.ask(f"op {name}", "operator")
        self.stands(olga, 5, 5)
        self.types(olga, "cluster create market 1;1 3;1", "There is no plot 3;1 here.", ".* ← here", "Usage: .*")
        self.types(olga, "cluster create market 1;1 2;1", "The cluster market is made of 2 plots. .*")
        self.stands(tina, 20, 5)
        self.types(tina, "claim", "Plot 2;1 lies in the cluster market, and only invited .*")
        self.types(olga, "cluster resize 1;1 2;3", "There is no plot 2;3 here.", ".* ← here", "Usage: .*")
        self.types(olga, "cluster resize 1;1 2;2", "The cluster market goes from 1;1 to 2;2 now.")
        for player in (olga, tina):
            player.leave()
        # Every change is on the disk within a second.
        time.sleep(2)
        self.server.kill()
        self.server.start()
        self.server.ask("plot world:yard;2;2 cluster info", "Plots: 1;1 to 2;2, 1 of 4 have an owner")
        self.check(True, "a cluster inside of a world is there after a crash")
        olga = Player(self.program, self.server, "Olga")
        # The server can run a command before plugins hear who has joined, and then nobody goes anywhere.
        self.stands(olga, 80, 80)
        self.types(olga, "cluster tp market", "You are at the cluster market.")
        self.types(olga, "cluster delete market", "There is no cluster market any more. .*")
        olga.leave()


def test_clusters(new_server, program, report):
    """`new_server` starts one with these files, and with the example `neighbour` beside it."""

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    server = new_server(FILES)
    Clusters(server, program, check).run()
    server.stop()
    server = new_server(INSIDE)
    Clusters(server, program, check).inside()
    server.stop()
