"""What other plugins get from SoulPlots: answers, placeholders and events. Part of `server.py test`.

The other plugin is crates/soulplots/examples/neighbour.rs. With SOULEDIT=<folder with souledit.soul
and souledit.wasm>, players also edit the ground with SoulEdit.
"""

import json
import time

from trial_players import ALAN, DORA, GREG, OLGA, Y, Trial
from trial_visit import Visits, west

# 1;0 and 1;1 lie one behind the other: z from -23 to -4 and from 4 to 23, x from 4 to 23.
PLOTS = {
    "world;1;1": {"owner": OLGA, "added": [ALAN], "denied": [DORA], "alias": "hall", "flags": {"greeting": "Hi"}},
    "world;1;0": {"owner": GREG},
}
FILES = {
    "worlds.toml": '[worlds.world]\nplot.size = 20\nworld.gamemode = "none"\n',
    "plots.log": json.dumps({"plots": PLOTS}),
    "config.toml": "[messages]\nrepeat-after-ms = 0\n[enabled-components]\nplot-crossing-events = true\n",
}
NODES = ("selection.pos", "region.set", "history.undo", "history.redo")


class Neighbour(Visits):
    def run(self, wasm, has_editor):
        olga, greg = self.trial.join("Olga"), self.trial.join("Greg")
        self.answers()
        self.placeholders(olga, greg, wasm)
        self.asked(olga, greg)
        self.crossings(greg)
        if has_editor:
            self.edits(olga, greg)
        olga.leave()
        greg.leave()

    def ask(self, line):
        """What the neighbour answers."""
        with self.trial.asking:
            return self.server.ask(f"neighbour {line}", "neighbour:").split("neighbour:", 1)[1].strip()

    def hears(self, what, start):
        """The first event from the line `start` on that begins so."""
        event = f"heard soulplots:{what}"
        find = lambda: [line for line in self.server.lines[start:] if event in line]
        self.wait(f"the neighbour hears {what}", find, 20)
        line = find()[0].split("heard soulplots:", 1)[1]
        self.check(True, f"others hear {line}")
        return line

    def answers(self):
        for who, what, x, z, may in (
            ("Olga", "break", 10, 10, True),
            ("Olga", "place", 10, 10, True),
            ("Olga", "place", 10, -10, False),
            ("Olga", "place", 0, 10, False),
            ("Greg", "break", 10, 10, False),
            ("Greg", "interact", 10, 10, False),
            ("Greg", "enter", 10, 10, True),
            ("Greg", "break", 10, -10, True),
            ("Greg", "place", 40, 10, False),
            ("nobody", "place", 10, 10, False),
        ):
            found = self.ask(f"may {who} {what} {x} {Y} {z}")
            self.check(found == str(may).lower(), f"{who} may {what} at {x}, {z}: {found}")

    def placeholders(self, olga, greg, wasm):
        names = ("currentplot_xy", "currentplot_owner", "currentplot_alias", "currentplot_flag_greeting", "currentplot_can_build", "plot_count", "colour")

        def reads(who, namespace):
            return self.ask(f"read {who} " + "|".join(f"%{namespace}_{name}%" for name in names))

        self.stands(olga, 10, 10)
        self.stands(greg, 12, 10)
        for space in ("soulplots", "plotsquared"):
            for who, may in (("Olga", "true"), ("Greg", "false")):
                found = reads(who, space)
                self.check(found == f"1;1|Olga|hall|Hi|{may}|1|%{space}_colour%", f"{who} reads {found}")
        self.stands(greg, 0, 10)
        found = self.ask("read Greg %soulplots_currentplot_xy%|%soulplots_currentplot_owner%")
        self.check(found == "|", f"there is no plot on a road: {found}")
        self.stands(olga, 10, 10)
        read = lambda: self.ask("read Olga %soulplots_currentplot_biome%")
        self.until("the biome is known a moment later", lambda: "plains" in read().lower())

    def asked(self, olga, greg):
        """Other plugins hear of a change before and after it, and can refuse it."""
        self.stands(olga, 10, 10)
        for flag in ("greeting", "farewell"):
            for node in (flag, f"{flag}.*"):
                self.ask(f"grant Olga soulplots.set.flag.{node}")
        self.ask("refuse flag=greeting")
        start = len(self.server.lines)
        told = self.answer(olga, "/plot flag set greeting Hello")
        self.check(told == ["Another plugin does not allow that."], f"the neighbour refuses a flag: {told}")
        heard = self.hears("ask: what=flag|", start)
        self.check("|plot=1;1|" in heard and heard.endswith("flag=greeting|value=Hello"), "and knows which one")
        self.check(not self.told_of("plot", start), "so nothing has changed")
        told = self.answer(olga, "/plot flag set farewell Bye")
        self.check("farewell" in told[0], f"another flag is fine: {told}")
        heard = self.hears("plot: change=changed|", start)
        self.check("|plot=1;1|" in heard and "|flag.farewell=Bye" in heard, "which others hear afterwards")
        self.ask("refuse")

        self.stands(greg, 40, 10)
        start = len(self.server.lines)
        before = len(greg.heard)
        self.answer(greg, "/plot claim")
        # The last of the answers, which must not be taken for that of the next command.
        greg.wait_for("chat [Plots] You are at plot 2;1.", before)
        self.hears(f"ask: what=claim|player={GREG}|", start)
        heard = self.hears("plot: change=made|", start)
        self.check("|plot=2;1|" in heard and f"|owners={GREG}|" in heard + "|", "a plot has come")
        start = len(self.server.lines)
        since = len(greg.heard)
        self.answer(greg, "/plot 2;1 set floor gold_block")
        # What the claim says on arrival can still come in between.
        self.wait("Greg gives the plot a floor", lambda: "plot 2;1 are on the way" in " ".join(greg.told(since)), 20)
        heard = self.hears("ground: work=set|", start)
        self.check(f"|player={GREG}|" in heard and heard.endswith("|plots=2;1"), "and its ground is done")

    def told_of(self, event, start):
        return [line for line in self.server.lines[start:] if f"heard soulplots:{event}:" in line]

    def crossings(self, greg):
        self.stands(greg, west(1) - 1, 10)
        start = len(self.server.lines)
        heard = self.walks_in(greg, start)
        self.check("|way=walk|" in heard and "|entered=1;1|" in heard, "somebody walks in")
        self.check(len(self.told_of("crossed", start)) == 1, "which is told once")
        start = len(self.server.lines)
        self.stands(greg, west(1) - 1, 10)
        heard = self.hears("crossed: ", start)
        self.check("|way=teleport|" in heard and "|left=1;1|" in heard, "and leaves with a teleport")

    def walks_in(self, greg, start):
        before = len(greg.heard)
        greg.do("walk 0.25 0 20")
        greg.wait_for("walked", before)
        return self.hears("crossed: ", start)

    def edits(self, olga, greg):
        """One selection from Greg's plot over the road into Olga's: everybody changes the own part."""
        for name in ("Olga", "Greg"):
            for node in NODES:
                self.ask(f"grant {name} souledit.{node}")
        depths = range(-6, 7)
        self.server.ask(f"fill 10 {Y} -6 10 {Y} 6 glass", "filled")

        def blocks():
            """What stands at each depth, by the first letter."""
            kinds = ("glass", "stone", "dirt")
            return "".join(next((k[0] for k in kinds if self.trial.block(10, z, k)), "?") for z in depths)

        def edit(player, *lines):
            for line in lines:
                told = self.answer(player, line)
            return told

        select = (f"//pos1 10,{Y},-6", f"//pos2 10,{Y},6")
        self.stands(greg, 12, -10)
        told = edit(greg, *select, "//set stone")
        # Three blocks of each plot, and seven of the road and its walls.
        self.until(f"Greg changes only Greg's plot: {told}", lambda: blocks() == "sss" + 10 * "g")
        self.stands(olga, 12, 10)
        told = edit(olga, *select, "//set dirt")
        self.until(f"Olga changes only Olga's: {told}", lambda: blocks() == "sss" + 7 * "g" + "ddd")
        told = edit(olga, "//undo")
        self.until(f"and undoes only that: {told}", lambda: blocks() == "sss" + 10 * "g")
        # Whose plot it is counts when somebody edits, not when they selected.
        self.server.ask("plot 1;1 setowner Greg", "Type or click /plot confirm")
        self.server.ask("plot confirm", "Plot 1;1 belongs to Greg now")
        told = edit(olga, "//redo")
        time.sleep(1)
        self.check(blocks() == "sss" + 10 * "g", f"nor does Olga redo it on a plot that is Greg's now: {told}")
        told = edit(greg, "//set stone")
        self.until(f"but Greg can: {told}", lambda: blocks() == "sss" + 7 * "g" + "sss")


def test(server, program, report, wasm, has_editor):
    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    Neighbour(Trial(server, program, check)).run(wasm, has_editor)
    server.stop()
