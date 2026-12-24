"""Moving over from PlotSquared: `/plot import`, a server that is killed while the import comes into its
place, and old ground that differs from its settings. Part of `server.py test`."""

import shutil

from project import ROOT

# Written by PlotSquared 7, with plots of every kind.
PLOTS = ROOT / "crates/soulplots-core/src/import/tests/original.db"
WORLDS = """worlds:
  p1: {plot: {size: 20}, road: {width: 1}}
  p2: {plot: {size: 20}, road: {width: 2}}
  p6: {plot: {size: 20}, road: {width: 6}, flags: {pvp: true}}
  world:
    generator: {plugin: PlotSquared, type: PARTIAL, terrain: NONE}
    plot: {size: 16}
    road: {width: 5}
    areas:
      yard-1;1-6;6: {road: {offset: {x: 997, z: 997}}}
      wild-1;1-2;2: {generator: {terrain: ALL}, road: {offset: {x: 3000, z: 0}}}
"""
COMPONENTS = "presets:\n- {component: floor, pattern: '##wool', name: <red>Disco Floor</red>, icon: red_wool}\n"
OTHER = "worlds:\n  other: {road: {height: 60}, wall: {height: 60}}\n"
FILES = {"worlds.toml": "[worlds.other]\n"}


def test_import(new_server, wasm, report):
    """`new_server` starts one with these files."""
    server = new_server(FILES)
    own = next((server.folder / "plugins").rglob("worlds.toml")).parent
    # The other build sees no folder but its own.
    old = (own if wasm else own.parent) / "PlotSquared"
    (old / "config").mkdir(parents=True)
    shutil.copy(PLOTS, old / "storage.db")
    (old / "config/worlds.yml").write_text(WORLDS)
    (old / "config/components.yml").write_text(COMPONENTS)
    (own / "guide.yml").write_text(OTHER)

    def says(command, *patterns):
        start = len(server.lines)
        report(server.ask(command, patterns[0], 30))
        for pattern in patterns[1:]:
            report(server.wait_for(pattern, 10, start))

    def start(*patterns):
        server.start()
        for pattern in patterns:
            report(server.wait_for(pattern, 30))

    def look(is_right, what):
        if not is_right:
            raise ValueError(what)
        report(what)

    # The world's own ground, where the area of the original has another one.
    says("forceload add 1008 1008 1055 1055", "force loaded")
    while "passed" not in server.ask("execute if loaded 1055 0 1055", "Test (passed|failed)"):
        pass
    if not wasm:
        says("execute in minecraft:other run forceload add 0 0 48 48", "force loaded")
        while "passed" not in server.ask("execute in minecraft:other if loaded 48 0 48", "Test (passed|failed)"):
            pass
    server.stop()
    (own / "worlds.toml").unlink()
    server.start()

    says("plot import -n", "p1: new area, 16 plots", "p6: new area, 104 plots", "world:yard: new area, 1 plots", "Entries for /plot components: 1", "Nothing has changed yet")
    look(not (own / "import").exists(), "nothing is written")
    says("plot import", "comes into its place at the next start")
    # Before that nothing is there, also after a crash.
    says("plot list all", "")
    server.kill()

    start("135 plots were taken over")
    server.kill()
    # Whatever was there of it by then, now it is whole.
    start("135 plots in 5 areas")
    look(not (own / "import/ready").exists() or server.wait_for("taken over", 1), "and nothing is there twice")
    says("plot info p6;8;42", "8;42")
    says("plot info world:yard;3;3", "3;3")
    presets = (own / "components.toml").read_text()
    look("[presets.disco-floor]" in presets and "oak_planks" not in presets, "the menu has the old entries")
    report(server.wait_for(r"worlds\.world:yard: Roads or walls of the old chunks look different", 30))
    look("world:wild" not in (own / "unchecked-areas.txt").read_text(), "the world's own ground is not compared")
    says("plot import agree world:yard", "works from now on")
    if wasm:
        server.stop()
        return

    report(server.wait_for("Loaded world p6", 20))
    report(server.wait_for(r"worlds\.p6: The old ground is the one of these settings", 30))
    says("plot import areas guide.yml", "other: new area, 0 plots", "at the next start")
    server.stop()
    start(r"worlds\.other: Roads or walls of the old chunks look different")
    says("plot regenallroads other", "plot confirm")
    says("plot confirm", "Area other was taken over from another plugin")
    says("plot import agree other", "works from now on")
    says("plot regenallroads other", "plot confirm")
    says("plot confirm", "are being made anew")
    server.stop()
    start("135 plots in 6 areas")
    server.stop()
