"""What commands do to the ground of a plot world, also when the server is killed in between. Part of
`server.py test`, only for the native build: the other one has no plot worlds."""

import re
import time

from trial_players import Player

WORLD, LARGE = "plotworld", "large"
FILES = {
    "config.toml": "op-permissions = true\n",
    "worlds.toml": f"[worlds.{WORLD}]\n[worlds.{LARGE}]\nplot.size = 256\n",
}
# The first plot begins here. Each cell has 42 blocks of plot and 7 of road.
FIRST, SIZE, CELL = 4, 42, 49
# The highest layer of a plot world's ground, and that of the wall's top.
GROUND, TOP = 62, 63
SECONDS = 30


class Works:
    def __init__(self, server, player, check):
        self.server, self.program, self.check = server, player, check

    # Asking and waiting

    def ask(self, command, pattern="", world=WORLD, seconds=10):
        return self.server.ask(f"execute in minecraft:{world} run {command}", pattern, seconds)

    def passes(self, condition, world=WORLD):
        return "passed" in self.server.ask(f"execute in minecraft:{world} {condition}", r"Test (passed|failed)")

    def block(self, x, y, z, kind, world=WORLD):
        return self.passes(f"if block {x} {y} {z} {kind}", world)

    def until(self, what, condition, world=WORLD, seconds=SECONDS):
        end = time.time() + seconds
        while not self.passes(condition, world):
            if time.time() > end:
                self.check(False, what)
            time.sleep(0.05)
        self.check(True, what)

    def load(self, low, high, world=WORLD):
        """At most 256 chunks belong to one command."""
        for x in range(low, high + 1, 256):
            for z in range(low, high + 1, 256):
                ends = f"{min(x + 255, high)} {min(z + 255, high)}"
                self.ask(f"forceload add {x} {z} {ends}", "force loaded|No chunks", world)
        for x in range(low, high + 16, 16):
            x = min(x, high)
            while not self.passes(f"if loaded {x} 0 {high}", world) or not self.passes(f"if loaded {high} 0 {x}", world):
                time.sleep(0.1)

    def is_untouched(self, at, size, world=WORLD, cell=CELL, heights=(-64, 95)):
        """Whether a square looks like the same one of cells nobody ever owned, which are three
        further. What is asked first is answered first, so all is asked at once."""
        boxes = []
        for x in range(at[0], at[0] + size, 32):
            for z in range(at[1], at[1] + size, 32):
                ends = [min(low + 31, first + size - 1) for low, first in ((x, at[0]), (z, at[1]))]
                for y in range(heights[0], heights[1] + 1, 32):
                    y_end = min(y + 31, heights[1])
                    other = x + 3 * cell, z + 3 * cell
                    boxes.append(f"{x} {y} {z} {ends[0]} {y_end} {ends[1]} {other[0]} {y} {other[1]}")
        end = time.time() + SECONDS
        while boxes:
            start = len(self.server.lines)
            for box in boxes:
                self.server.say(f"execute in minecraft:{world} if blocks {box} all")
            answers = lambda: [l for l in self.server.lines[start:] if re.search(r"Test (passed|failed)|not loaded", l)]
            with self.server.news:
                self.server.news.wait_for(lambda: len(answers()) >= len(boxes), SECONDS)
            found = answers()
            if len(found) < len(boxes) or any("failed" in line for line in found) or time.time() > end:
                print("not the same:", *(f"{box}: {line}" for box, line in zip(boxes, found) if "passed" not in line), sep="\n", flush=True)
                return False
            # After a start, chunks in the middle can come after those at the edge.
            boxes = [box for box, line in zip(boxes, found) if "passed" not in line]
            time.sleep(0.1 if boxes else 0)
        return True

    def nothing_left(self, what, world=WORLD):
        """No being and no item anywhere: neither what stood there nor what fell out of it."""
        self.check(self.passes("unless entity @e[type=!player,distance=0..]", world), f"{what}: nothing lies around")

    def types(self, player, line, *wanted, seconds=SECONDS):
        """Types a command and waits for each of these answers. Answers how long that took."""
        start, begin = len(player.heard), time.time()
        player.do(f"/plot {line}")
        for text in wanted:
            chat = lambda: [l for l in player.heard[start:] if l.startswith("chat ") and re.search(text, l)]
            with player.news:
                is_there = player.news.wait_for(chat, seconds)
            self.check(bool(is_there), f"/plot {line}: {[l[5:] for l in player.heard[start:] if l.startswith('chat ')]}")
        return time.time() - begin

    def go(self, player, x, y, z, world=WORLD):
        start = len(player.heard)
        self.ask(f"tp {player.name} {x + 0.5} {y} {z + 0.5}", "Teleported", world)
        player.wait_for("at", start)

    # The trials

    def run(self):
        for world in (WORLD, LARGE):
            if not any(f"Loaded world {world}" in line for line in self.server.lines):
                self.server.wait_for(f"Loaded world {world}", 20)
            # Grass that dies below what stood on it comes back later than it is looked at.
            self.ask("gamerule random_tick_speed 0", "random_tick_speed", world)
        self.load(0, 6 * CELL)
        olga = Player(self.program, self.server, "Olga")
        self.server.ask("op Olga", "operator")
        # So that nobody falls.
        self.server.say("gamemode creative Olga")
        self.go(olga, 20, GROUND + 1, 20)
        self.claiming(olga)
        self.clearing(olga)
        self.changing(olga)
        self.merging(olga)
        self.giving_up(olga)
        olga.leave()
        self.killed()

    def claiming(self, olga):
        self.types(olga, "claim", "1;1 is yours now")
        for id in ("2;1", "1;2", "2;2"):
            self.server.ask(f"plot {WORLD};{id} setowner Olga", rf"{id} belongs to Olga now")
        self.until("the wall of a claimed plot has another top", f"if block 3 {TOP} 20 sandstone_slab")
        self.until("so has that of the last one", f"if block 95 {TOP} 60 sandstone_slab")
        self.until("a sign appears", f"if block 3 {TOP} 2 oak_wall_sign")
        text = self.ask(f"data get block 3 {TOP} 2 front_text.messages", "block data|no block entity")
        self.check("1;1" in text and "Olga" in text, f"the sign says whose it is: {text}")

    def fill(self, x, z):
        """Everything that could be left over on a plot that begins here."""
        for command in (
            f"fill {x} {TOP} {z} {x + 41} {TOP + 9} {z + 41} stone",
            f"fill {x} 0 {z} {x + 41} 15 {z + 41} air",
            f"setblock {x + 5} {TOP + 10} {z + 5} chest{{Items:[{{Slot:0b,id:\"diamond\",count:64}}]}}",
            f"setblock {x + 5} {TOP + 12} {z + 5} hopper{{Items:[{{Slot:0b,id:\"diamond\",count:64}}]}}",
            f"setblock {x + 7} {TOP + 10} {z + 5} water",
            f"setblock {x + 9} {TOP + 10} {z + 5} torch",
            f"summon chest_minecart {x + 12} {TOP + 10} {z + 12} {{Items:[{{Slot:0b,id:\"diamond\",count:64}}]}}",
            f"summon item {x + 14} {TOP + 10} {z + 12} {{Item:{{id:\"diamond\",count:3}}}}",
            f"summon armor_stand {x + 16} {TOP + 10} {z + 12}",
        ):
            self.ask(command, r"filled|Changed the block|Summoned")

    def clearing(self, olga):
        self.fill(FIRST, FIRST)
        self.go(olga, 20, TOP + 10, 20)
        took = self.types(olga, "clear", "1;1 is being cleared", "The plot is cleared")
        self.check(self.is_untouched((FIRST, FIRST), SIZE), f"a cleared plot is as new, after {took:.2f} s")
        self.nothing_left("cleared")
        took = self.types(olga, "clear", "The plot is cleared")
        self.check(True, f"clearing it again took {took:.2f} s")
        # The console is asked first.
        self.server.ask(f"plot {WORLD};1;1 clear", "plot confirm")
        self.server.ask("plot confirm", "1;1 is being cleared")
        self.idle(WORLD, "1;1")

    def changing(self, olga):
        self.go(olga, 20, TOP, 20)
        for part, y, x, z in (
            ("main", 30, 10, 10),
            ("floor", GROUND, 10, 10),
            ("air", 200, 10, 10),
            ("middle", GROUND, 24, 24),
            ("outline", 80, 4, 10),
            ("wall", 30, 3, 10),
            ("border", TOP, 3, 10),
        ):
            self.types(olga, f"set {part} andesite", "The plot has its new blocks")
            self.check(self.block(x, y, z, "andesite"), f"{part} is changed")
        self.types(olga, "set floor stone,oak_door", "cannot be used|The plot has its new blocks")
        self.types(olga, "setbiome desert", "The plot has its new biome")
        self.check(self.passes("if biome 10 70 10 desert"), "it has another biome")
        self.types(olga, "clear", "The plot is cleared")
        self.check(self.passes("if biome 10 70 10 forest"), "clearing brings the old biome back")
        self.until("clearing brings the wall back", "if block 3 30 10 stone")

    def merging(self, olga):
        self.go(olga, 20, TOP, 20)
        took = self.types(olga, "merge e", "consists of 2 plots", "The road between the plots is gone")
        self.check(self.block(48, GROUND, 20, "grass_block") and self.block(46, TOP, 20, "air"), f"the road is plot, after {took:.2f} s")
        self.check(self.block(48, TOP, 3, "sandstone_slab"), "the wall outside is closed")
        self.types(olga, "merge all", "consists of 4 plots", "The road between the plots is gone")
        self.check(self.block(48, GROUND, 48, "grass_block"), "the crossing is plot")
        for x in (47, 48, 49):
            self.ask(f"setblock {x} {TOP + 3} 20 gold_block", "Changed")
        self.go(olga, 46, TOP, 20)
        self.server.ask(f"plot {WORLD};1;1 unlink", "3 blocks built there")
        self.server.ask("plot confirm", "single plots again")
        self.until("the crossing is road", "if block 48 62 48 quartz_block")
        self.until("walls come back", f"if block 46 {TOP} 20 sandstone_slab")
        self.check(self.block(48, TOP + 3, 20, "air"), "what was built on the road is gone")
        self.until("whoever stood there is lifted", f"if entity @a[name=Olga,x=46,z=20,dx=0,dz=0,y={TOP + 1},dy=0]")

    def giving_up(self, olga):
        self.fill(FIRST + CELL, FIRST)
        for id in ("2;1", "1;2", "1;1", "2;2"):
            self.go(olga, FIRST + 10 + CELL * (int(id[0]) - 1), TOP + 10, FIRST + 10 + CELL * (int(id[2]) - 1))
            self.types(olga, "delete", f"{id} is given up", "free for somebody else")
        self.check(self.is_untouched((0, 0), 2 * CELL), "without owners all is as new, walls and roads too")
        self.nothing_left("given up")

    # Killing the server

    def killed(self):
        """In the middle of clearing, and of merging. Afterwards it goes on by itself."""
        cell, far = 263, 3 * 263
        self.load(0, 6 * cell + 16, LARGE)
        for id in ("1;1", "2;1"):
            self.server.ask(f"plot {LARGE};{id} setowner Olga", f"{id} belongs to Olga now")
        self.until("the wall follows", f"if block 3 {TOP} 200 sandstone_slab", LARGE)
        for part in ("floor", "main"):
            self.server.ask(f"plot {LARGE};1;1 set {part} andesite,diorite", "on the way")
            self.until(f"{part} is changed", f"unless block 250 {GROUND if part == 'floor' else -60} 250 {'grass_block' if part == 'floor' else 'stone'}", LARGE)
            self.idle(LARGE, "1;1")
        self.ask(f"setblock 250 {TOP} 250 chest{{Items:[{{Slot:0b,id:\"diamond\",count:64}}]}}", "Changed", LARGE)
        self.ask("save-all flush", "Saved")
        self.server.ask(f"plot {LARGE};1;1 clear", "plot confirm")
        self.server.ask("plot confirm", "is being cleared")
        self.until("the first blocks are cleared", f"if block 10 {GROUND} 10 grass_block", LARGE)
        is_done = self.block(250, GROUND, 250, "grass_block", LARGE)
        self.server.kill()
        self.check(not is_done, "killed in the middle of clearing")
        self.back()
        self.idle(LARGE, "1;1")
        self.check(self.is_untouched((4, 4), 256, LARGE, cell), "it went on and all is cleared")
        self.nothing_left("cleared after a crash", LARGE)

        plots = self.server.folder / "plugins/soulplots/plots.log"
        start = plots.stat().st_size
        self.server.ask(f"plot {LARGE};1;1 merge e", "consists of 2 plots")
        # The answer comes first, the file is written right after it.
        end = time.time() + 10
        while '"lots"' not in plots.read_text()[start:]:
            if time.time() > end:
                self.check(False, "the merge is not in plots.log")
            time.sleep(0.01)
        self.server.kill()
        self.back()
        self.idle(LARGE, "1;1")
        for z in range(4, 260, 5):
            if not self.block(263, GROUND, z, "grass_block", LARGE) or not self.block(260, TOP, z, "air", LARGE):
                self.check(False, f"the road is not gone at {z}")
        self.check(self.block(263, TOP, 3, "sandstone_slab", LARGE), "killed while merging, it went on")

    def back(self):
        self.server.start()
        self.server.wait_for(f"Loaded world {LARGE}", 20)
        self.load(0, 6 * 263 + 16, LARGE)

    def idle(self, world, id):
        """Until no work runs on a plot. A component nobody can set asks for nothing else."""
        end = time.time() + 120
        while "Work is still running" in self.server.ask(f"plot {world};{id} set floor nonsense", "still running|no blocks"):
            if time.time() > end:
                self.check(False, f"plot {id} is worked on for two minutes")
            time.sleep(0.1)


def test_works(new_server, program, report):
    """`new_server` starts one with these files."""

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    server = new_server(FILES)
    Works(server, program, check).run()
    server.stop()
