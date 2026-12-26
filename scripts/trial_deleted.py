"""Plots that are given up on a real server, which is killed at the worst moments. Afterwards each of them
is empty, and what stands there since is still there. The area lies inside of a world, so both builds can
do it."""

import json
import re
import shutil
import time

# Plots of 20 blocks and roads of 4: 1;1 begins at 2, 2.
CELL, FIRST = 24, 2
AREA = "world:yard"
OWNER = "00000000-0000-0000-0000-00000000000{}"
PLOTS = [(x, z) for x in (1, 2, 3) for z in (1, 2, 3)]
WORLDS = f"""[worlds."{AREA}"]
plot = {{ size = 20, height = 62 }}
road = {{ width = 4, height = 62 }}
wall.height = 62
generator = {{ type = "partial", min = "1;1", max = "3;3" }}
"""
CONFIG = """op-permissions = true
messages.repeat-after-ms = 0
"""
EXPIRY = """enabled-components.plot-expiry = true
auto-clear-defaults = { days = 1, confirmation = false, delete-if-owner-is-unknown = true }
"""


def files(config=CONFIG):
    plots = {f"{AREA};{x};{z}": {"owner": OWNER.format(n)} for n, (x, z) in enumerate(PLOTS, 1)}
    return {"config.toml": config, "worlds.toml": WORLDS, "plots.log": json.dumps({"plots": plots}) + "\n"}


class Trial:
    def __init__(self, server, report):
        self.server, self.report = server, report
        self.log = next(server.folder.glob("plugins/**/plots.log"))
        self.ready()
        for plot in PLOTS:
            self.build(plot, "gold_block")
        # What the server has not saved would be gone with the crash.
        server.ask("save-all flush", "Saved")

    def check(self, is_right, what):
        if not is_right:
            raise ValueError(what)
        self.report("ok ", what)

    def ready(self):
        self.server.ask("forceload add 0 0 79 79", "force loaded|No chunks")
        for at in range(0, 80, 16):
            for other in range(0, 80, 16):
                self.until(lambda: self.passed(f"loaded {at} 0 {other}"), "the chunks do not come", 60)

    def passed(self, test):
        return "passed" in self.server.ask(f"execute if {test}", "Test (passed|failed)")

    def until(self, is_so, what, seconds=80):
        end = time.time() + seconds
        while not is_so():
            if time.time() > end:
                raise ValueError(what)
            time.sleep(0.001)

    def places(self, plot):
        """A block in each corner of a plot: they lie in several chunks."""
        x, z = (FIRST + (at - 1) * CELL for at in plot)
        return [(x + by, z + other) for by in (1, 18) for other in (1, 18)]

    def build(self, plot, kind, places=slice(None)):
        for x, z in self.places(plot)[places]:
            self.server.ask(f"setblock {x} 63 {z} {kind}", "Changed the block")

    def has(self, plot, kind):
        """How many of its places have this block."""
        return sum(self.passed(f"block {x} 63 {z} {kind}") for x, z in self.places(plot))

    def number(self, plot, order="delete"):
        """The number of the last work of this kind on a plot; None as long as none is noted."""
        found = re.findall(rf'"(\d+)":\{{"area":"{AREA}","lots":\{{"{plot[0]};{plot[1]}":\d+\}}[^\n]*?"order":"{order}"', self.log.read_text())
        return found[-1] if found else None

    def delete(self, plot):
        self.server.ask(f"plot {AREA};{plot[0]};{plot[1]} delete", "Really|plot confirm")
        self.server.say("plot confirm")
        self.until(lambda: self.number(plot), f"{plot} is not deleted")
        return self.number(plot)

    def is_open(self, number):
        """Whether the ground of a work is done and its plot free for the next one."""
        # After a start numbers are given again, so only the last entry is about this work.
        entries = re.findall(rf'"{number}":(null|\{{[^\n]*?"order":)', self.log.read_text())
        return bool(entries) and (entries[-1] == "null" or '"unsaved":' in entries[-1])

    def crash(self):
        self.server.kill()
        self.server.start()
        self.ready()

    def is_empty(self, plot, when):
        # A work that goes on after the start is over by then, or never is.
        end = time.time() + 20
        while self.has(plot, "gold_block") and time.time() < end:
            time.sleep(0.2)
        self.check(self.has(plot, "gold_block") == 0, f"{plot[0]};{plot[1]} is empty after a crash {when}")

    def crossed_off(self):
        """Nothing makes the ground again from then on."""
        plot = (1, 1)
        number = self.delete(plot)
        self.until(lambda: self.is_open(number), "the plot is never free")
        self.server.say("save-all")
        self.until(lambda: f'"{number}":null' in self.log.read_text(), "the order stays for ever")
        self.crash()
        self.is_empty(plot, "right after its order is crossed off")

    def at_once(self):
        plot = (1, 2)
        number = self.delete(plot)
        self.until(lambda: self.is_open(number), "the plot is never free")
        self.crash()
        self.is_empty(plot, "right after it is free")

    def claim(self, plot):
        self.server.ask(f"plot {AREA};{plot[0]};{plot[1]} setowner {OWNER.format('a')}", "Really|plot confirm|owner|belongs")
        self.server.say("plot confirm")
        self.until(lambda: re.search(rf'{plot[0]};{plot[1]}[^\n]*{OWNER.format("a")}', self.log.read_text()), "nobody gets the plot")

    def claimed(self):
        """What the next owner has built is saved, and the order may still be noted."""
        plot = (2, 2)
        number = self.delete(plot)
        self.until(lambda: self.is_open(number), "the plot is never free")
        self.claim(plot)
        self.build(plot, "iron_block")
        self.server.ask("save-all flush", "Saved")
        is_noted = f'"{number}":null' not in self.log.read_text()
        self.crash()
        self.is_empty(plot, "after somebody else has claimed it")
        # The works that go on would clear it now.
        self.quiet()
        self.check(self.has(plot, "iron_block") == 4, f"what the next owner has saved is still there (order noted: {is_noted})")

    def claimed_unsaved(self):
        """Two chunks hold something new that is saved, and all of the plot changes after that."""
        plot = (3, 3)
        number = self.delete(plot)
        self.until(lambda: self.is_open(number), "the plot is never free")
        self.claim(plot)
        self.build(plot, "iron_block", slice(1))
        self.server.say("save-all")
        self.build(plot, "iron_block", slice(1, 4))
        self.crash()
        self.is_empty(plot, "while its next owner builds")
        self.quiet()
        self.report("ok ", f"{self.has(plot, 'iron_block')} of 4 new blocks were on the disk and are there")

    def restored(self):
        """An older state of the world is put in its place while the server is off."""
        plot = (3, 1)
        world, copy = self.server.folder / "world", self.server.folder / "older"
        self.server.stop()
        shutil.copytree(world, copy)
        self.server.start()
        self.ready()
        # After the starts before, numbers of works are there twice.
        self.delete(plot)
        self.until(lambda: self.has(plot, "gold_block") == 0, "the plot is never cleared")
        is_done = lambda: all("unsaved" in work for work in self.noted().values())
        self.until(is_done, "the plot is never free")
        self.check(self.noted(), "the work is noted, as the server has not saved it")
        self.server.stop()
        self.check(not self.noted(), "a server that stops leaves no work that is done")
        shutil.rmtree(world)
        copy.rename(world)
        self.server.start()
        self.ready()
        self.quiet()
        self.check(self.has(plot, "gold_block") == 4, "what an older state of the world has is not cleared again")

    def reload(self):
        """Only the plugin starts anew. Nothing is saved with it."""
        start = len(self.server.lines)
        self.server.say("wasm reload soulplots")
        self.server.wait_for("SoulPlots .* is enabled", 60, start)
        # Until the chunks have said that a work is done, it waits and its plots are locked.
        is_read = "Works: 0 waiting, 0 running, 0 failed"
        self.until(lambda: is_read in self.server.ask("plot debug", "Works: "), "the works are not read")

    def reloaded(self):
        """The server crashes after that and before it saves."""
        plot = (2, 1)
        number = self.delete(plot)
        self.until(lambda: self.is_open(number), "the plot is never free")
        self.reload()
        is_noted = number in self.noted()
        self.crash()
        self.is_empty(plot, "after a reload")
        self.check(is_noted, "the work was noted until then, as the server had not saved it")

    def reloaded_stopped(self):
        """The server stops as it should after that."""
        plot = (3, 2)
        number = self.delete(plot)
        self.until(lambda: self.is_open(number), "the plot is never free")
        self.reload()
        self.server.stop()
        self.check(number not in self.noted(), "a stop after a reload leaves no work that is done")
        self.server.start()
        self.ready()
        self.check(self.has(plot, "gold_block") == 0, "3;2 is empty after a reload and a stop")

    def reloaded_claimed(self):
        """What the next owner has built since a reload is saved."""
        plot = (1, 3)
        number = self.delete(plot)
        self.until(lambda: self.is_open(number), "the plot is never free")
        self.build(plot, "iron_block", slice(2))
        self.reload()
        self.until(lambda: self.is_open(number), "the plot is not free after a reload")
        self.claim(plot)
        self.build(plot, "iron_block", slice(2, 4))
        self.quiet()
        self.check(self.has(plot, "iron_block") == 4, "a reload clears nothing again")
        self.server.ask("save-all flush", "Saved")
        self.crash()
        self.quiet()
        self.check(self.has(plot, "iron_block") == 4, "what was built around a reload is there after a crash")

    def quiet(self):
        """Waits until nothing is noted any more."""
        self.server.say("save-all")
        self.until(lambda: not self.noted(), f"works stay noted: {self.noted()}")

    def noted(self):
        open_ = {}
        for line in self.log.read_text().splitlines():
            open_.update(json.loads(line[line.index("{"):]).get("works") or {})
        return {number: work for number, work in open_.items() if work}


def test_deleted(new_server, report):
    """`new_server` starts one with a name and these files."""
    trial = Trial(new_server("deleted", files()), report)
    for part in (trial.crossed_off, trial.at_once, trial.claimed, trial.claimed_unsaved, trial.restored):
        part()
    if trial.server.is_wasm:
        trial.reloaded()
        trial.reloaded_stopped()
        trial.reloaded_claimed()
    trial.server.stop()
    expired(new_server, report)


def expired(new_server, report):
    """Several in a row go by themselves."""
    trial = Trial(new_server("expired", files()), report)
    file = next(trial.server.folder.glob("plugins/**/config.toml"))
    file.write_text(CONFIG + EXPIRY)
    trial.server.say("plot reload")
    trial.until(lambda: all(trial.number(plot) for plot in PLOTS), "the plots do not expire")
    trial.server.say("save-all")
    trial.until(lambda: any(f'"{trial.number(plot)}":null' in trial.log.read_text() for plot in PLOTS), "no order is crossed off")
    trial.crash()
    for plot in PLOTS:
        trial.is_empty(plot, "while plots expire")
    trial.quiet()
    trial.server.stop()
    wrong = re.findall(r".*(?:/ERROR\]|panicked).*", (trial.server.folder / "console.log").read_text())
    trial.check(not wrong, f"nothing went wrong: {wrong[:3]}")
