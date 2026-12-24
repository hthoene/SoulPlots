"""An area as a template, and another one made of it. In a world of its own only natively."""

import re
import time

FILES = {
    "config.toml": "op-permissions = true\nmessages.repeat-after-ms = 0\n",
    "worlds.toml": """[worlds."world:yard"]
plot = { size = 10, height = 62, floor = "sand" }
road = { width = 4, height = 62, block = "stone_bricks" }
wall.height = 62
generator = { type = "partial", min = "1;1", max = "2;2" }
""",
}
SMALL = '[worlds.small]\nplot = { size = 8, floor = "moss_block" }\nroad.width = 5\n'


def test_templates(new_server, wasm, report):
    """`new_server` starts one with these files."""
    files = dict(FILES)
    if not wasm:
        files["worlds.toml"] += SMALL
    server = new_server(files)
    own = next((server.folder / "plugins").rglob("worlds.toml")).parent

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    def says(command, pattern):
        report("ok ", server.ask(command, pattern, 20))

    def until(condition):
        end = time.monotonic() + 20
        while "passed" not in server.ask(f"execute {condition}", "Test (passed|failed)"):
            if time.monotonic() > end:
                raise ValueError(f"never true: {condition}")
            time.sleep(0.1)
        report("ok ", condition)

    says("plot template export world:yard", "is the template world_yard")
    says("plot template import world:shop world_yard", "overlap|another area|already")
    says("plot template import shop world_yard", "inside of a world")
    says("plot template import world:shop nothing", "Those there are: .*world_yard")
    if not wasm:
        says("plot template export small", "is the template small")
        # A road of its own, as createroadschematic writes it, goes along.
        folder = own / "schematics/GEN_ROAD_SCHEMATIC/small"
        server.say("plot template import other small")
        server.wait_for("Loaded world other", 20)
        server.ask("execute in minecraft:other run forceload add 0 0 15 15", "force loaded")
        until("in minecraft:other if loaded 8 0 8")
        until("in minecraft:other if block 6 62 6 moss_block")
        check(not folder.exists(), "there is no schematic where there was none")
    server.stop()

    # Elsewhere there is no such area yet.
    text = (own / "worlds.toml").read_text()
    (own / "worlds.toml").write_text(re.sub(r'(?s)\[worlds\."world:yard".*?(?=\n\[worlds\.[a-z]|\Z)', "", text))
    server.start()
    server.ask("forceload add 0 0 31 31", "force loaded|No chunks")
    until("if loaded 31 0 31")
    says("plot template import world:shop world_yard", "plot confirm")
    says("plot confirm", "world:shop")
    until("if block 5 62 5 sand")
    until("if block 13 62 13 stone_bricks")
    server.stop()
