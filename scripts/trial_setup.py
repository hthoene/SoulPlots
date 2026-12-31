"""Setting up areas on a server that has none: a world of its own and areas inside of another world,
how they come back after a stop and a crash, and the menus for blocks and music. Part of
`server.py test`. The WASM build has everything but roads in a landscape."""

from trial_players import Player
from trial_works import Works

NOTE = "# What the admin has written stays.\n"
FILES = {
    "config.toml": 'op-permissions = true\n[messages]\nrepeat-after-ms = 0\nprefix = ""\n',
    "worlds.toml": NOTE,
}
WORLD, OWN = "overworld", "fields"
# Four plots of 10 blocks, with 4 of road, beside each other, the first at the first corner. The
# flat world ends at -61.
LOW, HIGH, DEEP = 493, 548, 13
PLOT = 495
GROUND, FLAT = 62, -61
NATIVE = "Roads and plots in a landscape need the native package of SoulPlots."


class Setup(Works):
    def run(self, wasm):
        # Grass that dies below a block would look like a change.
        self.ask("gamerule random_tick_speed 0", "random_tick_speed", WORLD)
        self.surrounded()
        self.load(0, 40, WORLD)
        olga = self.joins()
        if wasm:
            self.types(olga, "setup", "question 1 of 19")
            self.types(olga, "setup augmented", NATIVE)
            self.types(olga, f"area create {OWN} type=augmented", NATIVE)
        self.own_world(olga, wasm)
        self.inside(olga)
        self.menus(olga)
        self.untouched_ground(olga)
        self.refused(olga)
        self.again(olga)
        olga.leave()
        self.ask("save-all flush", "Saved", WORLD)
        self.server.stop()
        self.back()
        self.after()
        self.crash()

    def surrounded(self):
        """Loads the area and what is around it."""
        self.ask(f"forceload add {LOW - 32} -32 {HIGH + 32} 47", "force loaded|No chunks", WORLD)
        for x in range(LOW - 32, HIGH + 33, 16):
            self.until("it is loaded", f"if loaded {x} 0 47", WORLD)

    def joins(self):
        olga = Player(self.program, self.server, "Olga")
        self.server.ask("op Olga", "operator")
        self.server.say("gamemode creative Olga")
        return olga

    def back(self):
        self.server.start()
        self.server.wait_for(f"Loaded world {OWN}", 20)
        self.load(0, 40, OWN)
        self.surrounded()

    # A world of its own

    def own_world(self, olga, wasm):
        self.types(olga, "setup", "question 1 of 19")
        self.types(olga, "setup normal", "question 2 of 19")
        self.types(olga, "setup 30", "question 3 of 19")
        self.types(olga, "setup back", "As it is now: 30")
        self.types(olga, "setup defaults", "question 19 of 19")
        if wasm:
            # Nobody can wait for the world in the sandbox, so there is something to click instead.
            start = len(self.server.lines)
            took = self.types(olga, f"setup {OWN}", f"The area {OWN} is there")
            self.server.wait_for(f"Loaded world {OWN}", 20, start)
            self.types(olga, f"area tp {OWN}", f"You are in the area {OWN}")
        else:
            took = self.types(olga, f"setup {OWN}", f"The area {OWN} is there", "your new world of plots")
        self.check(self.passes("if entity @a[name=Olga,distance=0..]", OWN), f"Olga is in the new world after {took:.2f} s")
        self.load(0, 40, OWN)
        column = {-64: "bedrock", 0: "stone", GROUND: "grass_block", GROUND + 1: "air"}
        self.check(all(self.block(4, y, 4, kind, OWN) for y, kind in column.items()), "it has the ground of plots")
        self.check(self.block(4 + 30, GROUND + 1, 10, "stone_slab", OWN), "the wall stands behind 30 blocks")
        self.go(olga, 10, GROUND + 1, 10, OWN)
        self.types(olga, "claim", "1;1 is yours now")
        self.until("the wall is that of a claimed plot", f"if block 3 {GROUND + 1} 10 sandstone_slab", OWN)
        self.ask(f"setblock 12 {GROUND + 1} 12 gold_block", "Changed", OWN)

    # Areas inside of a world

    def corners(self, olga, name, one, two, *wanted):
        """Lays an area from one place to another."""
        self.types(olga, f"area create world:{name}", "needs two corners")
        self.go(olga, *one, WORLD)
        self.types(olga, "area create pos1", f"The first corner is at {one[0]}, {one[2]}")
        self.go(olga, *two, WORLD)
        self.types(olga, "area create pos2", *wanted)

    def inside(self, olga):
        for x, y in ((LOW - 1, 100), (HIGH + 1, 100), (LOW, 100), (HIGH, 100), (LOW - 1, FLAT), (HIGH + 1, FLAT)):
            self.ask(f"setblock {x} {y} 5 gold_block", "Changed", WORLD)
        for x in (LOW - 2, LOW + 2):
            self.ask(f"summon armor_stand {x} {FLAT + 1} 5 {{NoGravity:1b}}", "Summoned", WORLD)
        corners = (PLOT, FLAT + 1, 3), (HIGH - 3, FLAT + 1, 2)
        self.corners(olga, "town size=10 gap=4", *corners, "Lay the area world:town with 4 plots")
        took = self.types(olga, "confirm", "area world:town is there", "ground of the area world:town is done")
        self.check(True, f"its ground took {took:.2f} s")
        self.surroundings()
        column = {-64: "bedrock", 0: "stone", GROUND: "grass_block", GROUND + 1: "air", 100: "air"}
        for x in (PLOT, HIGH - 5):
            self.check(all(self.block(x, y, 5, kind, WORLD) for y, kind in column.items()), f"a plot is at {x}")
        self.check(self.block(LOW, GROUND, 5, "quartz_block", WORLD), "the road goes to the edge")
        self.check(self.passes(f"unless entity @e[type=armor_stand,x={LOW},y=-64,z=0,dx=55,dy=300,dz=13]", WORLD), "beings gave way")
        self.check(self.passes(f"if entity @e[type=armor_stand,x={LOW - 2},y=-64,z=5,dx=1,dy=300,dz=0]", WORLD), "those outside did not")
        self.go(olga, PLOT + 3, GROUND + 1, 5, WORLD)
        self.types(olga, "claim", "1;1 is yours now", "You are at plot")

    def surroundings(self):
        """Not a block outside is another one, up to the sky."""
        for x in (LOW - 1, HIGH + 1):
            for y in (FLAT, 100):
                self.check(self.block(x, y, 5, "gold_block", WORLD), f"the block at {x} {y} beside it is there")
        far = -200
        self.ask(f"forceload add {far - 2} {far} {HIGH - LOW + far + 2} {far}", "force loaded|No chunks", WORLD)
        self.until("other ground is there", f"if loaded {HIGH - LOW + far + 2} 0 {far}", WORLD)
        for what, box, other in (
            ("north", (LOW - 2, -64, -1, HIGH + 2, 100, -1), (far - 2, -64, far)),
            ("south", (LOW - 2, -64, DEEP + 1, HIGH + 2, 100, DEEP + 1), (far - 2, -64, far)),
            ("west", (LOW - 1, -64, 6, LOW - 1, 100, DEEP), (far, -64, far)),
            ("east", (HIGH + 1, -64, 6, HIGH + 1, 100, DEEP), (far, -64, far)),
        ):
            if what in ("west", "east"):
                # Along z there is ground as untouched beside the area.
                other = (LOW - 20, -64, 6)
            same = f"if blocks {' '.join(map(str, box))} {' '.join(map(str, other))} all"
            self.check(self.passes(same, WORLD), f"nothing has changed in the {what}")

    def menus(self, olga):
        # Claiming has brought Olga to the road.
        self.go(olga, PLOT + 3, GROUND + 1, 5, WORLD)
        self.picks(olga, "components", "New blocks for wall of plot", "has its new blocks")
        self.check(self.block(PLOT - 1, GROUND, 5, "oak_planks", WORLD), "the wall is the one chosen")
        self.picks(olga, "music", "Flag music is music_disc_")
        self.types(olga, "music none", "Flag music does not say anything")

    def picks(self, olga, menu, *wanted):
        """Opens a menu and clicks on its first item."""
        start = len(olga.heard)
        olga.do(f"/plot {menu}")
        olga.wait_for("screen", start)
        olga.do("pick 0")
        for text in wanted:
            told = lambda: [l for l in olga.heard[start:] if l.startswith("chat ") and text in l]
            with olga.news:
                is_there = olga.news.wait_for(told, 10)
            self.check(bool(is_there), f"/plot {menu}, a click: {told()}")

    def untouched_ground(self, olga):
        self.ask(f"setblock 10 {FLAT + 1} 10 gold_block", "Changed", WORLD)
        self.corners(olga, "wild size=8 gap=0 terrain=all restore=false", (2, FLAT + 1, 2), (20, FLAT + 1, 20), "The ground stays as it is")
        self.types(olga, "confirm", "area world:wild is there")
        self.types(olga, "claim", "3;3 is yours now", "You are at plot")
        self.go(olga, 20, FLAT + 1, 20, WORLD)
        self.types(olga, "clear", "ground of this area is not put back")
        self.types(olga, "delete", "3;3 is given up")
        self.go(olga, 10, FLAT + 2, 10, WORLD)
        self.types(olga, "claim", "2;2 is yours now")
        self.check(self.block(10, FLAT + 1, 10, "gold_block", WORLD), "what stood there stands")
        same = "if blocks 0 -64 0 23 -61 23 24 -64 24 all"
        self.check(self.passes(same, WORLD), "no wall and no road")

    def refused(self, olga):
        corners = (LOW - 5, FLAT + 1, 3), (LOW + 5, GROUND + 1, 3)
        self.corners(olga, "other size=5 gap=0", *corners, "plots of the area world:town in this place")
        self.types(olga, "area create world:town", "There is an area world:town already")
        self.types(olga, "area create nowhere:a", "No world nowhere is loaded")
        self.types(olga, f"area create {OWN}", f"There is a world {OWN} already|There is an area {OWN} already")
        (self.server.folder / "old").mkdir()
        self.types(olga, "area create old", "folder of a world old is there already")
        text = (next(self.server.folder.glob("plugins/**/worlds.toml"))).read_text()
        self.check(NOTE in text and "world:other" not in text and "nowhere" not in text and "old]" not in text, "worlds.toml keeps its comment and has no more")

    def again(self, olga):
        self.go(olga, PLOT + 3, GROUND + 1, 5, WORLD)
        self.ask(f"setblock {PLOT + 1} {GROUND + 4} 3 gold_block", "Changed", WORLD)
        self.types(olga, "area regen", "also on the 1 plots with an owner")
        self.types(olga, "confirm", "is being made", "ground of the area world:town is done")
        self.check(self.block(PLOT + 1, GROUND + 4, 3, "air", WORLD), "what was built is gone")
        self.check(self.block(PLOT - 1, GROUND + 1, 5, "sandstone_slab", WORLD), "the plot still has an owner")
        self.surroundings()
        self.types(olga, "area info world:town", "Kind: partial, ground: none", "Claimed: 1, that is 25%")
        self.ask(f"setblock {PLOT + 1} {GROUND + 4} 3 diamond_block", "Changed", WORLD)

    # After a start

    def after(self):
        self.server.ask("plot area list", "Areas: 3")
        self.server.ask("plot world:town;1;1 info owner", "Owner: Olga")
        self.server.ask("plot world:wild;2;2 info owner", "Owner: Olga")
        self.check(self.block(PLOT + 1, GROUND + 4, 3, "diamond_block", WORLD), "what was built on a plot is back")
        self.check(self.block(LOW, GROUND, 5, "quartz_block", WORLD), "so is the ground")
        olga = self.joins()
        self.server.ask(f"plot {OWN};1;1 info owner", "Owner: Olga")
        self.check(self.block(12, GROUND + 1, 12, "gold_block", OWN), "and the world of its own")
        self.types(olga, f"area tp {OWN}", f"You are in the area {OWN}")
        self.types(olga, "area tp world:town", "You are in the area world:town")
        self.go(olga, PLOT + 17, GROUND + 1, 5, WORLD)
        self.types(olga, "claim", "2;1 is yours now")
        olga.leave()

    def crash(self):
        olga = self.joins()
        self.go(olga, PLOT + 3, GROUND + 1, 5, WORLD)
        self.ask("save-all flush", "Saved", WORLD)
        self.types(olga, "area regen", "also on the 2 plots with an owner")
        self.types(olga, "confirm", "is being made")
        olga.leave()
        self.server.kill()
        self.back()
        self.until("after a crash the ground is made to its end", f"if block {PLOT + 1} {GROUND + 4} 3 air", WORLD)
        self.until("up to its last plot", f"if block {HIGH - 5} {GROUND} 5 grass_block", WORLD)
        self.surroundings()


def test_setup(new_server, program, report, wasm):
    """`new_server` starts one with these files."""

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    server = new_server(FILES)
    Setup(server, program, check).run(wasm)
    server.stop()
