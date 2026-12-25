"""Expiry that spares plots with much work in them, on a real server. The area lies inside of a world, so
both builds can do it."""

import json
import re
import time

# Plots of 10 blocks and roads of 4: 1;1 begins at 2, 2.
CELL, FIRST = 14, 2
AREA = "world:yard"
# Nobody the server knows.
OWNER = "00000000-0000-0000-0000-00000000000{}"
PLOTS = [(1, 1), (2, 1), (1, 2)]
FILES = {
    "config.toml": """op-permissions = true
messages.repeat-after-ms = 0
enabled-components.plot-expiry = true
[auto-clear.old]
delete-if-owner-is-unknown = true
confirmation = false
threshold = 10
calibration = { changes = 1, changes-sd = 0 }
""",
    "worlds.toml": f"""[worlds."{AREA}"]
plot = {{ size = 10, height = 62 }}
road = {{ width = 4, height = 62 }}
wall.height = 62
generator = {{ type = "partial", min = "1;1", max = "3;3" }}
""",
    "plots.log": json.dumps({"plots": {f"{AREA};{x};{z}": {"owner": OWNER.format(n)} for n, (x, z) in enumerate(PLOTS, 1)}})
    + "\n",
}


def test_analysis(new_server, report):
    """`new_server` starts one with these files."""
    server = new_server(FILES)

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    def says(line, pattern):
        start = len(server.lines)
        server.say(line)
        return server.wait_for(pattern, 20, start).split("]: ", 1)[-1]

    server.ask("forceload add 0 0 60 60", "force loaded|No chunks")
    while "passed" not in server.ask("execute if loaded 60 0 60", "Test (passed|failed)"):
        time.sleep(0.1)
    # The ground of an area inside of a world is only made with its plots.
    for x, z in PLOTS:
        says(f"plot {AREA};{x};{z} clear", "plot confirm")
        says("plot confirm", "being cleared")
    until = time.monotonic() + 30
    for x, z in PLOTS:
        corner = f"{FIRST + CELL * (x - 1) + 9} 62 {FIRST + CELL * (z - 1) + 9}"
        while "passed" not in server.ask(f"execute if block {corner} grass_block", "Test (passed|failed)"):
            if time.monotonic() > until:
                raise ValueError(f"{x};{z} is not cleared")
            time.sleep(0.1)
    # Twenty of a hundred columns get one block each: 0.2 changes on average. Nothing else differs.
    # Of glass, as grass turns to dirt under anything that keeps the light off.
    x, z = FIRST + CELL, FIRST
    server.ask(f"fill {x} 63 {z} {x + 9} 63 {z + 1} glass", "Success")
    # One block is a tenth of that.
    server.ask(f"setblock {FIRST} 63 {FIRST} glass", "Changed the block")
    start = len(server.lines)
    line = says(f"plot {AREA};2;1 debugexec analyze", "changes: ")
    check("changes: 20, standard deviation 40" in line, line)
    line = server.wait_for("in all", 20, start)
    check("auto-clear.old: 20 in all. Expired plots with less than 10 go." in line, line)
    line = says(f"plot {AREA};1;1 debugexec analyze", "in all")
    check("auto-clear.old: 1 in all. Expired plots with less than 10 go." in line, line)
    line = says("plot debugexec calibrate-analysis 7", "Only 0 plots")
    check("At least 10 are needed" in line, line)

    # The first round begins half a minute after the start.
    server.say("tick sprint 40s")
    gone = {server.wait_for(rf"Plot {AREA};{x};{z} has expired", 60) and (x, z) for x, z in [(1, 1), (1, 2)]}
    check(gone == {(1, 1), (1, 2)}, "plots with little work in them are deleted")
    server.say("tick sprint 10s")
    time.sleep(1)
    line = says("plot debug", "Expiry: ")
    check("Expiry: 0 plots are due" in line, line)
    line = says(f"plot info {AREA};2;1", "Owner")
    check("unknown (00000000)" in line, f"2;1 is still there: {line}")
    server.stop()
    log = (server.folder / "console.log").read_text()
    check(not re.search(rf"{AREA};2;1 has expired", log), "and was never deleted")
    wrong = re.findall(r".*(?:/ERROR\]|panicked).*", log)
    check(not wrong, f"nothing went wrong: {wrong[:3]}")
