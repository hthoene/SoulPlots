"""Plots that are downloaded as worlds, on real servers: the world is opened by a server afterwards. The
area lies inside of a world, so both builds can do it."""

import json
import re
import shutil
import time
import zipfile

AREA = "world:yard"
OWNER = "00000000-0000-0000-0000-000000000001"
# Plot 1;1 goes from -18 to 21, so it lies in four regions.
FILES = {
    "config.toml": "op-permissions = true\nmessages.repeat-after-ms = 0\n",
    "worlds.toml": f"""[worlds."{AREA}"]
plot = {{ size = 40, height = 62 }}
road = {{ width = 4, height = 62, offset = {{ x = -20, z = -20 }} }}
wall.height = 62
generator = {{ type = "partial", min = "1;1", max = "1;1" }}
""",
    "plots.log": json.dumps({"plots": {f"{AREA};1;1": {"owner": OWNER}}}) + "\n",
}
# What is built in the plot, and what has to be there at home.
BLOCKS = [
    ("-18 63 -18", "gold_block"),
    ("21 63 21", "oak_stairs[facing=east,half=top,shape=straight,waterlogged=true]"),
    ("-1 100 0", "sea_lantern"),
    ("0 63 -1", 'chest[facing=west]{Items:[{Slot:3b,id:"minecraft:diamond",count:5}]}'),
    ("5 70 5", "command_block{Command:'say hello'}"),
    ("-18 62 21", "grass_block"),
    ("0 -64 0", "bedrock"),
]
STAND = "@e[type=armor_stand,x=3.5,y=63,z=-7.5,distance=..0.1,name=Guard]"


def test_worlds(new_server, report):
    """`new_server` starts one with these files."""
    server = new_server(FILES)

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    def passes(condition):
        return "passed" in server.ask(f"execute {condition}", "Test (passed|failed)")

    def until(condition):
        end = time.monotonic() + 30
        while not passes(condition):
            if time.monotonic() > end:
                raise ValueError(f"never true: {condition}")
            time.sleep(0.1)

    server.ask("forceload add -40 -40 40 40", "force loaded|No chunks")
    until("if loaded 40 0 40")
    # The ground of an area inside of a world is only made with its plots.
    server.say(f"plot {AREA};1;1 clear")
    server.wait_for("plot confirm", 20)
    server.say("plot confirm")
    until("if block 21 62 21 grass_block")
    for at, block in BLOCKS[:5]:
        server.ask(f"setblock {at} {block}", "Changed the block")
    server.ask("summon armor_stand 3.5 63 -7.5 {CustomName:'Guard',NoGravity:1b}", "Summoned")
    # It is outside of the plot.
    server.ask("setblock 23 63 23 gold_block", "Changed the block")

    start = len(server.lines)
    server.say(f"plot {AREA};1;1 download world")
    name = server.wait_for(r"lies on the server as \S+\.zip", 30, start)
    name = re.search(r"as (\S+\.zip)", name)[1]
    data = next(server.folder.glob("plugins/**/downloads"))
    server.stop()
    home = server.folder / "home"
    with zipfile.ZipFile(data / name) as archive:
        check(archive.testzip() is None, "the archive is whole")
        archive.extractall(home)
    folder = home / "world_yard 1_1"
    check(len(list(folder.glob("dimensions/minecraft/overworld/region/*.mca"))) == 4, "it has four regions")

    shutil.rmtree(server.folder / "world")
    shutil.move(folder, server.folder / "world")
    server.start()
    server.ask("forceload add -40 -40 40 40", "force loaded|No chunks")
    until("if loaded 40 0 40")
    for at, block in BLOCKS:
        check(passes(f"if block {at} {block}"), f"{block} is there")
    until(f"if entity {STAND}")
    for at in ("23 63 23", "23 62 23", "22 62 0", "0 101 0"):
        check(passes(f"if block {at} air"), f"nothing is outside: {at}")
    server.stop()
