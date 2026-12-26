"""The tricks only plots have, or that need a road: those of docs/known-tricks.md that SoulGuard's cases
do not try. The names are its numbers with a P. See trial_tricks.py for the two stages: x -1 is
the last block of Ben's plot, x 0 the first one behind it, the wall if there is a road.
"""

import time

from tricks.fighting import STILL, bang, is_pushed
from tricks.frame import as_nbt, case, offline
from tricks.machines import dispense


def inside(kind, more=""):
    """That such a being is behind the border, by more than half a block: it is stopped after the step."""
    return f"positioned ~6 ~ ~0.5 if entity @e[type={kind},distance=..5.4{more}]"


@case("P2")
def extended_pistons(t):
    """They are put there extended, with the head behind the border, and draw back."""
    for piston, kind in (("piston", "normal"), ("sticky_piston", "sticky")):
        before = [f"setblock ~-1 ~ ~ {piston}[facing=east,extended=true]", f"setblock ~ ~ ~ piston_head[facing=east,type={kind}]"]
        update = lambda s: s.run("setblock ~-1 ~1 ~ stone")
        t.both(f"an extended {piston} draws back", ["unless block ~ ~ ~ piston_head"], before, update)
    t.home.clear()
    t.home.run("setblock ~-1 ~ ~ piston[facing=east,extended=true]", "setblock ~ ~ ~ gold_block", "setblock ~-1 ~1 ~ stone")
    time.sleep(1)
    is_gone = t.home.is_so("unless block ~ ~ ~ gold_block")
    t.note("a piston without a head removes a block", is_gone, None, False, not is_gone)


@case("P3")
def halves_on_the_wall(t):
    def place(stage):
        stage.stand(t.ben, -1.5, 0.5, -90, 45)
        stage.hold(t.ben, "red_bed")
        t.ben.do("click main 1 -1 0")

    t.both("half of a bed behind the border", ["if block ~ ~ ~ red_bed"], act=place)


@case("P6")
def water_as_wall(t):
    """Water that is there stands still on the road, and flows on a former one."""
    if not t.road:
        return
    for fluid in ("water", "lava"):
        pour = lambda s: s.run(f"setblock ~ ~ ~ {fluid}")
        for way, place in (("into the plot", "~-1"), ("along the road", "~ ~ ~1")):
            place = place if " " in place else f"{place} ~ ~"
            t.both(f"a wall of {fluid} flows {way}", [f"if block {place} {fluid}"], act=pour, wait=5, after=1)


@case("P7")
def above_the_building_height(t):
    """Players may build up to y 100 there. The edges hold above it as well."""
    ditch = ["fill ~-3 ~169 ~-1 ~4 ~170 ~1 stone", "fill ~-2 ~170 ~ ~3 ~170 ~ air"]
    for fluid in ("water", "lava"):
        pour = lambda s: s.run(f"setblock ~-1 ~170 ~ {fluid}")
        t.both(f"{fluid} high above the plots", [f"if block ~ ~170 ~ {fluid}"], ditch, pour, wait=5, after=1)
    for stage in t.stages:
        stage.run("fill ~-6 ~169 ~-6 ~6 ~171 ~6 air")


@case("P10")
def wither_at_the_wall(t):
    """It stands in the last block of Ben's plot, in a cage it cannot break, and breaks what is around it."""

    def come(stage):
        id = stage.summon("wither", -3, 0, 4, "Invul:0,Silent:1b,Health:290f," + STILL)
        stage.server.say(f"tp {id} {stage.x - 0.5} {stage.y} {stage.z + 0.5}")
        time.sleep(0.2)
        for _ in range(3):
            stage.server.say(f"damage {id} 1 minecraft:player_attack by Ben")
            time.sleep(0.3)

    cage = ["fill ~-2 ~ ~-1 ~-1 ~4 ~1 barrier", "fill ~-1 ~ ~ ~-1 ~3 ~ air", "fill ~ ~ ~-1 ~ ~3 ~1 glass"]
    t.both("a wither breaks the wall", ["unless block ~ ~1 ~ glass"], cage, come, wait=5, items=True)


@case("P11")
def things_on_the_wall(t):
    def place(stage, item):
        stage.stand(t.ben, -1.5, 0.5, -90, 40)
        stage.hold(t.ben, item)
        t.ben.do("click main 2 -1 0")

    # Whoever is killed lies there for another second, and nothing can be placed in the same block.
    for stage in t.stages:
        stage.clear()
    time.sleep(1.5)
    for kind in ("armor_stand", "item_frame"):
        there = f"positioned ~0.5 ~ ~0.5 if entity @e[type={kind},distance=..0.7]"
        t.both(f"a {kind} on the wall", [there], act=lambda s: place(s, kind))


@case("P12")
def vehicles_without_a_rider(t):
    rails = ["fill ~-6 ~-1 ~ ~5 ~-1 ~ redstone_block", "fill ~-6 ~ ~ ~5 ~ ~ powered_rail[shape=east_west,powered=true]", "setblock ~6 ~ ~ stone"]
    roll = lambda s: s.summon("minecart", -5, 0.1, 0, "Motion:[0.4d,0d,0d]")
    t.both("an empty minecart rolls over the border", [inside("minecart")], rails, roll, wait=6, after=1)
    ice = ["fill ~-8 ~-1 ~-1 ~8 ~-1 ~1 blue_ice"]
    slide = lambda s: s.summon("oak_boat", -3, 0, 0, "Motion:[0.6d,0d,0d]")
    t.both("an empty boat slides over the border", [inside("oak_boat")], ice, slide, wait=6, after=1)


def click(t, stage, item, how="click main 3 0 0"):
    stage.stand(t.ben, -1.5, 0.5, -90, 30)
    stage.hold(t.ben, item)
    start = len(t.ben.heard)
    t.ben.do(how)
    return "screen" in t.ben.heard[start:]


@case("P19")
def containers_with_food(t):
    if t.road:
        return
    for block in ("chest", "barrel", "crafting_table"):
        t.both(f"opening a {block} with food in the hand", None, [f"setblock ~1 ~ ~ {block}"], lambda s: click(t, s, "bread"))

    def sneaking(stage):
        t.ben.do("sneak on")
        opened = click(t, stage, "air")
        t.ben.do("sneak off")
        return opened

    t.both("opening a barrel while sneaking", None, ["setblock ~1 ~ ~ barrel"], sneaking)


@case("P21")
def banners_and_pots(t):
    if t.road:
        return
    for block in ("white_banner", "flower_pot"):
        t.both(f"placing a {block}", [f"if block ~1 ~ ~ {block}"], act=lambda s: click(t, s, block, "click main 3 -1 0"))


@case("P22")
def signs(t):
    """The flag `use` opens them, but only `edit-sign` permits writing."""
    if t.road:
        return
    t.server.ask("plot 6;6 flag set use oak_sign", "Flag use is")
    t.both("writing on a sign", None, ["setblock ~1 ~ ~ oak_sign"], lambda s: click(t, s, "air"))
    red = 'if data block ~1 ~ ~ {front_text:{color:"red"}}'
    text = """setblock ~1 ~ ~ oak_sign[rotation=4]{front_text:{messages:["a","b","c","d"]}}"""
    t.both("dyeing a sign", [red], [text], lambda s: click(t, s, "red_dye"))
    t.server.ask("plot 6;6 flag remove use", "(?i)flag.*use")


@case("P34")
def over_the_cap(t):
    """A being that came in from outside counts: afterwards no other one appears."""
    if t.road:
        return
    t.server.ask("plot 6;6 flag set animal-cap 1", "Flag animal-cap is")

    def come(stage):
        id = stage.summon("cow", -3, 0, 0, STILL)
        time.sleep(0.3)
        stage.server.say(f"tp {id} {stage.x + 3.5} {stage.y} {stage.z + 0.5}")
        time.sleep(1.5)
        stage.summon("cow", 5, 0, 0, STILL)
        time.sleep(0.3)
        return stage.is_so(f"positioned ~5.5 ~ ~0.5 if entity @e[type=cow,distance=..1]")

    t.both("another cow above the cap", None, act=come)
    t.server.ask("plot 6;6 flag remove animal-cap", "(?i)flag.*animal-cap")


@case("grass")
def growing_over(t):
    """Grass reaches the next block in each direction. None of Anna's own is near enough."""
    before = ["fill ~ ~-1 ~-2 ~3 ~-1 ~2 stone", "setblock ~ ~ ~ dirt"]

    def grow(stage):
        stage.run("setblock ~-1 ~ ~ grass_block")
        t.server.say("gamerule random_tick_speed 600")

    t.both("grass grows over the edge", ["if block ~ ~ ~ grass_block"], before, grow, wait=10, after=2)
    t.server.say("gamerule random_tick_speed 0")


@case("P23")
def other_shots_of_dispensers(t):
    wall = "setblock ~3 ~ ~ stone"
    for item in ("snowball", "egg"):
        frame = [wall, "summon item_frame ~2 ~ ~ {Facing:4b}"]
        gone = "unless entity @e[type=item_frame,distance=..6]"
        dispense(t, f"a dispenser shoots a {item} at a frame", item, [gone], frame, items=True)
    lever = [wall, "setblock ~2 ~ ~ lever[face=floor]"]
    dispense(t, "a dispenser shoots a wind charge at a lever", "wind_charge", ["if block ~2 ~ ~ lever[powered=true]"], lever)


@case("pushes")
def pushed_by_explosions(t):
    """The owner on their own plot. The flags are on in the open."""
    if t.road:
        return
    mine = f",Owner:{as_nbt(offline('Anna'))}"

    def push(what, act, may, mode="creative", **flags):
        for flag, value in flags.items():
            t.server.ask(f"plot 6;6 flag set {flag} {value}", f"Flag {flag} is")
        t.mode(t.anna, mode)
        t.server.say("effect give Anna resistance 60 4 true")
        names = " and ".join(f"{flag} {value}" for flag, value in flags.items()) or "no flag"
        t.both(f"{what} pushes the owner in {mode} with {names}", None, act=lambda s: is_pushed(s, t.anna, act), inside=may, items=True)
        t.server.say("effect clear Anna")
        t.mode(t.anna, "creative")
        for flag in flags:
            t.reset(flag)

    for mode in ("creative", "survival"):
        push("TNT", bang("tnt"), False, mode)
        push("TNT", bang("tnt"), False, mode, pvp="true")
        push("TNT", bang("tnt"), True, mode, pve="true")
        push("TNT", bang("tnt"), mode == "survival", mode, pve="true", explosion="false")
        push("their own wind", bang("wind_charge", mine), False, mode)
        push("their own wind", bang("wind_charge", mine), True, mode, pvp="true")
        push("their own wind", bang("wind_charge", mine), False, mode, pvp="true", explosion="false")
    push("a breeze", bang("breeze_wind_charge"), False)
    push("a breeze", bang("breeze_wind_charge"), True, pve="true")
