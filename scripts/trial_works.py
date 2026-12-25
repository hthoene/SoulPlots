"""What commands do to the ground of a plot world, also when the server is killed in between. Part of
`server.py test`, only for the native build: the other one has no plot worlds."""

import re
import shutil
import threading
import time

from trial_players import Player

WORLD, LARGE = "plotworld", "large"
FILES = {
    "config.toml": "op-permissions = true\nqueue.disk-warning = 10\n",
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
        return "passed" in self.server.ask(f"execute in minecraft:{world} {condition}", r"Test (passed|failed)|not loaded")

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

    def is_same(self, one, two, size, world=WORLD, heights=(-64, 95)):
        """Whether two squares have the same blocks with the same contents. What is asked first is
        answered first, so all is asked at once."""
        boxes = []
        for x in range(0, size, 32):
            for z in range(0, size, 32):
                x_end, z_end = (min(low + 31, size - 1) for low in (x, z))
                for y in range(heights[0], heights[1] + 1, 32):
                    y_end = min(y + 31, heights[1])
                    boxes.append(
                        f"{one[0] + x} {y} {one[1] + z} {one[0] + x_end} {y_end} {one[1] + z_end}"
                        f" {two[0] + x} {y} {two[1] + z}"
                    )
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

    def is_untouched(self, at, size, world=WORLD, cell=CELL, heights=(-64, 95)):
        """Whether a square looks like the same one of cells nobody ever owned, which are three
        further."""
        return self.is_same(at, [place + 3 * cell for place in at], size, world, heights)

    def count(self, kind, at=None, size=SIZE, world=WORLD):
        """How many beings of a kind stand on a square, or anywhere in the world."""
        where = f"x={at[0]},y=-64,z={at[1]},dx={size - 1},dy=300,dz={size - 1}" if at else "distance=0.."
        answer = self.server.ask(
            f"execute in minecraft:{world} if entity @e[type={kind},{where}]", r"Test (passed|failed)"
        )
        found = re.search(r"passed\D*(\d+)", answer)
        return int(found[1]) if found else 0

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
        # Plugins know it a tick later, as the answer to this.
        self.passes(f"if entity {player.name}", world)

    # The trials

    def ready(self, *worlds):
        for world in worlds:
            if not any(f"Loaded world {world}" in line for line in self.server.lines):
                self.server.wait_for(f"Loaded world {world}", 20)
            # Grass that dies below what stood on it comes back later than it is looked at.
            self.ask("gamerule random_tick_speed 0", "random_tick_speed", world)

    def players(self):
        self.ready(WORLD)
        self.load(0, 6 * CELL)
        olga, greg = (Player(self.program, self.server, name) for name in ("Olga", "Greg"))
        self.server.ask("op Olga", "operator")
        # So that nobody falls.
        self.server.say("gamemode creative @a")
        self.go(olga, 20, GROUND + 1, 20)
        self.claiming(olga)
        self.clearing(olga)
        self.changing(olga)
        self.merging(olga)
        self.giving_up(olga)
        self.going(olga)
        self.saving(olga)
        self.single_permissions(olga, greg)
        for player in (olga, greg):
            player.leave()

    def claiming(self, olga):
        self.types(olga, "claim", "1;1 is yours now")
        for id in ("2;1", "1;2", "2;2"):
            self.server.ask(f"plot {WORLD};{id} setowner Olga", rf"{id} belongs to Olga now")
        self.until("the wall of a claimed plot has another top", f"if block 3 {TOP} 20 sandstone_slab")
        self.until("so has that of the last one", f"if block 95 {TOP} 60 sandstone_slab")
        self.until("a sign appears", f"if block 3 {TOP} 2 oak_wall_sign")
        text = self.ask(f"data get block 3 {TOP} 2 front_text.messages", "block data|no block entity")
        self.check("1;1" in text and "Olga" in text, f"the sign says whose it is: {text}")
        colors = re.findall(r'color"?: ?"(\w+)"', text)
        self.check(sorted(colors) == ["dark_gray", "gold", "gold", "gray", "gray"], f"and is coloured: {colors}")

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
        # The walls are a work of their own, after the player has read that the plot is free.
        end = time.time() + SECONDS
        while not (is_new := self.is_untouched((0, 0), 2 * CELL)) and time.time() < end:
            time.sleep(0.1)
        self.check(is_new, "without owners all is as new, walls and roads too")
        self.nothing_left("given up")

    def corner(self, id, cell=CELL):
        """The first block of a plot."""
        return [FIRST + cell * (int(part) - 1) for part in id.split(";")]

    def furnish(self, id, world=WORLD, size=SIZE, cell=CELL):
        """Things that must neither be lost nor come twice. Answers how many beings stand there."""
        x, z = self.corner(id, cell)
        places = [(x + a, z + b) for a in (2, size // 2, size - 3) for b in (2, size // 2, size - 3)]
        for number, (a, b) in enumerate(places):
            for command in (
                f"setblock {a} {TOP} {b} chest{{Items:[{{Slot:0b,id:\"diamond\",count:{number + 1}}}]}}",
                f"summon chest_minecart {a} {TOP + 1} {b} {{NoGravity:1b,Items:[{{Slot:0b,id:\"diamond\",count:{number + 1}}}]}}",
                f"summon armor_stand {a} {TOP + 3} {b} {{NoGravity:1b,Tags:[\"n{number}\"]}}",
            ):
                self.ask(command, r"Changed the block|Summoned", world)
        return len(places)

    def has_all(self, what, ids, count, world=WORLD, size=SIZE, cell=CELL):
        """Whether these plots, and nothing else in the world, have so many beings each."""
        wanted = [count] * len(ids)
        for kind in ("chest_minecart", "armor_stand"):
            # After a start the beings of a chunk come later than its blocks.
            end = time.time() + SECONDS
            while True:
                found = [self.count(kind, self.corner(id, cell), size, world) for id in ids]
                everywhere = self.count(kind, world=world)
                if everywhere >= sum(wanted) or time.time() > end:
                    break
                time.sleep(0.1)
            self.check(found == wanted and everywhere == sum(wanted), f"{what}: {kind} {found} of {everywhere}")
        self.check(self.count("item", world=world) == 0, f"{what}: nothing lies around")

    def going(self, olga):
        """Copying, moving and swapping."""
        self.go(olga, 20, TOP, 20)
        self.types(olga, "claim", "1;1 is yours now")
        self.go(olga, 20, TOP, 20)
        self.types(olga, "setbiome desert", "The plot has its new biome")
        self.types(olga, "set main andesite,diorite", "The plot has its new blocks")
        count = self.furnish("1;1")
        self.types(olga, "backup save", "is being made", "The backup is made")
        one, two, three = (self.corner(id) for id in ("1;1", "2;1", "1;2"))

        took = self.types(olga, "copy 2;1", "1;1 is being copied to .*2;1", "The plot is copied")
        self.check(self.is_same(one, two, SIZE), f"the copy is the same, after {took:.2f} s")
        self.has_all("copied", ("1;1", "2;1"), count)
        self.check(self.passes(f"if biome {two[0]} 70 {two[1]} desert"), "the biome came along")
        self.check(self.block(two[0] - 1, TOP, 20, "sandstone_slab"), "the copy has the wall of an owned plot")
        self.check(self.block(one[0] + 40, TOP, one[1] - 1, "sandstone_slab"), "the source has its own")
        start = len(olga.heard)
        self.types(olga, "2;1 backup list", "Backups of plot .*2;1|There are no backups of plot .*2;1")
        self.check(not [l for l in olga.heard[start:] if "made by" in l], "but not the backups")

        self.types(olga, "move 2;1", "Plot 2;1 already has an owner")
        start = len(olga.heard)
        took = self.types(olga, "move 1;2", "1;1 is being moved to .*1;2", "The plot is moved")
        self.check(not [l for l in olga.heard[start:] if l.startswith("at ")], "whoever stood there stays")
        self.check(self.is_same(three, two, SIZE), f"the moved plot is the same, after {took:.2f} s")
        self.check(self.is_untouched((0, 0), CELL - 1), "nothing is left where it was, the wall included")
        self.has_all("moved", ("2;1", "1;2"), count)
        self.server.ask(f"plot {WORLD};1;2 info owner", "Owner: Olga")
        self.server.ask(f"plot {WORLD};1;1 info", "has no owner")
        self.types(olga, "1;2 backup list", "Backups of plot .*1;2", "made by Olga")

        self.types(olga, "2;1 set floor gold_block", "The plot has its new blocks")
        self.types(olga, "2;1 swap 1;2", "2;1 and .*1;2 are being swapped", "The plots are swapped")
        floors = [self.block(at[0] + 9, GROUND, at[1] + 9, kind) for at, kind in ((two, "grass_block"), (three, "gold_block"))]
        self.check(floors == [True, True], "both have the ground of the other")
        self.has_all("swapped", ("2;1", "1;2"), count)
        self.types(olga, "2;1 backup list", "Backups of plot .*2;1", "made by Olga")
        self.types(olga, "1;2 delete", "is given up", "free for somebody else")
        self.has_all("one given up", ("2;1",), count)

    def saving(self, olga):
        """Backups: 2;1 is as it was when the first one was made."""
        two, count = self.corner("2;1"), 9
        self.types(olga, "2;1 copy 1;2", "The plot is copied")
        self.types(olga, "2;1 clear", "The plot is cleared")
        self.types(olga, "2;1 backup", "before /plot clear by Olga", "made by Olga")
        took = self.types(olga, "2;1 backup load 2", "is being brought back", "The backup is back")
        self.check(self.is_same(two, self.corner("1;2"), SIZE), f"the backup has everything, after {took:.2f} s")
        self.has_all("brought back", ("2;1", "1;2"), count)
        for _ in range(3):
            self.types(olga, "2;1 backup save", "The backup is made")
        start = len(olga.heard)
        self.types(olga, "2;1 backup list", "Backups of plot .*2;1", "4 is|3 · ")
        listed = [l for l in olga.heard[start:] if "made by Olga" in l]
        self.check(len(listed) == 3, f"only three are kept: {listed}")
        self.types(olga, "2;1 delete", "free for somebody else")
        # For admins only, and only for a while.
        self.types(olga, "2;1 backup load 1", "is being brought back", "The backup is back")
        self.has_all("a plot that was given up is brought back", ("2;1", "1;2"), count)
        self.server.ask(f"plot {WORLD};2;1 setowner Olga", "2;1 belongs to Olga now")
        self.idle(WORLD, "2;1")
        for id in ("2;1", "1;2"):
            self.types(olga, f"{id} delete", "free for somebody else")
        self.nothing_left("given up")

    def single_permissions(self, olga, greg):
        """Greg is no operator and has only the permissions of crates/soulplots/src/trial.rs."""
        self.go(greg, 20, TOP, 20)
        may_not = "You may not do that. You would need the permission soulplots.{}"
        # What nobody lets them do is not even there.
        unknown = "command.unknown"
        not_yours = "is not yours. You would need the permission soulplots.admin.command.{}"
        self.types(greg, "claim", "1;1 is yours now")
        self.go(greg, 20, TOP, 20)
        self.types(greg, "set floor stone", "The plot has its new blocks")
        self.types(greg, "set wall stone", may_not.format("set.wall"))
        self.types(greg, "copy 2;1", unknown)
        self.types(greg, "backup load 1", unknown)
        self.types(greg, "setowner Olga", unknown)
        self.types(greg, "clear", "Clear plot .*1;1")
        self.types(greg, "confirm", "1;1 is being cleared", "The plot is cleared")
        self.types(greg, "move 2;1", "The plot is moved")
        self.go(olga, 20, TOP, 20)
        self.types(olga, "claim", "1;1 is yours now")
        self.go(olga, 20, TOP, 20)
        # The server throws out who types too much at once.
        time.sleep(4)
        for line, node in (("clear", "clear"), ("set floor stone", "set"), ("move 2;2", "move"), ("swap 2;1", "swap")):
            self.types(greg, line, not_yours.format(node))
        self.types(greg, "backup save", "is not yours. You would need the permission soulplots.admin.backup.other")

        self.types(olga, "setowner Greg", "1;1 belongs to Greg now")
        self.server.ask(f"plot {WORLD};1;1 info owner", "Owner: Greg")
        self.idle(WORLD, "1;1")
        # The sign is written after the answer to the command.
        end = time.time() + 20
        while True:
            text = self.ask(f"data get block 3 {TOP} 2 front_text.messages", "block data|no block entity")
            is_new = "Greg" in text and "Olga" not in text
            if is_new or time.time() > end:
                break
            time.sleep(0.2)
        self.check(is_new, f"the sign says whose it is now: {text}")
        self.types(olga, "setowner none", "Nobody owns plot .*1;1 any more")
        self.until("its wall is that of a free plot", f"if block 3 {TOP} 20 stone_slab")

    # Killing the server

    def killed(self):
        """In the middle of clearing, and of merging. Afterwards it goes on by itself."""
        self.ready(LARGE)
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
        self.ask("save-all flush", "Saved", seconds=30)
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
        self.is_written("merge")
        self.server.kill()
        self.back()
        self.idle(LARGE, "1;1")
        for z in range(4, 260, 5):
            if not self.block(263, GROUND, z, "grass_block", LARGE) or not self.block(260, TOP, z, "air", LARGE):
                self.check(False, f"the road is not gone at {z}")
        self.check(self.block(263, TOP, 3, "sandstone_slab", LARGE), "killed while merging, it went on")

    def killed_going(self):
        """While plots go elsewhere: while they are written down, and with half of the ground there and
        saved."""
        self.ready(LARGE)
        cell, size = 263, 256
        self.load(0, 2 * cell + 16, LARGE)
        here = {"world": LARGE, "size": size, "cell": cell}
        self.server.ask(f"plot {LARGE};1;1 setowner Olga", "1;1 belongs to Olga now")
        self.server.ask(f"plot {LARGE};1;1 set main andesite,diorite", "on the way")
        self.idle(LARGE, "1;1")
        count = self.furnish("1;1", **here)
        one, two, three = (self.corner(id, cell) for id in ("1;1", "2;1", "1;2"))
        self.ask("save-all flush", "Saved", seconds=30)

        def cut(line, goal, kind):
            """Kills it when the ground of the goal has begun to change."""
            low, high = goal[0] + 6, goal[0] + size - 6
            self.server.ask(f"plot {LARGE};{line}", "is being|are being")
            self.until("the first blocks are there", f"{kind} {low} -60 {goal[1] + 6} stone", LARGE)
            is_done = self.passes(f"{kind} {high} -60 {goal[1] + size - 6} stone", LARGE)
            # Half of it is on the disk, with whatever stands there.
            self.server.say("save-all flush")
            self.server.wait_for("Sav(ing|ed)", 10, len(self.server.lines) - 1)
            self.server.kill()
            self.check(not is_done, f"killed in the middle of {line}")
            self.back(2)

        cut("1;1 copy 2;1", two, "unless block")
        self.idle(LARGE, "2;1")
        self.check(self.is_same(one, two, size, LARGE), "it went on, and the copy is the same")
        self.has_all("copied after a crash", ("1;1", "2;1"), count, **here)
        # What is over is on the disk, so the next kill takes nothing away.
        self.server.ask(f"plot {LARGE};1;1 move 1;2", "is being moved")
        self.is_written("move")
        self.server.kill()
        self.back(2)
        for id in ("1;1", "1;2"):
            self.idle(LARGE, id)
        self.check(self.is_same(three, two, size, LARGE), "killed at the beginning, the plot is moved")
        self.has_all("moved after a crash", ("2;1", "1;2"), count, **here)

        cut("1;2 move 1;1", one, "unless block")
        for id in ("1;1", "1;2"):
            self.idle(LARGE, id)
        self.check(self.is_same(one, two, size, LARGE), "moved back, it is the same")
        self.check(self.block(three[0] + 6, -60, three[1] + 6, "stone", LARGE), "its old ground is as new")
        self.has_all("moved back after a crash", ("1;1", "2;1"), count, **here)

        self.server.ask(f"plot {LARGE};1;2 setowner Olga", "1;2 belongs to Olga now")
        self.idle(LARGE, "1;2")
        self.ask("save-all flush", "Saved", seconds=30)
        cut("1;2 swap 2;1", three, "unless block")
        for id in ("2;1", "1;2"):
            self.idle(LARGE, id)
        self.check(self.is_same(one, three, size, LARGE), "swapped after a crash, it is the same")
        self.check(self.block(two[0] + 6, -60, two[1] + 6, "stone", LARGE), "and the other one is empty")
        self.has_all("swapped after a crash", ("1;1", "1;2"), count, **here)
        # The works are over when the server has saved what they have changed.
        folder, end = self.server.folder / "plugins/soulplots/works", time.time() + SECONDS
        self.ask("save-all flush", "Saved", seconds=30)
        while any(folder.iterdir()) and time.time() < end:
            time.sleep(0.1)
        self.check(not any(folder.iterdir()), f"no files of works are left: {list(folder.iterdir())}")

    def killed_later(self):
        """After a work is over and `save-all flush` has said that all is saved. That it was not is
        rare, so here the files are put back by hand: the beings of the world first,
        then its blocks."""
        self.ready(WORLD)
        self.load(0, 3 * CELL)
        self.server.ask(f"plot {WORLD};1;1 setowner Olga", "1;1 belongs to Olga now")
        self.server.ask(f"plot {WORLD};1;1 set main andesite,diorite", "on the way")
        self.idle(WORLD, "1;1")
        count = self.furnish("1;1")
        self.ask("save-all flush", "Saved", seconds=30)
        world = next(self.server.folder.glob(f"world*/**/{WORLD}"))
        kept = self.server.folder / "before"
        shutil.copytree(world, kept)
        since = self.server.folder / "plugins/soulplots/arrived-since"

        def again():
            """Starts it once more and answers how many lines there were before."""
            self.server.start()
            self.server.wait_for(f"Loaded world {WORLD}", 20)
            self.load(0, 3 * CELL)

        def all_plots(goal):
            return ("1;1", "2;1") if goal == "2;1" else ("1;1", "2;1", goal)

        def crash(goal, folder):
            """Kills it after a copy, and one folder of the world is as it was before."""
            self.server.ask(f"plot {WORLD};1;1 copy {goal}", "is being copied")
            self.idle(WORLD, goal)
            self.has_all("copied", all_plots(goal), count)
            self.ask("save-all flush", "Saved", seconds=30)
            self.check(since.exists(), "it is noted that a plot has got new ground")
            self.server.kill()
            shutil.rmtree(world / folder)
            shutil.copytree(kept / folder, world / folder)
            again()

        crash("2;1", "entities")
        self.check(self.is_same(self.corner("1;1"), self.corner("2;1"), SIZE), "the blocks are there")
        line = self.server.wait_for("beings that came with plot", 20)
        self.check(f"{2 * count} of the {2 * count} beings that came with plot {WORLD};2;1 are missing" in line, f"the console says what is missing: {line}")
        command = re.search(r"/(plot \S+ backup load \d+ missing)", line)[1]
        for _ in range(2):
            self.server.ask(command, "is being brought back")
            self.idle(WORLD, "2;1")
            self.has_all("brought back", ("1;1", "2;1"), count)

        self.server.stop()
        self.check(not since.exists(), "after a proper stop nothing has to be looked at")
        again()
        self.has_all("after another start", ("1;1", "2;1"), count)
        self.check(not any("that came with plot" in line for line in self.server.lines), "and nothing is")

        crash("2;2", "region")
        line = self.server.wait_for("look as if nothing had come there", 20)
        self.check(f"chunks of plot {WORLD};2;2 look" in line, f"the console says that ground is missing: {line}")
        self.server.ask(re.search(r"/(plot \S+ backup load \d+)", line)[1], "plot confirm")
        self.server.ask("plot confirm", "is being brought back")
        self.idle(WORLD, "2;2")
        self.check(self.is_same(self.corner("1;1"), self.corner("2;2"), SIZE), "the ground is back")
        self.has_all("with its beings", all_plots("2;2"), count)

    def killed_landed(self):
        """Right after the copy of plots that went elsewhere is deleted: all of them have to be on the
        disk by then. Then with everything still in memory, because the server saves nothing."""
        self.ready(WORLD)
        self.load(0, 3 * CELL)
        self.server.ask(f"plot {WORLD};1;1 setowner Olga", "1;1 belongs to Olga now")
        self.server.ask(f"plot {WORLD};1;1 set main andesite,diorite", "on the way")
        self.idle(WORLD, "1;1")
        count = self.furnish("1;1")
        for id in ("3;3", "3;2"):
            self.server.ask(f"plot {WORLD};{id} setowner Olga", f"{id} belongs to Olga now")
            self.idle(WORLD, id)
        self.ask("save-all flush", "Saved", seconds=30)
        folder = self.server.folder / "plugins/soulplots/works"

        def deleted(what):
            """Kills it as soon as there is no file of a work any more, so nothing is done again."""
            end = time.time() + 120
            while any(folder.iterdir()) and time.time() < end:
                time.sleep(0.01)
            self.server.kill()
            self.check(time.time() < end, f"{what}: the copy is deleted")
            again()
            self.check(not folder.exists() or not any(folder.iterdir()), f"{what}: no work goes on")

        def again():
            self.server.start()
            self.server.wait_for(f"Loaded world {WORLD}", 20)
            self.load(0, 3 * CELL)

        def goes(line):
            self.server.ask(f"plot {WORLD};{line}", "is being|are being")
            end = time.time() + SECONDS
            while not (folder.exists() and any(folder.iterdir())) and time.time() < end:
                time.sleep(0.01)
            self.check(time.time() < end, f"{line}: a copy is made")

        one, two, three = (self.corner(id) for id in ("1;1", "2;1", "1;2"))
        goes("1;1 copy 2;1")
        deleted("copied")
        self.check(self.is_same(one, two, SIZE), "copied: the blocks are there")
        self.has_all("copied", ("1;1", "2;1"), count)
        goes("2;1 move 1;2")
        deleted("moved")
        self.check(self.is_same(one, three, SIZE), "moved: the blocks are there")
        self.check(self.block(two[0] + 6, 30, two[1] + 6, "stone"), "moved: the old ground is as new")
        self.has_all("moved", ("1;1", "1;2"), count)
        goes("1;2 swap 3;3")
        deleted("swapped")
        self.check(self.is_same(one, self.corner("3;3"), SIZE), "swapped: the blocks are there")
        self.check(self.block(three[0] + 6, 30, three[1] + 6, "stone"), "swapped: the other ground as well")
        self.has_all("swapped", ("1;1", "3;3"), count)

        # Nothing but beings, on ground nobody has changed.
        x, z = self.corner("3;2")
        for by in range(4, 40, 5):
            self.ask(f"summon pig {x + by} {TOP} {z + by} {{NoAI:1b,PersistenceRequired:1b}}", "Summoned")
        self.ask("save-all flush", "Saved", seconds=30)
        there = lambda *ids: [self.count("pig", self.corner(id)) for id in ids]
        for at, line, goal in (("3;2", "copy", "2;1"), ("2;1", "move", "2;2")):
            goes(f"{at} {line} {goal}")
            deleted(f"beings, {line}")
            wanted, end = [8, 0, 8] if line == "move" else [8, 8, 0], time.time() + SECONDS
            while (found := there("3;2", "2;1", "2;2")) != wanted and time.time() < end:
                time.sleep(0.1)
            self.check(found == wanted, f"beings, {line}: {found}")

        self.server.ask("save-off", "saving is now disabled")
        goes("1;1 move 2;1")
        line = self.server.wait_for("lots stay closed, because", 40)
        self.check("(move) on plot 1;1" in line and "/save-all" in line, f"the console says what waits: {line}")
        self.check(self.is_same(two, self.corner("3;3"), SIZE), "its ground is there")
        busy = self.server.ask(f"plot {WORLD};2;1 clear", "2;1")
        self.check("writing it to the disk" in busy or "still running" in busy, f"and the plot is closed: {busy}")
        self.server.kill()
        again()
        for id in ("1;1", "2;1"):
            self.idle(WORLD, id)
        self.check(self.is_same(two, self.corner("3;3"), SIZE), "after a crash it is moved once more")
        self.check(self.block(one[0] + 6, 30, one[1] + 6, "stone"), "and nothing is left where it was")
        self.has_all("moved without saving", ("2;1", "3;3"), count)

    def is_written(self, order):
        """Until a work is on the disk. What an answer says is there within a second."""
        log, end = self.server.folder / "plugins/soulplots/plots.log", time.time() + 10
        while f'"order":"{order}"' not in log.read_text().splitlines()[-1]:
            if time.time() > end:
                self.check(False, f"no work to {order} is written down")
            time.sleep(0.01)

    def back(self, cells=6):
        self.server.start()
        self.server.wait_for(f"Loaded world {LARGE}", 20)
        self.load(0, cells * 263 + 16, LARGE)

    def idle(self, world, id):
        """Until no work runs on a plot. A component nobody can set asks for nothing else."""
        end = time.time() + 120
        while "Work is still running" in self.server.ask(f"plot {world};{id} set floor nonsense", "still running|no blocks|has no owner"):
            if time.time() > end:
                self.check(False, f"plot {id} is worked on for two minutes")
            time.sleep(0.1)


def test_works(new_server, program, report):
    """`new_server` starts one with this name and these files."""

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    failed = []

    def one(name, act):
        try:
            server = new_server(name, FILES)
            act(Works(server, program, check))
            if server.process.poll() is None:
                server.stop()
        except (SystemExit, Exception) as end:
            failed.append(f"{name}: {end}")

    trials = {"works": Works.players, "crash": Works.killed, "crash-moves": Works.killed_going, "crash-later": Works.killed_later, "crash-landed": Works.killed_landed}
    threads = [threading.Thread(target=one, args=trial) for trial in trials.items()]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if failed:
        raise ValueError("; ".join(failed))
