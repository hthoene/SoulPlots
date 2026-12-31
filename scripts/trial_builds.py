"""A world of plots with the native build and the WASM build after each other, on a real server. Nothing
that is built there is lost, whichever build has made the world. Part of `server.py test`."""

import json
import pathlib
import shutil
import time

# Plots of 42 blocks and roads of 7: 1;1 begins at 4, 4. Grass lies at 62.
WORLD = "town"
OWNER = "00000000-0000-0000-0000-000000000001"
FILES = {
    "config.toml": "op-permissions = true\nmessages.repeat-after-ms = 0\n",
    "worlds.toml": f'[worlds.{WORLD}]\nplot.floor = "stone,andesite,diorite"\n',
    "plots.log": json.dumps({"plots": {f"{WORLD};1;1": {"owner": OWNER}}}) + "\n",
}
ON_PLOT, ON_FREE = (10, 63, 10), (60, 63, 10)
NATIVE = "The native package of SoulPlots has made this world"


def test_both_builds(new_server, report):
    """`new_server` starts one with whether it is the WASM build, a name and the plugin's files."""
    Trial(new_server, "builds-pattern", True, report).pattern()
    Trial(new_server, "builds-generator", False, report).generator()


class Trial:
    def __init__(self, new_server, name, wasm, report):
        self.report, self.wasm = report, wasm
        # The packages come from servers of their own.
        self.other = new_server(not wasm, f"{name}-other", {})
        self.other.stop()
        self.server = new_server(wasm, name, FILES)

    def check(self, is_right, what):
        if not is_right:
            raise ValueError(what)
        self.report("ok ", what)

    def switch(self, extra=""):
        """Stops the server and starts it with the other build, which gets what the first one kept."""
        self.server.stop()
        self.wasm = not self.wasm
        plugins, others = self.server.folder / "plugins", self.other.folder / "plugins"
        kept, parked = self.server.own, self.server.folder / "parked"
        shutil.move(kept, parked)
        if extra:
            with open(self.server.folder / "soulshale.toml", "a") as settings:
                settings.write(extra)
        # The folders of the plugins change places, with the layer and its permissions.
        swap = self.server.folder / "swap"
        plugins.rename(swap)
        others.rename(plugins)
        swap.rename(others)
        own = plugins / ("wasm" if self.wasm else "") / pathlib.Path(kept).name
        shutil.rmtree(own, ignore_errors=True)
        shutil.move(parked, own)
        self.server.own, self.other.own = own, kept
        self.server.is_wasm, self.other.is_wasm = self.wasm, not self.wasm
        self.server.start()

    def passes(self, condition):
        return "passed" in self.server.ask(f"execute in minecraft:{WORLD} {condition}", r"Test (passed|failed)")

    def is_block(self, at, kind):
        return self.passes(f"if block {at[0]} {at[1]} {at[2]} {kind}")

    def load(self, x, z):
        self.server.ask(f"execute in minecraft:{WORLD} run forceload add {x} {z}", "force load")
        end = time.time() + 20
        while not self.passes(f"if loaded {x} 0 {z}"):
            if time.time() > end:
                self.check(False, f"the chunk at {x} {z} is loaded")
            time.sleep(0.05)

    def build(self):
        self.server.wait_for(f"Loaded world {WORLD}", 20)
        for x, y, z in (ON_PLOT, ON_FREE):
            self.load(x, z)
            self.server.ask(f"execute in minecraft:{WORLD} run setblock {x} {y} {z} gold_block", "Changed the block")
        self.mixture = self.floor(0)
        self.server.ask("save-all flush", "Saved")

    def floor(self, x):
        """Which of the three blocks lies where in a row of a plot's floor."""
        kinds = ("stone", "andesite", "diorite")
        return [next((kind for kind in kinds if self.is_block((x + by, 62, 30), kind)), None) for by in range(4, 24)]

    def is_there(self, what):
        for x, _, z in (ON_PLOT, ON_FREE):
            self.load(x, z)
        self.check(self.is_block(ON_PLOT, "gold_block") and self.is_block(ON_FREE, "gold_block"), what)
        self.check(self.floor(0) == self.mixture, f"{what}: the floor too")

    def pattern(self):
        """A world of the WASM build. The native one opens it too, and its chunks go on as they were."""
        self.build()
        self.check(len(set(self.mixture)) == 3, f"the server mixes the floor: {self.mixture}")
        self.switch()
        self.server.wait_for(f"Loaded world {WORLD}", 20)
        self.is_there("the native build opens a world of the WASM build")
        self.load(4900 + 10, 10)
        self.check(self.is_block((4900 + 10, 62, 10), "stone") or not self.is_block((4900 + 10, 62, 10), "air"), "new chunks have ground")
        # Clearing makes the ground as the server has made it.
        self.server.ask(f"plot {WORLD};1;1 clear", "plot confirm|cleared")
        self.server.ask("plot confirm", "clear")
        end = time.time() + 30
        while self.is_block(ON_PLOT, "gold_block") and time.time() < end:
            time.sleep(0.1)
        time.sleep(1)
        self.check(not self.is_block(ON_PLOT, "gold_block"), "the plot is cleared")
        self.check(self.floor(0) == self.mixture, "and its floor is mixed as before")
        self.switch()
        self.server.wait_for(f"Loaded world {WORLD}", 20)
        self.load(ON_FREE[0], ON_FREE[2])
        self.check(self.is_block(ON_FREE, "gold_block"), "and the WASM build opens it again")
        self.server.stop()

    def generator(self):
        """A world of the native build. The other one says what is wrong, and leaves it as it is."""
        self.build()
        self.switch()
        self.report("ok ", self.server.wait_for(NATIVE, 20).split("]: ", 1)[-1])
        self.check(not any(self.server.own.glob("patterns/*")), "no pattern is written for it")
        self.server.ask(f"plot {WORLD};1;1 info owner", "Owner")
        self.switch()
        self.server.wait_for(f"Loaded world {WORLD}", 20)
        self.is_there("the native build opens its world again")
        # In [extra-worlds] the server opens it by itself.
        self.switch(f"\n[extra-worlds.{WORLD}]\n")
        self.server.wait_for(NATIVE, 20)
        self.switch()
        self.server.wait_for(f"Loaded world {WORLD}", 20)
        self.is_there("also after the server itself has opened it")
        self.server.stop()
