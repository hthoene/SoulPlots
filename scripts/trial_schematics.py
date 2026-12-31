"""Schematics of plots and roads in a plot world, also when the server is killed while it makes roads
anew. Part of `server.py test`."""

import re
import shutil
import time

from trial_players import Player
from trial_works import CELL, FILES, FIRST, GROUND, SECONDS, SIZE, TOP, WORLD, Works

SETTINGS = {
    **FILES,
    "worlds.toml": f'[worlds.{WORLD}]\nschematic = {{ specify_on_claim = true, schematics = ["house"] }}\n',
}
CHEST = 'chest{Items:[{Slot:0b,id:"diamond",count:5}]}'
# So far away nobody has been yet, in other files of the world than the first plots.
FAR = 11 * CELL


class Schematics(Works):
    def run(self):
        if not any(f"Loaded world {WORLD}" in line for line in self.server.lines):
            self.server.wait_for(f"Loaded world {WORLD}", 20)
        self.ask("gamerule random_tick_speed 0", "random_tick_speed")
        self.load(0, 3 * CELL)
        olga = Player(self.program, self.server, "Olga")
        self.server.ask("op Olga", "operator")
        self.server.say("gamemode creative Olga")
        self.go(olga, 20, TOP, 20)
        self.saving_roads(olga)
        self.old_roads(olga)
        self.saving_plots(olga)
        self.joining(olga)
        self.stopping(olga)
        olga.leave()
        self.joined_by_claiming()
        self.killed()
        self.not_loaded()

    # What stands on the road west of plot 1;1 and on the crossing beside it, and where that is
    # beside other plots: `by` blocks further.

    def has_west(self, by_x, by_z, stand=True):
        """The road on the west side of a plot. One for the east side of the last."""
        x, z = by_x, by_z
        conditions = [
            f"if block {x} {TOP} {z + 20} chest",
            f"if data block {x} {TOP} {z + 20} Items[0]",
            f"if block {x - 1} {TOP + 1} {z + 10} oak_log[axis=x]",
        ]
        return self.all(conditions) and self.stands(x + 0.5, z + 30.5, stand)

    def has_north(self, by_x, by_z, stand=True):
        """The same turned to the left, so that the north end is in the west."""
        x, z = by_x, by_z
        conditions = [
            f"if block {x + 20} {TOP} {z} chest",
            f"if data block {x + 20} {TOP} {z} Items[0]",
            f"if block {x + 10} {TOP + 1} {z + 1} oak_log[axis=z]",
        ]
        return self.all(conditions) and self.stands(x + 30.5, z + 0.5, stand)

    def all(self, conditions):
        missing = [condition for condition in conditions if not self.passes(condition)]
        if missing:
            print("missing:", missing, flush=True)
        return not missing

    def has_crossing(self, by_x, by_z, block="sea_lantern"):
        return self.block(by_x, TOP, by_z, block)

    def stands(self, x, z, is_there=True):
        """Exactly one armor stand, or none."""
        here = f"@e[type=armor_stand,x={x},y={TOP},z={z},distance=..0.4]"
        two = f"if entity {here}" if not is_there else f"unless entity {here}"
        if self.passes(two):
            return False
        return not is_there or self.count(here) == 1

    def count(self, who):
        answer = self.server.ask(f"execute in minecraft:{WORLD} if entity {who}", "Test (passed|failed)")
        found = re.search(r"Count: (\d+)", answer)
        return int(found[1]) if found else 0

    # The trials

    def saving_roads(self, olga):
        for command in (
            f"setblock 0 {TOP} 20 {CHEST}",
            f"setblock -1 {TOP + 1} 10 oak_log[axis=x]",
            f"summon armor_stand 0.5 {TOP} 30.5 {{NoGravity:1b}}",
            f"setblock 0 {TOP} 0 sea_lantern",
        ):
            self.ask(command, "Changed the block|Summoned")
        took = self.types(olga, "createroadschematic", "are being saved", self.saved())
        folder = self.server.own / "schematics/GEN_ROAD_SCHEMATIC" / WORLD
        names = sorted(file.name for file in folder.iterdir())
        self.check(names == ["intersection.schem", "sideroad.schem"], f"the roads are saved after {took:.2f} s: {names}")

        self.load(FAR, FAR + CELL)
        if self.server.is_wasm:
            self.check(self.block(FAR, TOP, FAR, "air"), "a new chunk has the road its world was made with")
            return
        self.check(self.has_west(FAR, FAR), "a new chunk has the road with chest and armor stand")
        self.check(self.has_north(FAR, FAR), "and the same one turned to the north")
        self.check(self.has_crossing(FAR, FAR), "and the crossing")
        self.check(self.block(FAR + 10, GROUND, FAR + 10, "grass_block"), "plots are as before")

    def saved(self):
        """What players read once the roads are saved."""
        return "New chunks keep the roads the world was made with" if self.server.is_wasm else "New chunks of plotworld have these roads"

    def old_roads(self, olga):
        self.check(self.block(CELL, TOP, 20, "air"), "old chunks have the old roads")
        self.types(olga, "debugroadregen plot", "being made anew", "The roads of plotworld are made anew")
        self.check(self.has_west(CELL, 0) and self.has_north(0, CELL), "the roads east and south of the plot are new")
        self.check(self.has_crossing(CELL, CELL), "so is their crossing")
        self.check(self.block(2 * CELL, TOP, 20, "air"), "others are not")
        self.ask(f"fill {2 * CELL} {TOP} 10 {2 * CELL} {TOP + 6} 12 stone", "filled")
        self.ask(f"setblock {2 * CELL + 20} {TOP} 20 gold_block", "Changed")
        took = self.types(olga, f"regenallroads {WORLD} 5", "anew in [0-9]+ parts", "The roads of plotworld are made anew")
        self.check(self.has_west(2 * CELL, 0) and self.has_north(0, 2 * CELL), f"all roads are new after {took:.2f} s")
        self.check(self.has_west(CELL, 0), "those that were are not doubled")
        high = f"{2 * CELL} {TOP} 10 {2 * CELL} {TOP + 5} 12"
        self.check(self.block(2 * CELL, TOP + 5, 11, "air"), f"what stood on it is gone: {high}")
        self.check(self.block(2 * CELL, TOP + 6, 11, "air") or self.block(2 * CELL, TOP + 6, 11, "stone"), "up to the height")
        self.check(self.block(2 * CELL + 20, TOP, 20, "gold_block"), "what stands on plots stays")
        self.ask(f"setblock {2 * CELL + 20} {TOP} 20 air", "Changed")

    def saving_plots(self, olga):
        self.types(olga, "claim", "1;1 is yours now")
        self.idle(WORLD, "1;1")
        # The claim took them to the edge of the plot.
        self.go(olga, 20, TOP, 20)
        for command in (
            f"fill 10 {TOP} 10 20 {TOP + 8} 20 bricks",
            f"setblock 12 {TOP + 9} 12 {CHEST}",
            f"summon armor_stand 14.5 {TOP + 9} 14.5 {{NoGravity:1b}}",
            f"setblock 45 {GROUND} 45 gold_block",
            "setblock 30 -20 30 diamond_ore",
        ):
            self.ask(command, "filled|Changed|Summoned")
        took = self.types(olga, "schematic save", "being written into a schematic", "saved as plotworld-1;1-Olga.schem")
        folder = self.server.own / "schematics"
        saved = folder / "plotworld-1;1-Olga.schem"
        self.check(saved.exists(), f"the plot is a file after {took:.2f} s")
        shutil.copy(saved, folder / "house.schem")
        self.types(olga, "schematic list", "Schematics: 2", "house.schem")

        # Straight from the claim.
        self.go(olga, 20, TOP, 20 + CELL)
        self.types(olga, "claim house", "1;2 is yours now", "The schematic is on the plot")
        self.go(olga, 20, TOP + 10, 20 + CELL)
        self.check(self.is_like_first(0, CELL), "a plot claimed with a schematic is like the saved one")
        self.types(olga, "clear", "The plot is cleared")
        self.check(self.block(12, TOP, 12 + CELL, "air"), "clearing takes it away")
        took = self.types(olga, "schematic paste house", "being put on plot", "The schematic is on the plot")
        self.check(self.is_like_first(0, CELL), f"so is one it was put on, after {took:.2f} s")
        self.types(olga, "schematic paste nothing", "there is no such file")
        self.types(olga, "schematic paste ../plots", "cannot be the name")
        (folder / "broken.schem").write_text("nothing")
        self.types(olga, "schematic paste broken", "damaged or no schematic")

        self.types(olga, "download", "being written into a file", r"lies on the server as plotworld-1_2-[0-9a-f]{32}\.schem")
        downloads = [file.stat().st_size for file in (self.server.own / "downloads").iterdir()]
        self.check(len(downloads) == 1 and downloads[0] > 100, f"a download is a file of {downloads} bytes")
        self.server.ask(f"plot schematic saveall {WORLD}", "Plots saved as schematics: 2")

    def is_like_first(self, by_x, by_z):
        """Whether a plot has the blocks, contents and beings of plot 1;1."""
        end = FIRST + SIZE - 1
        for z in (FIRST, FIRST + 32):
            for y in range(-64, 96, 16):
                to = f"{FIRST + by_x} {y} {z + by_z}"
                if not self.passes(f"if blocks {FIRST} {y} {z} {end} {y + 15} {min(z + 31, end)} {to} all"):
                    return False
        here = f"@e[type=armor_stand,x={14.5 + by_x},y={TOP + 9},z={14.5 + by_z},distance=..0.4]"
        return self.count(here) == 1

    def joining(self, olga):
        """Roads with schematics between plots that are joined, and back."""
        self.go(olga, 20, TOP + 10, 20)
        self.types(olga, "merge s", "consists of 2 plots", "The road between the plots is gone")
        self.check(self.block(20, TOP, CELL, "air") and self.stands(30.5, CELL + 0.5, False), "the road is gone with chest and armor stand")
        self.types(olga, "debugroadregen plot", "The roads of plotworld are made anew")
        self.check(self.block(20, TOP, CELL, "air"), "joined roads stay as they are when others are made anew")
        self.check(self.has_west(CELL, CELL), "those beside the plot have the schematic")
        self.server.ask(f"plot {WORLD};1;1 unlink", "plot confirm")
        self.server.ask("plot confirm", "single plots again")
        self.until("the road is back", f"if block 20 {TOP} {CELL} chest")
        self.idle(WORLD, "1;1")
        self.check(self.has_north(0, CELL), "with chest and armor stand")
        for id in ("1;1", "1;2"):
            self.server.ask(f"plot {WORLD};{id} delete", "plot confirm")
            self.server.ask("plot confirm", "is given up")
            self.until(f"{id} is as new", f"if block 45 {GROUND} {45 + CELL * (int(id[2]) - 1)} grass_block")
        self.nothing_left_on_plots()

    def nothing_left_on_plots(self):
        for z in (0, CELL):
            here = f"@e[type=!player,x={FIRST},y=-64,z={FIRST + z},dx={SIZE - 1},dy=300,dz={SIZE - 1}]"
            self.until("no being is left on the plot", f"unless entity {here}")

    def stopping(self, olga):
        self.types(olga, "regenallroads stop", "No roads are waiting")

    def joined_by_claiming(self):
        """A plot is claimed with a schematic beside another one of the same owner. The server is killed
        when both the schematic and joining them are still to come."""
        settings, log = (self.server.own / name for name in ("worlds.toml", "plots.log"))
        table = f"[worlds.{WORLD}.plot]\n"
        settings.write_text(settings.read_text().replace(table, f"{table}auto_merge = true\n"))
        self.server.ask("plot reload", "Settings and texts are up to date")
        olga = Player(self.program, self.server, "Olga")
        self.go(olga, 20, TOP, 20)
        self.types(olga, "claim", "1;1 is yours now")
        self.go(olga, 20, TOP, 20 + CELL)
        self.idle(WORLD, "1;1")
        start = log.stat().st_size
        self.types(olga, "claim house", "1;2 is yours now", "consists of 2 plots")
        end = time.time() + 10
        while '"order":"merge"' not in log.read_text()[start:]:
            self.check_time(end, "joining is written down")
        self.server.kill()
        self.server.start()
        self.server.wait_for(f"Loaded world {WORLD}", 20)
        self.load(0, 3 * CELL)
        self.idle(WORLD, "1;1")
        self.server.ask(f"plot {WORLD};1;2 info owner", "Owner: Olga")
        self.check(self.block(20, TOP, CELL, "air") and self.block(20, GROUND, CELL, "grass_block"), "claimed and killed: the road between the plots is gone")
        x, z = 12, 12 + CELL
        is_there = self.block(x, TOP, z, "bricks") and self.passes(f"if data block {x} {TOP + 9} {z} Items[0]")
        self.check(is_there and self.stands_on_house(x + 2.5, z + 2.5), "and the schematic is there once")
        self.server.ask(f"plot {WORLD};1;1 delete", "plot confirm")
        self.server.ask("plot confirm", "is given up")
        self.until("the road is back after giving up both", f"if block 20 {TOP} {CELL} chest")
        self.idle(WORLD, "1;1")

    def stands_on_house(self, x, z):
        return self.count(f"@e[type=armor_stand,x={x},y={TOP + 9},z={z},distance=..0.4]") == 1

    def check_time(self, end, what):
        if time.time() > end:
            self.check(False, what)
        time.sleep(0.01)

    def killed(self):
        """While all roads are made anew. Afterwards that goes on by itself."""
        self.load(FAR, FAR + CELL)
        for command in (f"setblock 0 {TOP} 0 glowstone", "save-all flush"):
            self.ask(command, "Changed the block|Saved")
        folder = self.server.own / "schematics"
        roads = folder / "GEN_ROAD_SCHEMATIC" / WORLD
        olga = Player(self.program, self.server, "Olga")
        self.go(olga, 20, TOP, 20)
        self.types(olga, "crs", self.saved())
        olga.leave()
        # From the next start on it is in every plot.
        shutil.copy(folder / "house.schem", roads / "plot.schem")
        self.server.ask(f"plot regenallroads {WORLD}", "plot confirm")
        self.server.ask("plot confirm", "are being made anew in")
        near, far = (f"if block {at} {TOP} {at} glowstone" for at in (CELL, FAR))
        # Both in the same moment: until a second question is answered, all may be over.
        is_near = is_done = False
        while not is_near:
            start = len(self.server.lines)
            for condition in (near, far):
                self.server.say(f"execute in minecraft:{WORLD} {condition}")
            answers = lambda: [line for line in self.server.lines[start:] if re.search("Test (passed|failed)", line)]
            while len(answers()) < 2:
                time.sleep(0.002)
            is_near, is_done = ("passed" in line for line in answers()[:2])
        self.server.kill()
        self.check(not is_done, "killed while roads are made anew")
        self.server.start()
        self.server.wait_for(f"Loaded world {WORLD}", 20)
        self.server.wait_for("The roads of plotworld are made anew", SECONDS)
        self.load(0, 3 * CELL)
        self.load(FAR, FAR + CELL)
        self.check(self.passes(near) and self.passes(far), "it went on and all roads are new")
        self.check(self.has_west(CELL, 0) and self.has_north(FAR, FAR), "each with one chest and one armor stand")
        new = 21 * CELL
        self.load(new, new + CELL)
        if self.server.is_wasm:
            self.check(self.block(new + 12, TOP + 9, new + 12, "air"), "new plots are as the world was made")
            return
        self.check(self.block(new + 12, TOP + 9, new + 12, "chest") and self.block(new + 45, GROUND, new + 45, "gold_block"), "new plots have the schematic for plots")
        self.check(self.passes(f"if data block {new + 12} {TOP + 9} {new + 12} Items[0]"), "with the contents of its chest")
        self.check(self.count(f"@e[type=armor_stand,x={new + 14.5},y={TOP + 9},z={new + 14.5},distance=..0.4]") == 1, "and its armor stand")

    def not_loaded(self):
        """Roads in parts of the world that are only on the disk."""
        for at in (CELL, FAR):
            self.ask(f"setblock {at} {TOP} {at} air", "Changed the block")
        self.ask("forceload remove all", "force loaded")
        self.server.stop()
        self.server.start()
        self.server.wait_for(f"Loaded world {WORLD}", 20)
        self.check(not self.passes(f"if loaded {FAR} 0 {FAR}"), "after a start the far roads are not loaded")
        self.server.ask(f"plot regenallroads {WORLD}", "plot confirm")
        self.server.ask("plot confirm", "are being made anew in")
        self.server.wait_for("The roads of plotworld are made anew", SECONDS)
        self.load(CELL, CELL)
        self.load(FAR, FAR)
        self.check(all(self.block(at, TOP, at, "glowstone") for at in (CELL, FAR)), "roads that were not loaded are new")


def test_schematics(new_server, program, report):
    """`new_server` starts one with these files."""

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    server = new_server(SETTINGS)
    Schematics(server, program, check).run()
    server.stop()
