"""How much a chunk may hold, on a real server. The area lies inside of a world, so both builds can do it."""

import json
import re
import time

from trial_players import OLGA, Y, Player

AREA = "world:yard"
CONFIG = """op-permissions = true
messages.repeat-after-ms = 0
enabled-components.chunk-processor = true
chunk-processor.max-tiles = 3
chunk-processor.max-entities = {}
chunk-processor.disable-physics = true
"""
FILES = {
    "config.toml": CONFIG.format(5),
    "worlds.toml": f"""[worlds."{AREA}"]
plot = {{ size = 28, height = {Y - 1} }}
road = {{ width = 4, height = {Y - 1} }}
wall.height = {Y - 1}
generator = {{ type = "partial", min = "1;1", max = "2;2" }}
""",
    "plots.log": json.dumps({"plots": {f"{AREA};1;1": {"owner": OLGA}}}) + "\n",
}
FULL = "This chunk has no room for more of these. Its limit is the setting chunk-processor.max-{}."


def test_chunks(new_server, program, report):
    """`new_server` starts one with these files."""
    server = new_server(FILES)

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    def passes(condition):
        return "passed" in server.ask(f"execute {condition}", r"Test (passed|failed)")

    def ready():
        server.ask("forceload add 0 0 60 60", "force loaded|No chunks")
        while not passes("if loaded 60 0 60"):
            time.sleep(0.1)

    def count(kind):
        """In the chunk 1, 0."""
        line = server.ask(f"execute if entity @e[type={kind},x=16,y={Y - 5},z=0,dx=15,dy=20,dz=15]", "Test (passed|failed)")
        found = re.search(r"ount: (\d+)", line)
        return int(found[1]) if found else 0

    ready()
    # Blocks with contents: the chunk 0, 0. Outside of the area nothing is counted.
    olga = Player(program, server, "Olga")
    server.say("gamemode creative Olga")
    server.ask(f"setblock 5 {Y} 14 chest", "Changed the block")
    olga.holds("oak_sign")
    olga.go(8, 8)
    signs = [(1, 0), (2, 0), (3, 0)]
    told = [olga.do(f"click main {x} -1 {z}") for x, z in signs]
    is_there = [passes(f"if block {8 + x} {Y} {8 + z} oak_sign") for x, z in signs]
    check(told == [[], [], [FULL.format("tiles")]], f"the fourth is refused: {told}")
    check(is_there == [True, True, False], f"and does not stand there: {is_there}")
    server.ask(f"setblock 5 {Y} 14 air", "Changed the block")
    check(olga.do("click main 3 -1 0") == [] and passes(f"if block 11 {Y} 8 oak_sign"), "with one less there is room")
    olga.holds("stone")
    check(olga.do("click main 0 -1 3") == [] and passes(f"if block 8 {Y} 11 stone"), "other blocks do not count")

    # Beings: the chunk 1, 0.
    server.say(f"summon armor_stand 20 {Y} 10")
    server.say(f'summon pig 22 {Y} 10 {{NoAI:1b,CustomName:"Rosa"}}')
    for x in range(5):
        server.say(f"summon pig {24 + x} {Y} 10 {{NoAI:1b}}")
    check((count("pig"), count("armor_stand")) == (4, 1), f"five beings and no more: {count('pig')} pigs")
    olga.holds("armor_stand")
    olga.go(20, 6)
    olga.do("look 0 90")
    told = olga.do("click main 2 -1 0")
    check(told == [FULL.format("entities")], f"nothing is put up any more: {told}, {count('armor_stand')} stands")
    check(count("armor_stand") == 1, "there is still one stand")

    # A rail stays although its ground goes.
    server.say(f"setblock 40 {Y} 10 stone")
    server.say(f"setblock 40 {Y + 1} 10 rail")
    server.say(f"setblock 40 {Y} 10 air")
    check(passes(f"if block 40 {Y + 1} 10 rail"), "blocks are not updated")
    olga.leave()

    # With a lower limit some go when the chunk is loaded, but not what has a name or was put up.
    server.stop()
    config = next(server.folder.glob("plugins/**/config.toml"))
    config.write_text(CONFIG.format(2))
    server.start()
    ready()
    line = server.wait_for("beings too many", 20)
    check("chunk 1, 0 had 3 beings too many: 3 have been removed" in line, line.split("]: ", 1)[-1])
    check((count("pig"), count("armor_stand")) == (1, 1), f"those with a name and things stay: {count('pig')} pigs")
    server.stop()
    log = (server.folder / "console.log").read_text()
    wrong = re.findall(r".*(?:/ERROR\]|panicked).*", log)
    check(not wrong, f"nothing went wrong: {wrong[:3]}")
