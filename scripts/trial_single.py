"""One plot from a selection in an ordinary world, and how the ground it had before comes back: after
clearing, giving up, a stop and a crash. Part of `server.py test`.

The selection comes from crates/soulplots/examples/neighbour.rs, as SoulEdit would answer it, or from
SoulEdit itself if it is there."""

import time

from trial_setup import FILES, FLAT, WORLD, Setup

# A box that ends in the middle of chunks, with something built on it, and a copy of it further on.
LOW, HIGH = (101, 5), (120, 18)
COPY = (201, 5)
HEIGHTS = (-64, -40)
NAME = "world:shop"


class Single(Setup):
    has_editor = False

    def select(self, olga, one, two):
        if not self.has_editor:
            self.server.ask(f"neighbour select cuboid minecraft:overworld {one} {two}", "selects")
            return
        for command, at in (("//pos1", one), ("//pos2", two)):
            start = len(olga.heard)
            olga.do(f"{command} {at}")
            # Right after joining, SoulEdit may still be reading what it keeps of the player.
            is_loading = lambda: any("still being loaded" in line for line in olga.told(start))
            for _ in range(50):
                with olga.news:
                    olga.news.wait_for(lambda: olga.told(start), 20)
                if not is_loading():
                    break
                time.sleep(0.1)
                start = len(olga.heard)
                olga.do(f"{command} {at}")
            told = lambda: any(at.replace(",", ", ") in line for line in olga.told(start))
            with olga.news:
                self.check(olga.news.wait_for(told, 20), f"{command} {at}: {olga.told(start)}")

    def run(self):
        self.ask("gamerule random_tick_speed 0", "random_tick_speed", WORLD)
        self.near()
        self.furnish()
        olga = self.joins()
        self.makes(olga)
        self.gives_back(olga)
        self.built()
        olga.leave()
        self.ask("save-all flush", "Saved", WORLD)
        self.server.stop()
        self.back()
        self.after()
        self.crash()
        self.lost()

    def near(self):
        self.ask(f"forceload add {LOW[0] - 16} -16 {COPY[0] + 40} 40", "force loaded|No chunks", WORLD)
        for x in range(LOW[0] - 16, COPY[0] + 41, 16):
            self.until("it is loaded", f"if loaded {x} 0 40", WORLD)

    def back(self):
        self.server.start()
        self.near()

    def comes(self):
        olga = self.joins()
        self.go(olga, LOW[0] + 5, FLAT + 1, 10, WORLD)
        return olga

    def furnish(self):
        x, y, z = LOW[0], FLAT + 1, LOW[1]
        for block, at in (
            ("oak_planks", f"{x} {y} {z} {x + 4} {y + 3} {z}"),
            ("water", f"{x + 8} {y - 1} {z + 4} {x + 9} {y - 1} {z + 5}"),
        ):
            self.ask(f"fill {at} {block}", "filled", WORLD)
        self.ask(f'setblock {x + 2} {y} {z + 2} chest{{Items:[{{Slot:0b,id:"diamond",count:7}}]}}', "Changed", WORLD)
        self.ask(f"summon armor_stand {x + 12} {y} {z + 8} {{NoGravity:1b}}", "Summoned", WORLD)
        for at in (x - 1, HIGH[0] + 1):
            self.ask(f"setblock {at} {y} 10 gold_block", "Changed", WORLD)
        box = f"{x} {HEIGHTS[0]} {z} {HIGH[0]} {HEIGHTS[1]} {HIGH[1]}"
        self.ask(f"clone {box} {COPY[0]} {HEIGHTS[0]} {COPY[1]}", "cloned", WORLD)

    def original(self, when):
        """All of it is as it was before it became a plot, and nothing has changed beside it."""
        box = f"{LOW[0]} {HEIGHTS[0]} {LOW[1]} {HIGH[0]} {HEIGHTS[1]} {HIGH[1]}"
        self.until(f"{when} the ground is the one from before", f"if blocks {box} {COPY[0]} {HEIGHTS[0]} {COPY[1]} all", WORLD)
        size = f"x={LOW[0]},y=-64,z={LOW[1]},dx={HIGH[0] - LOW[0]},dy=300,dz={HIGH[1] - LOW[1]}"
        self.until(f"{when} its armor stand is there once", f"if entity @e[type=armor_stand,limit=2,{size}]", WORLD)
        found = self.server.ask(f"execute in minecraft:{WORLD} if entity @e[type=!player,{size}]", r"Test (passed|failed)")
        self.check(found.rstrip().endswith("1"), f"{when} no other being is there: {found}")
        for x in (LOW[0] - 1, HIGH[0] + 1):
            self.check(self.block(x, FLAT + 1, 10, "gold_block", WORLD), f"{when} the block at {x} beside it stands")

    def built(self):
        """Somebody changes nearly everything, and the armor stand goes."""
        x, z = LOW
        self.ask(f"fill {x} {FLAT - 1} {z} {x + 15} {FLAT + 5} {HIGH[1]} glass", "filled", WORLD)
        self.ask("kill @e[type=armor_stand]", "Killed", WORLD)
        self.ask("kill @e[type=item]", "Killed|No entity", WORLD)

    def makes(self, olga):
        self.types(olga, "area single shop", "Nothing is selected.")
        far = f"{LOW[0]},{FLAT + 9},{LOW[1]}"
        self.select(olga, far, f"5000,{FLAT},{HIGH[1]}")
        self.types(olga, "area single shop", "A single plot has at most 1000 along each side")
        self.select(olga, far, f"{HIGH[0]},{FLAT},{HIGH[1]}")
        took = self.types(olga, "area single shop", f"The plot {NAME} is there", f"ground of the plot {NAME} is written down")
        self.check(True, f"writing its ground down took {took:.2f} s")
        self.original("as a plot")
        self.go(olga, LOW[0] + 5, FLAT + 1, 10, WORLD)
        self.types(olga, "area info", "Kind: single. The ground it had before is kept", "Size: 20 x 14, height of the floor: -61")
        self.types(olga, "claim", "1;1 is yours now")
        # The sign and the wall of a claimed plot belong to a road, and there is none.
        self.original("once claimed")

    def gives_back(self, olga):
        self.go(olga, LOW[0] + 5, FLAT + 1, 10, WORLD)
        self.built()
        took = self.types(olga, "clear", "The plot is cleared")
        self.original(f"cleared in {took:.2f} s")

    def after(self):
        self.server.ask(f"plot {NAME};1;1 info owner", "Owner: Olga")
        self.check(self.block(LOW[0], FLAT + 5, LOW[1], "glass", WORLD), "what was built is there after a stop")
        olga = self.comes()
        self.types(olga, "delete", "1;1 is given up", "free for somebody else")
        self.original("given up after a stop")
        self.go(olga, LOW[0] + 5, FLAT + 1, 10, WORLD)
        self.types(olga, "claim", "1;1 is yours now")
        olga.leave()

    def crash(self):
        self.built()
        self.ask("save-all flush", "Saved", WORLD)
        olga = self.comes()
        # What was answered is on the disk within a second, and a crash before that forgets it.
        file = next(self.server.folder.glob("plugins/**/plots.log"))
        noted = lambda: file.read_text().count('"order":"clear"')
        before, end = noted(), time.monotonic() + 20
        self.types(olga, "clear", "1;1 is being cleared")
        while noted() == before and time.monotonic() < end:
            time.sleep(0.01)
        self.server.kill()
        self.check(noted() > before, "the order is on the disk")
        olga.leave()
        self.back()
        self.original("cleared over a crash")
        self.server.stop()

    def lost(self):
        """Without the file nothing is cleared, until an admin takes the ground as it is."""
        file = next(self.server.folder.glob("plugins/**/originals/*.ground"))
        file.unlink()
        self.back()
        self.server.wait_for("ground this plot had before is not known", 20)
        olga = self.comes()
        for line in ("clear", "delete", "area regen"):
            self.types(olga, line, "is not written down yet")
        self.types(olga, f"import agree {NAME}", "as it is now is being written down", "is written down")
        self.check(file.exists(), "the file is there again")
        self.built()
        self.types(olga, "clear", "The plot is cleared")
        self.original("cleared with the new file")
        olga.leave()


def test_single(new_server, program, report, has_editor):
    """`new_server` starts one with these files, and with SoulEdit or the example `neighbour` beside it."""

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    server = new_server(FILES)
    trial = Single(server, program, check)
    trial.has_editor = has_editor
    trial.run()
    server.stop()
