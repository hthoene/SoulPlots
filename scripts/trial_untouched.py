"""Chunks nobody needs are left out of the saves, and nothing anybody has changed is lost: neither when
chunks unload, nor when the server stops, nor when it is killed."""

import os
import re
import struct
import time
import zlib

from trial_players import Player

# Plots of 42 blocks and roads of 7: 1;1 begins at 4, 4. Grass lies at 62.
WORLD = "town"
CELL = 49
SETTINGS = "op-permissions = true\nmessages.repeat-after-ms = 0\nenabled-components.chunk-processor = true\nchunk-processor.auto-trim = {}\n"
# Until chunks nobody needs any more have gone.
UNLOADED = 25
# What is done to a chunk whose corner is x, z, and how to see it afterwards.
CHANGES = {
    "a block": ("run setblock {0} 80 {1} stone", "if block {0} 80 {1} stone"),
    "a missing block": ("run setblock {0} 30 {1} air", "if block {0} 30 {1} air"),
    "a biome": ("run fillbiome {0} 60 {1} {0} 60 {1} desert", "if biome {0} 60 {1} desert"),
    "a chest": ('run setblock {0} 63 {1} chest{{Items:[{{Slot:3b,id:"diamond",count:7}}]}}', "if data block {0} 63 {1} Items[0]"),
    "a stand": ("run summon armor_stand {0} 64 {1} {{NoGravity:1b}}", "positioned {0} 64 {1} if entity @e[type=armor_stand,distance=..3]"),
    "an item": ('run summon item {0} 64 {1} {{Item:{{id:"diamond",count:3}},Age:-32768s}}', "positioned {0} 64 {1} if entity @e[type=item,distance=..5]"),
    "a cow": ("run summon cow {0} 64 {1} {{NoAI:1b}}", "positioned {0} 64 {1} if entity @e[type=cow,distance=..5]"),
}


def test_untouched(new_server, program, report, has_editor):
    """`new_server` starts one with a name and the plugin's files."""
    os.environ["SOULSHALE_STORAGE__WORLD_FORMAT"] = "anvil"
    # Plots that went elsewhere are closed until the next commit. This is the shortest pause there is.
    os.environ["SOULSHALE_STORAGE__COMMIT_INTERVAL"] = "5"
    files = lambda setting: {"config.toml": SETTINGS.format(setting), "worlds.toml": f"[worlds.{WORLD}]\n"}
    Trial(new_server("untouched", files("true")), program, report).changes()
    Trial(new_server("untouched-players", files("true")), program, report).players(has_editor)
    Trial(new_server("untouched-off", files("true")), program, report).switches()
    flown = [Trial(new_server(f"untouched-flight-{setting}", files(setting)), program, report).flight() for setting in ("true", "false")]
    del os.environ["SOULSHALE_STORAGE__WORLD_FORMAT"]
    # Soulshale's own format, which only it can read.
    own = [Trial(new_server(f"untouched-flight-{setting}", files(setting)), program, report).flight()[1] for setting in ("true", "false")]
    os.environ["SOULSHALE_STORAGE__WORLD_FORMAT"] = "anvil"
    if not flown[0][0] * 20 < flown[1][0]:
        raise ValueError(f"a flight is written down: {flown}")
    report("ok ", f"a flight writes {flown[0][0]} chunks and {flown[0][1]} KiB, without the setting {flown[1][0]} and {flown[1][1]} KiB; in Soulshale's format {own[0]} and {own[1]} KiB")
    Trial(new_server("untouched-moves", files("true")), program, report).moves()


class Trial:
    def __init__(self, server, program, report):
        self.server, self.program, self.report = server, program, report
        server.wait_for(f"Loaded world {WORLD}", 20)
        self.next = 100

    def check(self, is_right, what):
        if not is_right:
            raise ValueError(what)
        self.report("ok ", what)

    def ask(self, command, pattern, seconds=10):
        return self.server.ask(f"execute in minecraft:{WORLD} {command}", pattern, seconds)

    def passes(self, condition):
        return "passed" in self.ask(condition, "Test (passed|failed)")

    def load(self, chunks):
        for x, z in chunks:
            self.ask(f"run forceload add {x * 16} {z * 16}", "force load")
        for x, z in chunks:
            while not self.passes(f"if loaded {x * 16} 0 {z * 16}"):
                time.sleep(0.05)

    def leave(self):
        self.ask("run forceload remove all", "force load")

    def fresh(self, count):
        """Chunks nobody has been in, far from each other."""
        self.next += count
        return [(at * 40, 7) for at in range(self.next - count, self.next)]

    def quiet(self):
        """Chunks nobody changes: some a command loads, and one beside each."""
        chunks = self.fresh(8)
        self.load(chunks)
        # No command tells when these are there. `switches` shows that they are.
        time.sleep(3)
        return chunks + [(x + 1, z) for x, z in chunks]

    def change(self, chunks):
        self.load(chunks)
        for (command, _), (x, z) in zip(CHANGES.values(), chunks):
            self.server.say(f"execute in minecraft:{WORLD} " + command.format(x * 16 + 8, z * 16 + 8))

    def lost(self, chunks):
        self.load(chunks)
        time.sleep(1)
        both = zip(CHANGES.items(), chunks)
        return [name for (name, (_, seen)), (x, z) in both if not self.passes(seen.format(x * 16 + 8, z * 16 + 8))]

    def folder(self):
        return next(at for at in self.server.folder.rglob(WORLD) if at.is_dir() and at.parent.name == "minecraft")

    def stored(self):
        """The chunks on the disk, those at the edge that are not finished left out."""
        found = set()
        for file in (self.folder() / "region").glob("r.*.mca"):
            _, x, z, _ = file.name.split(".")
            data = file.read_bytes() + bytes(4096)
            for at, place in enumerate(struct.unpack(">1024I", data[:4096])):
                begin = (place >> 8) * 4096
                if place and b"\x00\x0eminecraft:full" in zlib.decompress(data[begin + 5 : begin + 4 + int.from_bytes(data[begin : begin + 4])]):
                    found.add((int(x) * 32 + at % 32, int(z) * 32 + at // 32))
        return found

    def save(self):
        self.server.ask("save-all flush", "Saved")

    def restart(self):
        self.server.start()
        if not any(f"Loaded world {WORLD}" in line for line in self.server.lines):
            self.server.wait_for(f"Loaded world {WORLD}", 20)

    def end(self):
        self.server.stop()
        log = (self.server.folder / "console.log").read_text()
        wrong = re.findall(r".*(?:/ERROR\]|panicked).*", log)
        self.check(not wrong, f"nothing went wrong: {wrong[:3]}")

    def changes(self):
        count = len(CHANGES)
        # Each is left at once.
        chunks, quiet = self.fresh(count), self.quiet()
        self.change(chunks)
        self.leave()
        time.sleep(UNLOADED)
        self.save()
        stored = self.stored()
        self.check(set(chunks) <= stored, f"what has changed is saved as it unloads: {[n for n, c in zip(CHANGES, chunks) if c not in stored]}")
        self.check(not set(quiet) & stored, "chunks nobody has changed are not")
        self.check(self.lost(chunks) == [], "everything is there again")
        self.leave()

        hasty = self.fresh(12)
        for x, z in hasty:
            # Both in one tick: the change comes before anything else can happen to the new chunk.
            lines = f"forceload add {x * 16} {z * 16}", f"setblock {x * 16 + 8} 80 {z * 16 + 8} stone"
            self.server.say("\n".join(f"execute in minecraft:{WORLD} run {line}" for line in lines))
        self.leave()
        time.sleep(UNLOADED)
        self.load(hasty)
        gone = [(x, z) for x, z in hasty if not self.passes(f"if block {x * 16 + 8} 80 {z * 16 + 8} stone")]
        self.check(not gone, f"a block set in the tick its chunk was made is there again: {gone}")
        self.leave()

        stopped, quiet = self.fresh(count), self.quiet()
        self.change(stopped)
        # All commands have run.
        self.passes("if loaded 0 0 0")
        self.server.stop()
        stored = self.stored()
        self.check(set(stopped) <= stored and not set(quiet) & stored, "the same when the server stops")
        self.restart()
        self.check(self.lost([*stopped]) == [], "everything is there after the stop")
        self.check(self.lost([*chunks]) == [], "also what was saved before")

        # The others are loaded with the world, before anybody knows its plots, and are saved.
        self.leave()
        killed, quiet = self.fresh(count), self.quiet()
        self.change(killed)
        # All commands have run.
        self.passes("if loaded 0 0 0")
        self.save()
        self.server.kill()
        stored = self.stored()
        self.check(set(killed) <= stored and not set(quiet) & stored, f"the same after a kill: {set(killed) - stored} {set(quiet) & stored}")
        self.restart()
        self.check(self.lost(killed) == [], "everything is there after the kill")
        self.end()

    def players(self, has_editor):
        olga = Player(self.program, self.server, "Olga")
        self.server.ask("op Olga", "operator")
        self.server.say("gamemode creative Olga")

        def go(x, z):
            start = len(olga.heard)
            self.server.say(f"execute in minecraft:{WORLD} run tp Olga {x + 0.5} 63 {z + 0.5}")
            olga.wait_for("at", start)
            while not self.passes(f"if loaded {x} 0 {z}"):
                time.sleep(0.05)
            time.sleep(0.5)

        # On the middle of a chunk each, on plots of nobody and far from each other.
        built, dropped, broken = [(at * 320 + 8, 1000 * 16 + 8) for at in (1, 2, 3)]
        go(*built)
        olga.holds("minecraft:gold_block")
        olga.do("click main 1 -1 0")
        self.check(self.passes(f"if block {built[0] + 1} 63 {built[1]} gold_block"), "an operator builds on free ground")
        self.save()
        go(*dropped)
        olga.holds("minecraft:diamond[custom_name=mine]")
        olga.do("drop")
        self.check(self.passes(f"positioned {dropped[0]} 63 {dropped[1]} if entity @e[type=item,distance=..9]"), "she drops something")
        go(*broken)
        olga.do("break 1 -1 0")
        self.check(self.passes(f"if block {broken[0] + 1} 62 {broken[1]} air"), "she breaks something")
        edited = []
        if has_editor:
            # By themselves the edits of operators ask nobody.
            unasked = self.edits(olga, go, 4)
            start = len(olga.heard)
            olga.do("//wea")
            olga.wait_for("chat", start)
            edited = unasked + self.edits(olga, go, 5)
        self.save()
        self.server.kill()
        chunk = lambda at: (at[0] // 16, at[1] // 16)
        stored = self.stored()
        places = {chunk(built), chunk(dropped), chunk(broken), *map(chunk, edited)}
        self.check(places <= stored, f"all of it is on the disk at once: {places - stored}")
        self.report("ok ", f"{len(stored)} chunks in all")
        self.restart()
        self.load(places)
        time.sleep(1)
        self.check(self.passes(f"if block {built[0] + 1} 63 {built[1]} gold_block"), "the block is there after a kill")
        self.check(self.passes(f"positioned {dropped[0]} 63 {dropped[1]} if entity @e[type=item,distance=..9]"), "so is the item")
        self.check(self.passes(f"if block {broken[0] + 1} 62 {broken[1]} air"), "and the hole")
        self.check(all(self.passes(f"if block {x} 70 {z} gold_block") for x, z in edited), f"and what SoulEdit has set in {len(edited)} chunks")
        self.leave()

        olga = Player(self.program, self.server, "Olga")
        self.server.say("gamemode creative Olga")
        plots = {id: (4 + (id - 1) * CELL + 20, 4 + (id - 1) * CELL + 20) for id in (30, 50)}
        for id, at in plots.items():
            go(*at)
            olga.do("/plot claim")
        x, z = plots[30]
        go(x, z)
        start = len(olga.heard)
        olga.do("/plot set main gold_block")
        olga.wait_for("chat", start)
        while not self.passes(f"if block {x} 40 {z} gold_block"):
            time.sleep(0.1)
        self.server.say(f"plot {WORLD};30;30 merge east")
        x, z = plots[50]
        go(x, z)
        self.ask(f"run setblock {x} 70 {z} emerald_block", "Changed the block")
        olga.do("/plot clear")
        olga.do("/plot confirm")
        while not self.passes(f"if block {x} 70 {z} air"):
            time.sleep(0.1)
        self.save()
        self.server.kill()
        self.restart()
        self.load([(plots[30][0] // 16, plots[30][1] // 16)])
        self.check(self.passes(f"if block {plots[30][0]} 40 {plots[30][1]} gold_block"), "a plot that was set is there after a kill")
        self.load([(plots[50][0] // 16, plots[50][1] // 16)])
        self.check(self.passes(f"if block {plots[50][0]} 70 {plots[50][1]} air"), "and one that was cleared")
        self.end()

    def moves(self):
        olga = Player(self.program, self.server, "Olga")
        self.server.ask("op Olga", "operator")
        self.server.say("gamemode creative Olga")
        x = z = 4 + 39 * CELL + 20
        for order in ("/plot claim", ""):
            self.server.say(f"execute in minecraft:{WORLD} run tp Olga {x + 0.5} 63 {z + 0.5}")
            while not self.passes(f"positioned {x} 63 {z} if entity @a[distance=..3]"):
                time.sleep(0.05)
            time.sleep(1)
            if order:
                olga.do(order)
        self.ask(f"run setblock {x} 63 {z} emerald_block", "Changed the block")
        self.ask(f'run setblock {x} 63 {z + 1} chest{{Items:[{{Slot:3b,id:"diamond",count:7}}]}}', "Changed the block")
        # Into ground nobody has seen.
        far = 30 * CELL
        olga.do("/plot move 70;70")
        with olga.news:
            is_moved = lambda: any(line.startswith("chat ") and "is moved" in line for line in olga.heard)
            self.check(olga.news.wait_for(is_moved, 60), "a plot has moved, and the server says that its new chunks are on the disk")
        self.save()
        self.server.kill()
        self.restart()
        self.load([((x + far) // 16, (z + far) // 16)])
        self.check(self.passes(f"if block {x + far} 63 {z + far} emerald_block"), "it is there after a kill")
        self.check(self.passes(f"if data block {x + far} 63 {z + far + 1} Items[0]"), "with what is in its chest")
        self.end()

    def edits(self, olga, go, at):
        """SoulEdit sets a row of gold over three chunks. A block of each."""
        row = [(at * 320 + 8 + by, 1000 * 16 + 8) for by in (0, 16, 32)]
        go(*row[0])
        (x, z), (to_x, _) = row[0], row[-1]
        for line in (f"//pos1 {x},70,{z}", f"//pos2 {to_x},70,{z}", "//set gold_block"):
            start = len(olga.heard)
            olga.do(line)
            olga.wait_for("chat", start)
        while not self.passes(f"if block {to_x} 70 {z} gold_block"):
            time.sleep(0.05)
        return row

    def switches(self):
        """The setting is switched off."""
        chunks = self.quiet()
        self.save()
        self.check(not set(chunks) & self.stored(), "with the setting chunks nobody has changed are not saved")
        config = self.server.folder / "plugins/soulplots/config.toml"
        config.write_text(SETTINGS.format("false"))
        self.server.ask("plot reload", "up to date|read again")
        time.sleep(1)
        self.save()
        self.check(set(chunks) <= self.stored(), "without the setting all chunks are saved")
        self.end()

    def flight(self):
        olga = Player(self.program, self.server, "Olga")
        self.server.ask("op Olga", "operator")
        self.server.say("gamemode spectator Olga")
        for at in range(40):
            start = len(olga.heard)
            self.server.say(f"execute in minecraft:{WORLD} run tp Olga 5000 100 {at * 64}")
            olga.wait_for("at", start)
            time.sleep(0.4)
        olga.leave()
        self.end()
        files = [file for file in self.folder().rglob("*") if file.is_file()]
        return len(self.stored()), sum(file.stat().st_size for file in files) // 1024
