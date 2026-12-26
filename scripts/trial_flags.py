"""What flags and rules do to blocks, beings, nature and machines, on a real server. Part of
`server.py test`. The area is that of crates/soulplots/src/trial.rs. The numbers are those of
docs/known-tricks.md; what a test of the core answers as well as a server is only there.
"""

import time

Y = -60
# Plots of 20 blocks from here on: Olga's, Greg's, and Olga's merged with the one east of it.
OLGA, GREG, MERGED = (4, 4), (4, -23), (4, 31)
OTHER = "This is somebody else's plot."
MAY_NOT = OTHER + " You would need the permission soulplots.admin.{}.other."


class Flags:
    def __init__(self, trial):
        self.trial, self.server, self.check = trial, trial.server, trial.check
        self.passes = trial.passes
        self.met = 0

    def run(self):
        anna, olga, greg = self.players = [self.trial.join(name) for name in ("Anna", "Olga", "Greg")]
        self.anna, self.olga, self.greg = self.players
        self.server.ask("op Anna", "operator")
        anna.go(300, 300)
        greg.go(302, 300)
        self.machines()
        self.growing()
        self.breaking()
        self.beings()
        self.caps()
        self.using()
        self.explosions()
        self.portals()
        self.beacons()
        for player in self.players:
            player.leave()

    def set(self, plot, flag, value):
        anna, start = self.anna, len(self.anna.heard)
        anna.do(f"/plot {plot} flag set {flag} {value}")
        # It also reads what the console does.
        anna.wait_for("chat Flag", start)
        told = [l for l in anna.heard[start:] if l.startswith("chat Flag")]
        self.check(told == [f"chat Flag {flag} is {value} on plot {plot} now."], f"{flag} {value} on {plot}: {told}")

    def say(self, *commands):
        for command in commands:
            self.server.say(command)

    def until(self, condition, seconds=5):
        """Whether it becomes true soon."""
        end = time.monotonic() + seconds
        while not self.passes(condition):
            if time.monotonic() > end:
                return False
            time.sleep(0.1)
        return True

    def on(self, plots, x, z, *blocks):
        """Puts blocks up at the same place of several plots: (dx, dy, dz, block)."""
        for ox, oz in plots:
            for dx, dy, dz, block in blocks:
                self.say(f"setblock {ox + x + dx} {Y + dy} {oz + z + dz} {block}")

    def differ(self, what, x, z, block, y=Y):
        """The flag, set on Olga's plot only, keeps this block from coming there."""
        there = f"if block {MERGED[0] + x} {y} {MERGED[1] + z} {block}"
        self.check(self.until(there), f"without the flag: {what}")
        self.check(not self.passes(f"if block {OLGA[0] + x} {y} {OLGA[1] + z} {block}"), f"with it not: {what}")

    def machines(self):
        plots = (OLGA, MERGED)
        self.set("1;1", "redstone", "false")
        self.on(plots, 2, 2, (0, 0, 0, "redstone_wire"), (1, 0, 0, "redstone_block"))
        self.on(plots, 2, 4, (0, 0, 0, "piston[facing=east]"), (1, 0, 0, "gold_block"), (-1, 0, 0, "redstone_block"))
        self.differ("wire carries power", 2, 2, "redstone_wire[power=15]")
        self.differ("a piston pushes", 4, 4, "gold_block")
        self.set("1;1", "redstone", "true")
        self.set("1;1", "disable-physics", "true")
        self.on(plots, 2, 7, (0, 0, 0, "stone"), (0, 1, 0, "rail"))
        self.on(plots, 5, 7, (0, 0, 0, "stone"), (0, 1, 0, "torch"))
        for x in (2, 5):
            self.on(plots, x, 7, (0, 0, 0, "air"))
        self.differ("a rail falls off", 2, 7, "air", Y + 1)
        self.differ("a torch falls off", 5, 7, "air", Y + 1)
        self.set("1;1", "disable-physics", "false")

        # 1: pushing onto the wall is tried in trial_players.py, pulling in the tricks.
        # 5, 6, 23: a dispenser at the edge, and water that is the road.
        items = 'dispenser[facing=east]{Items:[{Slot:0b,id:"water_bucket",count:1}]}'
        egg = 'dispenser[facing=up]{Items:[{Slot:0b,id:"pig_spawn_egg",count:1}]}'
        self.say(f"setblock 23 {Y} 20 {items}", f"setblock 20 {Y} 47 {items}", f"setblock 12 {Y} 20 {egg}")
        self.say(f"setblock 22 {Y} 20 redstone_block", f"setblock 19 {Y} 47 redstone_block")
        self.say(f"setblock 11 {Y} 20 redstone_block", f"setblock 27 {Y} 8 water")
        self.check(self.until(f"if block 21 {Y} 47 water"), "a dispenser pours water inside")
        self.check(self.passes(f"if block 24 {Y} 20 air"), "but none onto the wall")
        self.check(not self.passes("if entity @e[type=pig]"), "and brings no pig")
        self.check(self.passes(f"if block 26 {Y} 8 air") and self.passes(f"if block 28 {Y} 8 air"), "water on the road stands still")
        self.say("fill 4 -60 4 24 -58 23 air", "fill 4 -60 31 50 -58 50 air", f"setblock 27 {Y} 8 air")

    def growing(self):
        """8: trees and bone meal at the eastern edge of Olga's plot, whose last block is at 23."""
        olga = self.olga
        olga.go(20, 8)
        olga.holds("bone_meal 64")
        # As many blocks further along the same edge, where nothing grows.
        is_clean = f"if blocks 24 {Y - 1} 3 30 {Y + 14} 9 24 {Y - 1} 15 all"
        for block, at in (("grass_block", -1), ("moss_block", -1), ("oak_sapling[stage=1]", 0)):
            self.say(f"fill 4 {Y - 1} 4 23 {Y - 1} 14 grass_block", f"fill 4 {Y} 4 23 {Y + 14} 14 air")
            if at < 0:
                self.say(f"setblock 23 {Y - 1} 8 {block}")
                grown = f"unless blocks 17 {Y} 4 23 {Y + 1} 13 17 {Y + 20} 4 all"
            else:
                self.say(f"setblock 23 {Y} 8 {block}")
                grown = f"if block 23 {Y} 8 oak_log"
            for _ in range(20):
                olga.do(f"click main 3 {at} 0")
                if self.passes(grown):
                    break
            self.check(self.until(grown), f"bone meal on {block} at the edge lets something grow")
            self.check(self.passes(is_clean), "and nothing on wall, road and beyond")
        # By itself, and from a dispenser.
        meal = 'dispenser[facing=east]{Items:[{Slot:0b,id:"bone_meal",count:4}]}'
        self.say(f"fill 4 {Y} 4 23 {Y + 14} 14 air", f"setblock 23 {Y} 8 oak_sapling[stage=1]", "gamerule random_tick_speed 300")
        self.check(self.until(f"if block 23 {Y} 8 oak_log", 60), "a tree grows at the edge by itself")
        self.say("gamerule random_tick_speed 3")
        self.check(self.passes(is_clean), "and not over it")
        self.say(f"fill 4 {Y} 4 23 {Y + 14} 14 air", f"setblock 22 {Y - 1} 8 {meal}", f"setblock 22 {Y} 8 redstone_block")
        self.check(self.until(f"unless block 22 {Y - 1} 8 " + meal.replace("[facing=east]", "")), "a dispenser uses its bone meal")
        self.check(self.passes(is_clean), "and nothing grows over the edge")
        self.say(f"fill 4 {Y} 4 23 {Y + 14} 14 air", f"fill 4 {Y - 1} 4 23 {Y - 1} 14 grass_block")

    def breaking(self):
        """Olga breaks grass with her hand in survival."""
        olga = self.olga
        self.say("gamemode survival Olga", "gamerule show_death_messages false", "kill @e[type=item]")
        olga.holds("air")
        for flag, value in (("instabreak", "true"), ("tile-drop", "false")):
            self.set("1;1", flag, value)
        olga.go(OLGA[0] + 5, OLGA[1] + 5)
        olga.do("break 1 -1 0")
        olga.do("break 2 -1 0")
        is_gone = [self.passes(f"if block {OLGA[0] + 5 + x} {Y - 1} {OLGA[1] + 5} air") for x in (1, 2)]
        self.check(is_gone == [True, True], f"blocks break at once: {is_gone}")
        self.check(not self.passes("if entity @e[type=item,x=4,y=-64,z=4,dx=20,dy=20,dz=20]"), "and drop nothing")
        self.set("1;2", "instabreak", "true")
        olga.go(MERGED[0] + 5, MERGED[1] + 5)
        # The first one can come before the server has taken in where she is.
        for x in (1, 2, 1):
            olga.do(f"break {x} -1 0")
            if self.until("if entity @e[type=item]"):
                break
        self.check(self.passes("if entity @e[type=item]"), "without tile-drop false they do")
        self.set("1;2", "instabreak", "false")
        olga.do("break 1 -1 1")
        self.check(not self.passes(f"if block {MERGED[0] + 6} {Y - 1} {MERGED[1] + 6} air"), "without instabreak it takes a while")

    def beings(self):
        olga, greg = self.olga, self.greg
        health = lambda name, full: self.passes(f"{'if' if full else 'unless'} entity @a[name={name},nbt={{Health:20f}}]")
        self.say("gamemode survival Olga")
        self.set("1;1", "invincible", "true")
        self.set("1;1", "keep-inventory", "true")
        plots = ((OLGA, True), (MERGED, False))
        # Before she dies: whoever comes back is not hurt for a while.
        for where, is_safe in plots:
            olga.go(where[0] + 8, where[1] + 8)
            self.say("damage Olga 3 minecraft:generic")
            self.check(health("Olga", is_safe), f"Olga is {'not ' if is_safe else ''}hurt")
        for where, is_safe in plots:
            olga.go(where[0] + 8, where[1] + 8)
            olga.holds("stone")
            # Nothing keeps this from her, or nobody would get out of the void.
            self.say("kill Olga")
            olga.wait_for("health 0", 0)
            olga.do("respawn")
            time.sleep(0.5)
            self.check(self.passes("if items entity Olga hotbar.0 stone") == is_safe, f"Olga {'keeps' if is_safe else 'loses'} her things")
            olga.heard.clear()
        # Who quits while dead loses them as well, whatever held at an earlier death.
        self.say("kill @e[type=item]")
        olga.go(MERGED[0] + 8, MERGED[1] + 8)
        olga.holds("stone")
        self.say("kill Olga")
        olga.wait_for("health 0", 0)
        olga.leave()
        olga = self.olga = self.players[1] = self.trial.join("Olga")
        olga.do("respawn")
        time.sleep(0.5)
        self.check(not self.passes("if items entity Olga hotbar.0 stone"), "Olga loses her things if she quits while dead")
        self.check(self.passes(f"if entity @e[type=item,x={MERGED[0]},y={Y},z={MERGED[1]},dx=20,dy=20,dz=20]"), "and they lie there")
        self.say("gamemode creative Olga", "kill @e[type=item]")

        # What strangers may do to beings is asked by kind.
        self.say("gamemode survival Greg")
        greg.go(OLGA[0] + 8, OLGA[1] + 8)
        for kind, flag, item in (
            ("creeper", "hostile-interact", "name_tag[custom_name='X']"),
            ("cow", "animal-interact", "name_tag[custom_name='X']"),
            ("cushion", "misc-interact", "air"),
        ):
            greg.holds(item)
            being = self.meet(greg, kind)
            told = self.told(greg, f"touch main {being}")
            self.check(told == [MAY_NOT.format("interact")], f"Greg may not use a {kind}: {told}")
            self.set("1;1", flag, "true")
            told = self.told(greg, f"touch main {being}")
            self.check(told == [], f"with {flag} Greg may: {told}")
            self.say(f"ride Greg dismount", f"kill @e[type={kind}]")
            greg.go(OLGA[0] + 8, OLGA[1] + 8)
        being = self.meet(greg, "interaction")
        told = self.told(greg, f"hit {being}")
        was_hit = lambda: self.passes("if data entity @e[type=interaction,limit=1] attack")
        self.check(told == [MAY_NOT.format("pve")] and not was_hit(), f"nor hit what waits for it: {told}")
        self.set("1;1", "pve", "true")
        self.check(self.told(greg, f"hit {being}") == [] and was_hit(), "with pve Greg may")
        self.set("1;1", "pve", "false")
        self.say("kill @e[type=interaction]")

        # A thrown ball costs nothing where it may not fly.
        greg.do("look 180 -45")
        for where, wanted in ((OLGA, [MAY_NOT.format("projectile")]), (GREG, [])):
            greg.go(where[0] + 8, where[1] + 8)
            greg.holds("snowball 2")
            told = greg.do("use main")
            is_left = self.passes("if items entity Greg hotbar.0 snowball[count=2]")
            self.check(told == wanted and is_left == bool(wanted), f"Greg throws a ball: {told}")

    def told(self, player, line):
        """What a player reads, or nothing within a second."""
        start = len(player.heard)
        player.do(line)
        end = time.monotonic() + 1
        while time.monotonic() < end:
            told = [l[5:] for l in player.heard[start:] if l.startswith("chat ") and "chat.type.admin" not in l]
            if told:
                return told
            time.sleep(0.05)
        return []

    def meet(self, player, kind):
        """Puts a being two blocks beside a player on Olga's plot; its number for the player."""
        self.met += 1
        start = len(player.heard)
        self.say(f"summon {kind} {OLGA[0] + 10} {Y} {OLGA[1] + 8} {{NoAI:1b,UUID:[I;0,0,0,{self.met}]}}")
        end = time.monotonic() + 10
        while time.monotonic() < end:
            for line in player.heard[start:]:
                if line.startswith("being") and int(line.split()[2], 16) == self.met:
                    time.sleep(0.2)
                    return line.split()[1]
            time.sleep(0.05)
        raise ValueError(f"no {kind} came")

    def caps(self):
        """15: a merged plot counts as one, with the road between."""
        olga = self.olga
        self.say("gamerule spawn_mobs false", *(f"kill @e[type={kind}]" for kind in ("pig", "cow", "slime")))
        self.set("1;2", "misc-cap", "2")
        self.set("1;2", "animal-cap", "1")
        olga.do("look 0 90")
        for x, wanted in ((8, 1), (27, 2), (40, 2)):
            olga.go(x, 40)
            olga.holds("armor_stand")
            told = olga.do("click main 2 -1 0")
            count = self.count("armor_stand")
            is_full = ["The plot has no room for more of these. Its limit is the flag misc-cap."]
            self.check(count == wanted and told == (is_full if x == 40 else []), f"stand at {x}: {count}, {told}")
        self.say(f"summon cow 10 {Y} 45", f"summon cow 27 {Y} 45", f"summon zombie 27 {Y} 45")
        is_there, cows = self.until("if entity @e[type=zombie]"), self.count("cow")
        self.check(is_there and cows == 1, f"one animal and no more: {cows}, and a zombie: {is_there}")
        # Whoever dies makes room.
        self.say("kill @e[type=cow]")
        time.sleep(1.5)
        self.say(f"summon cow 40 {Y} 45")
        self.check(self.until("if entity @e[type=cow]"), "after its death there is room for another")
        self.say("kill @e[type=cow]", "kill @e[type=zombie]", "kill @e[type=armor_stand]")

        # Mobs at the edge of an open plot stay in it. They plan no way out, but others can push them over
        # the edge, so these do not push each other.
        self.say("team add ours", "team modify ours collisionRule never")
        for number in range(16):
            self.say(f"summon {'pig' if number % 2 else 'cow'} {20 - number % 4 * 4} {Y} {6 + number // 4 * 4} {{Tags:[ours]}}")
        self.say(*(f"summon slime 20 {Y} {z} {{Size:1,Tags:[ours]}}" for z in (12, 16)))
        self.say("team join ours @e[tag=ours]")
        self.server.ask("tick sprint 40s", "(?i)sprint")
        self.server.wait_for("(?i)sprint (completed|finished)|completed", 60, len(self.server.lines) - 1)
        # Others can have walked here from far away.
        ours, inside = "tag=ours", "tag=ours,x=4,y=-64,z=4,dx=19,dy=60,dz=19"
        out = {kind: self.count(kind, ours) - self.count(kind, inside) for kind in ("pig", "cow", "slime")}
        self.check(self.count("cow", ours) == 8, "the cows are still there")
        self.check(not any(out.values()), f"mobs that got out: {out}")
        self.say("kill @e[type=pig]", "kill @e[type=cow]", "kill @e[type=slime]")

    def count(self, kind, where="x=-30,y=-64,z=-50,dx=120,dy=60,dz=130"):
        """How many there are. Farther away there are animals from the beginning."""
        line = self.server.ask(f"execute if entity @e[type={kind},{where}]", r"Test (passed|failed)")
        return int(line.rsplit("ount: ", 1)[1]) if "passed" in line else 0

    def using(self):
        """18, 20: what `use` opens takes no bucket."""
        greg = self.greg
        self.set("1;1", "use", "stone")
        x, z = OLGA[0] + 8, OLGA[1] + 14
        self.say(f"setblock {x + 1} {Y} {z} stone", f"setblock {x + 1} {Y} {z + 2} cauldron")
        greg.go(x, z)
        greg.do("look -90 30")
        greg.holds("water_bucket")
        told = greg.do("use main")
        is_dry = self.passes(f"if block {x} {Y} {z} air") and self.passes(f"if block {x + 1} {Y + 1} {z} air")
        self.check(is_dry and told == [MAY_NOT.format("build")], f"a bucket on a stone: {told}")
        told = greg.do("click main 1 0 2")
        self.check(self.passes(f"if block {x + 1} {Y} {z + 2} cauldron") and len(told) >= 1, f"a bucket in a cauldron: {told}")
        # `place` names fire, not the block that burns.
        greg.holds("flint_and_steel")
        told = greg.do("click main 1 0 0")
        self.check(self.passes(f"if block {x + 1} {Y + 1} {z} air") and len(told) == 1, f"no fire: {told}")
        self.set("1;1", "place", "fire")
        told = greg.do("click main 1 0 0")
        self.check(self.until(f"if block {x + 1} {Y + 1} {z} fire") and told == [], f"fire: {told}")
        self.say(f"fill {x + 1} {Y} {z} {x + 1} {Y + 1} {z + 2} air")

    def explosions(self):
        """9: at the edge; 25: explosions are off."""
        tnt = "summon {} {} {} 18 {{fuse:0,TNTFuse:0}}"
        self.say(tnt.format("tnt", 21, Y), tnt.format("tnt_minecart", 21, Y))
        time.sleep(1)
        self.check(self.passes(f"if block 21 {Y - 1} 18 grass_block"), "TNT breaks nothing")
        self.set("1;1", "explosion", "true")
        self.say(f"setblock 24 {Y} 18 stone_slab", tnt.format("tnt", 22, Y))
        self.check(self.until(f"if block 21 {Y - 1} 18 air"), "with the flag it does")
        # Below the slab grass turns to dirt by itself.
        self.check(self.passes(f"if block 24 {Y} 18 stone_slab") and self.passes(f"unless block 24 {Y - 1} 18 air"), "but the wall stays")

    def portals(self):
        self.set("1;1", "deny-portals", "true")
        olga = self.olga
        for (x, z), may in ((OLGA, False), (MERGED, True)):
            x, z = x + 13, z + 2
            self.say(f"fill {x} {Y - 1} {z} {x + 3} {Y + 3} {z} obsidian", f"fill {x + 1} {Y} {z} {x + 2} {Y + 2} {z} air")
            olga.go(x + 1, z + 2)
            olga.holds("flint_and_steel")
            olga.do("click main 0 -1 -2")
            is_lit = self.until(f"if block {x + 1} {Y} {z} nether_portal", 2)
            self.check(is_lit == may, f"a portal is {'lit' if is_lit else 'not lit'}")

    def beacons(self):
        """Olga stands beside the plot of a beacon, then in it."""
        x, z = GREG[0] + 16, GREG[1] + 10
        self.say(f"fill {x - 1} {Y - 1} {z - 1} {x + 1} {Y - 1} {z + 1} iron_block")
        self.say(f"setblock {x} {Y} {z} beacon{{primary_effect:'minecraft:haste'}}")
        has = "if entity @a[name={},nbt={{active_effects:[{{id:'minecraft:haste'}}]}}]"
        self.greg.go(x - 3, z)
        self.olga.go(x + 6, z)
        self.check(self.until(has.format("Greg"), 12), "a beacon acts in its plot")
        self.check(not self.passes(has.format("Olga")), "and not beyond")
        self.set("1;0", "beacon-effects", "false")
        self.say("effect clear Greg")
        time.sleep(5)
        self.check(not self.passes(has.format("Greg")), "with beacon-effects false nowhere")


def flags(trial):
    Flags(trial).run()
