"""Bringing plots nearer to the middle on a real server, also when it is killed in between. The area lies
inside of a world, so both builds can do it."""

import json
import re
import time

# Plots of 10 blocks and roads of 4: 1;1 begins at 2, 2.
CELL, FIRST = 14, 2
AREA = "world:yard"
OWNER = "00000000-0000-0000-0000-00000000000{}"
FAR = [(1, 1), (6, 6), (5, 6), (6, 2), (4, 4), (4, 5)]
FILES = {
    "config.toml": "op-permissions = true\nmessages.repeat-after-ms = 0\n",
    "worlds.toml": f"""[worlds."{AREA}"]
plot = {{ size = 10, height = 62 }}
road = {{ width = 4, height = 62 }}
wall.height = 62
generator = {{ type = "partial", min = "1;1", max = "6;6" }}
""",
    "plots.log": json.dumps({"plots": {f"{AREA};{x};{z}": {"owner": OWNER.format(n)} for n, (x, z) in enumerate(FAR, 1)}})
    + "\n",
}
# Each plot has a block of its own, right above its floor.
KINDS = ["gold_block", "iron_block", "diamond_block", "emerald_block", "lapis_block", "coal_block"]


def test_condense(new_server, report):
    """`new_server` starts one with these files."""
    server = new_server(FILES)

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    def says(line, *patterns):
        start = len(server.lines)
        server.say(line)
        for pattern in patterns:
            report("ok ", server.wait_for(pattern, 20, start).split("]: ", 1)[-1])

    def corner(x, z):
        return FIRST + (x - 1) * CELL, FIRST + (z - 1) * CELL

    def ready():
        server.ask("forceload add 0 0 95 95", "force loaded|No chunks")
        for at in range(0, 96, 16):
            while "passed" not in server.ask(f"execute if loaded {at} 0 95", "Test (passed|failed)"):
                time.sleep(0.1)

    def has(x, z, kind):
        """Whether the block stands on this plot."""
        x, z = corner(x, z)
        return "passed" in server.ask(f"execute if block {x + 3} 63 {z + 3} {kind}", "Test (passed|failed)")

    def is_joined(x, z):
        """Whether the road south of this plot is part of it."""
        x, z = corner(x, z)
        return "passed" in server.ask(f"execute if block {x + 3} 62 {z + 11} grass_block", "Test (passed|failed)")

    ready()
    for (x, z), kind in zip(FAR, KINDS):
        x, z = corner(x, z)
        server.ask(f"setblock {x + 3} 63 {z + 3} {kind}", "Changed the block")
    # What the server has not saved would be gone with the crash.
    server.ask("save-all flush", "Saved")
    says(f"plot {AREA};4;4 merge south", "consists of 2 plots now")
    end = time.time() + 20
    while not is_joined(4, 4) and time.time() < end:
        time.sleep(0.05)
    check(is_joined(4, 4), "the road between 4;4 and 4;5 is gone")
    log = next(server.folder.glob("plugins/**/plots.log"))

    def wait_until(is_so, what):
        end = time.time() + 80
        while not is_so(log.read_text()):
            if time.time() > end:
                raise ValueError(what)
            time.sleep(0.001)

    def crash_after(order):
        """Kills the server as soon as the last work of this kind is crossed off. Nothing makes its road
        again then, so it has to be on the disk."""
        server.say("save-all")
        number = re.findall(rf'"(\d+)":\{{[^{{}}]*(?:\{{[^{{}}]*\}}[^{{}}]*)*"order":"{order}"', log.read_text())[-1]
        wait_until(lambda text: f'"{number}":null' in text, f"{order} waits for ever")
        server.kill()
        server.start()
        ready()

    crash_after("merge")
    check(is_joined(4, 4), "a crash right after that brings no road back")
    says(f"plot condense {AREA} info 2", r"has 5 plots\. They fit within a radius of 3", "Outside of a radius of 2: 4 plots")
    says(f"plot condense {AREA} start 2", "The smallest radius is 3")
    says(f"plot condense {AREA} start 3", "Move 4 plots")
    says("plot confirm", "is being condensed")
    wait_until(lambda text: text.count('"order":"move"') >= 3, "no plot moves")
    server.kill()
    server.start()
    ready()
    # Plots joined just now wait for that.
    time.sleep(1)
    server.ask("save-all", "Saved")
    report("ok ", server.wait_for("is condensed: .* plots have moved within a radius of 3", 25).split("]: ", 1)[-1])
    says(f"plot condense {AREA} info 3", "Outside of a radius of 3: 0 plots")

    # The blocks have come along, each once.
    ids = [(x, z) for x in range(1, 7) for z in range(1, 7)]
    found = {kind: [id for id in ids if has(*id, kind)] for kind in KINDS}
    check(all(len(places) == 1 and max(places[0]) <= 3 for places in found.values()), f"each block is there once: {found}")
    (x, z), (_, other) = found["lapis_block"][0], found["coal_block"][0]
    check(other == z + 1, "joined plots are still side by side")
    check(is_joined(x, z), "the road between them is theirs")
    says(f"plot {AREA};1;1 info", "1;1")

    # A plot that has moved is closed until it is on the disk.
    server.say("save-all")
    moves = set(re.findall(r'"(\d+)":\{"area":[^\n]*?"order":"move"', log.read_text()))
    wait_until(lambda text: all(f'"{number}":null' in text for number in moves), "moved plots stay closed")
    says(f"plot {AREA};{x};{z} unlink", "Make single plots of")
    says("plot confirm", "single plots again")
    wait_until(lambda text: '"order":"unlink"' in text, "nothing is taken apart")
    end = time.time() + 20
    while is_joined(x, z) and time.time() < end:
        time.sleep(0.05)
    check(not is_joined(x, z), "plots that are taken apart have a road between them")
    crash_after("unlink")
    check(not is_joined(x, z), "a crash right after that takes no road away")
    server.stop()
    log = (server.folder / "console.log").read_text()
    wrong = re.findall(r".*(?:/ERROR\]|panicked).*", log)
    check(not wrong, f"nothing went wrong: {wrong[:3]}")
