"""SoulGuard and SoulPlots on one server: `SOULGUARD=<folder> server.py test`, where the folder has
soulguard.soul and soulguard.wasm. Both refuse for themselves, and the place entered last decides the
game mode and who flies.
"""

import json

from trial_players import OLGA, Trial
from trial_visit import Visits, west

ADVENTURE, SURVIVAL, CREATIVE = 2, 0, 1
BOX = "type: cuboid, min: {{x: {}, y: -64, z: 0}}, max: {{x: {}, y: 99, z: 29}}"
# One inside of the first plot, one that begins on the road before the third one and ends inside.
REGIONS = f"""regions:
  core: {{{BOX.format(10, 15)}, flags: {{game-mode: survival, fly: allow, time-lock: '6000'}}}}
  gate: {{{BOX.format(52, 62)}, flags: {{game-mode: survival}}}}
"""
PLOTS = {
    "world;1;1": {"owner": OLGA, "flags": {"gamemode": "adventure", "fly": "disabled", "time": "18000"}},
    "world;2;1": {"owner": OLGA},
    "world;3;1": {"owner": OLGA, "flags": {"gamemode": "adventure"}},
}
FILES = {
    "worlds.toml": '[worlds.world]\nplot.size = 20\nworld.gamemode = "none"\n',
    "plots.log": json.dumps({"plots": PLOTS}),
    "config.toml": "[messages]\nrepeat-after-ms = 0\n",
}


class Together(Visits):
    def run(self):
        greg, olga = self.trial.join("Greg"), self.trial.join("Olga")
        olga.go(-40, 20)
        self.stands(greg, west(1) - 1)
        self.check(self.mode(greg) == CREATIVE, "Greg is in creative mode")
        for x, mode, can_fly, where in (
            (6, ADVENTURE, False, "the plot"),
            (12, SURVIVAL, True, "a region in it"),
            (18, ADVENTURE, False, "the plot again"),
            (26, CREATIVE, True, "the road"),
            (53, SURVIVAL, False, "a region on the road"),
            (60, ADVENTURE, False, "a plot in it"),
            (68, ADVENTURE, False, "the plot without the region"),
            (80, CREATIVE, True, "the road behind"),
        ):
            self.stands(greg, x)
            self.until(f"{where} decides the game mode", lambda: self.mode(greg) == mode)
            self.until(f"{where} decides whether Greg flies: {can_fly}", lambda: self.flies(greg) == can_fly)
        # Whoever comes to both at once gets that of either.
        self.stands(greg, 53)
        self.until("Greg is in the region", lambda: self.mode(greg) == SURVIVAL)
        self.stands(greg, 60)
        self.until("Greg is in both", lambda: self.mode(greg) == ADVENTURE)
        self.server.ask("save-all flush", "Saved")
        self.server.kill()
        greg.process.kill()
        olga.process.kill()
        self.server.start()
        greg, olga = self.trial.join("Greg"), self.trial.join("Olga")
        self.stands(greg, 80)
        self.until("after a crash the own game mode is back outside", lambda: self.mode(greg) == CREATIVE)
        self.until("and so is flight", lambda: self.flies(greg))

        # First the plot, then the region in it, or either decides the game mode.
        self.stands(olga, 6)
        self.until("Olga is in the plot", lambda: self.mode(olga) == ADVENTURE)
        self.stands(olga, 13)
        self.until("Olga is in the region", lambda: self.mode(olga) == SURVIVAL)
        olga.holds("stone")
        told = self.answer(olga, "click main 1 -1 0")
        self.check(self.trial.block(14, 13, "air") and "SoulGuard » You are not allowed to place blocks" in told[0], f"the region refuses the owner of the plot: {told}")
        self.stands(olga, 40)
        olga.do("click main 1 -1 0")
        self.until("without one the plot is Olga's", lambda: self.trial.block(41, 13, "stone"))
        self.stands(greg, 40)
        told = self.answer(greg, "break 1 -1 2")
        self.check("somebody else's plot" in told[0], f"and nobody else's: {told}")
        self.compass(greg)
        greg.leave()
        olga.leave()

    def compass(self, greg):
        """Both point it somewhere; the last command counts."""
        ask = lambda line: self.server.ask(f"neighbour {line}", "neighbour:").split("neighbour:", 1)[1].strip()
        for node in ("soulplots.target", "soulguard.locate"):
            ask(f"grant Greg {node}")
        places = []
        # In WebAssembly SoulGuard has to leave the short name to the game.
        locate = "/soulguard locate" if self.server.is_wasm else "/locate"
        for line in ("/plot target 3;-2", f"{locate} Olga", "/plot target 3;-2", locate):
            told = self.answer(greg, line)
            places.append(ask("compass Greg"))
            self.check("compass" in " ".join(told), f"{line}: {told}, {places[-1]}")
        plot, olga, again, spawn = places
        self.check(plot == again and len({plot, olga, spawn}) == 3, "the last command decides where the compass points")


def test_together(server, program, report):
    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    Together(Trial(server, program, check)).run()
    server.stop()
