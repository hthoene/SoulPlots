"""Moving over from PlotSquared: `/plot import`, a server that is killed while the import comes into its
place, and old ground that differs from its settings. Part of `server.py test`."""

import gzip
import shutil
import struct
import time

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


# Whose plot 3;3 of the area inside of a world is. It lies at 1042, 1042.
YARD = "9d4bc358-e610-3d2f-8fb8-fa0add02c149"


def schematic(size, height, block, at):
    """A file of Sponge's version 2: air, and a block at one place."""

    def named(kind, name):
        return struct.pack(">bH", kind, len(name)) + name.encode()

    def number(name, value):
        return named(3, name) + struct.pack(">i", value)

    x, y, z = at
    data = bytearray(size * size * height)
    data[(y * size + z) * size + x] = 1
    text = named(10, "Schematic") + number("Version", 2) + number("DataVersion", 5141)
    for name, value in ("Width", size), ("Height", height), ("Length", size):
        text += named(2, name) + struct.pack(">h", value)
    text += named(10, "Palette") + number("minecraft:air", 0) + number(f"minecraft:{block}", 1) + b"\0"
    text += named(7, "BlockData") + struct.pack(">i", len(data)) + bytes(data)
    return gzip.compress(text + b"\0")


def test_import(new_server, wasm, report):
    """`new_server` starts one with these files."""
    server = new_server(FILES)
    own = next((server.folder / "plugins").rglob("worlds.toml")).parent
    # Beside the plugins, whichever build this is.
    old = own.parents[wasm] / "PlotSquared"
    (old / "config").mkdir(parents=True)
    shutil.copy(PLOTS, old / "storage.db")
    (old / "config/worlds.yml").write_text(WORLDS)
    (old / "config/components.yml").write_text(COMPONENTS)
    (own / "guide.yml").write_text(OTHER)
    backup = old / "backups/world;yard/3-3" / YARD / "world;yard-3;3-1700000000000.schem"
    backup.parent.mkdir(parents=True)
    # As tall as the world, so it comes to lie at 1044, 100, 1045.
    backup.write_bytes(schematic(16, 384, "gold_block", (2, 164, 3)))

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

    says("plot import -n", "p1: new area, 16 plots", "p6: new area, 104 plots", "world:yard: new area, 1 plots", "Entries for /plot components: 1", "Backups of plots: 1", "Nothing has changed yet")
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
    says("plot world:yard;3;3 backup list", "made with PlotSquared")
    says("plot world:yard;3;3 backup load 1", "plot confirm")
    says("plot confirm", "is being brought back")
    end = time.monotonic() + 30
    while "passed" not in server.ask("execute if block 1044 100 1045 gold_block", "Test (passed|failed)"):
        if time.monotonic() > end:
            raise ValueError("the backup of the original is not brought back")
        time.sleep(0.1)
    look("passed" in server.ask("execute if block 1044 10 1045 air", "Test (passed|failed)"), "all of it")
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

    # p1 has the generator of a plugin that is gone, and p2 the server's.
    for world, old_one in ("p1", "bukkit:PlotSquared"), ("p2", ""):
        file = next(server.folder.rglob(f"dimensions/minecraft/{world}/level.dat"))
        text = lambda of: struct.pack(">H", len(of)) + of.encode()
        data, ours = gzip.decompress(file.read_bytes()), text(f"plugin:soulplots:{world}")
        look(data.count(ours) == 1, f"{world} has our generator")
        file.write_bytes(gzip.compress(data.replace(ours, text(old_one))))
    # As if this were the first start after the import: nobody could compare the world yet.
    with (own / "unchecked-areas.txt").open("a") as file:
        file.write("p1\n")
    start(r"worlds\.p1: This world of plots is not loaded.*/plot import generator p1", "Loaded world p2")
    for world in "p1", "p2":
        says(f"plot import generator {world}", "Chunks that exist stay as they are")
        says("plot confirm", f"World {world} has the generator of SoulPlots now")
        says(f"execute in minecraft:{world} run forceload add 4000 4000", "force loaded")
        while "passed" not in server.ask(f"execute in minecraft:{world} if loaded 4000 0 4000", "Test (passed|failed)"):
            pass
        for y, block in (63, "air"), (61, "stone"), (-60, "stone"):
            is_ours = server.ask(f"execute in minecraft:{world} if block 4000 {y} 4000 {block}", "Test (passed|failed)")
            look("passed" in is_ours, f"new chunks of {world} are ours: {block} at {y}")
    says("plot import generator p1", "Chunks that exist stay as they are")
    says("plot confirm", "World p1 has the generator of SoulPlots already")
    server.stop()
    start("135 plots in 6 areas", "Loaded world p1", "Loaded world p2")
    server.stop()
