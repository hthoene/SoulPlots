"""What other plugins get from SoulPlots: answers, placeholders and events. Part of `server.py test`.

The other plugin is crates/soulplots/examples/neighbour.rs. With SOULEDIT=<folder with souledit.soul
and souledit.wasm>, players also edit the ground with SoulEdit: in plots, over their edges, with what
holds only for tools, and in a single plot made of what they have selected.
"""

import json
import time

from trial_players import ALAN, DORA, GREG, OLGA, Y, Trial
from trial_visit import Visits, west

# 1;0 and 1;1 lie one behind the other: z from -23 to -4 and from 4 to 23, x from 4 to 23.
PLOTS = {
    "world;1;1": {"owner": OLGA, "added": [ALAN], "denied": [DORA], "alias": "hall", "flags": {"greeting": "Hi"}},
    "world;1;0": {"owner": GREG, "flags": {"use": "lever", "animal-attack": True, "vehicle-use": True}},
}
FILES = {
    "worlds.toml": '[worlds.world]\nplot.size = 20\nworld.gamemode = "none"\n',
    "plots.log": json.dumps({"plots": PLOTS}),
    "config.toml": "[messages]\nrepeat-after-ms = 0\n",
}
NODES = ("selection.pos", "region.set", "history.undo", "history.redo")


class Neighbour(Visits):
    def run(self, wasm, has_editor):
        olga, greg = self.trial.join("Olga"), self.trial.join("Greg")
        self.answers()
        self.placeholders(olga, greg, wasm)
        self.asked(olga, greg)
        self.crossings(greg)
        self.compass(greg)
        if has_editor:
            for name in ("Olga", "Greg"):
                self.may_edit(name)
            self.tools(olga, greg)
            if not wasm:
                self.shop(olga, greg)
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

    def compass(self, greg):
        self.ask("grant Greg soulplots.target")
        for goal in ("3;-2", "nearest"):
            told = " ".join(self.answer(greg, f"/plot target {goal}"))
            at = self.ask("compass Greg")
            self.check("Your compass points to plot" in told and at.startswith("points to "), f"/plot target {goal}: {told}, {at}")
            if goal != "nearest":
                first = at
        self.check(first != at, "each to its own place")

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
            # What is named counts for itself, and nothing named as the stricter case.
            ("Olga", "interact", 10, -10, False),
            ("Olga", "interact@lever", 10, -10, True),
            ("Olga", "interact@chest", 10, -10, False),
            ("Olga", "interact@chest", 10, 10, True),
            ("Olga", "interact:chest_minecart", 10, -10, True),
            ("Olga", "interact:item_frame", 10, -10, False),
            ("Olga", "damage:cow", 10, -10, True),
            ("Olga", "damage:zombie", 10, -10, False),
            ("Olga", "damage:minecart", 10, -10, False),
            ("Olga", "damage:minecart", 10, 10, True),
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
        found = self.ask("read nobody %soulplots_server_plot_count%|%soulplots_currentplot_xy%")
        self.check(found == "2|", f"placeholders without a player are answered: {found}")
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
        greg.wait_for("chat SoulPlots » You are at plot 2;1.", before)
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

    def may_edit(self, name):
        for node in NODES:
            self.ask(f"grant {name} souledit.{node}")

    def edit(self, player, *lines):
        """Types them, and answers what came back for the last one."""
        for line in lines:
            told = self.answer(player, line)
            # The server throws out whoever types ten commands at once.
            time.sleep(0.5)
            # In the WASM build of SoulEdit it takes some ticks to load what it keeps of a player.
            for _ in range(20):
                if "still being loaded" not in " ".join(told):
                    break
                time.sleep(1)
                told = self.answer(player, line)
        return told

    def tools(self, olga, greg):
        """What holds for tools and not for hands. Each edit fills a small box in Olga's plot."""
        alan = self.trial.join("Alan")
        self.may_edit("Alan")
        x, z, block = 14, 14, iter(("stone", "dirt", "sand", "glass", "clay", "gravel", "bricks", "sponge", "ice", "tuff"))

        selected = {}

        def fills(player, may, when, z=z):
            kind = next(block)
            if selected.get(player.name) != z:
                self.edit(player, f"//pos1 {x},{Y},{z}", f"//pos2 {x + 1},{Y},{z}")
                selected[player.name] = z
            told = self.edit(player, f"//set {kind}")
            what = f"{player.name} {'edits' if may else 'does not edit'} {when}: {told}"
            if may:
                self.until(what, lambda: self.trial.block(x, z, kind))
            else:
                self.check(not self.trial.block(x, z, kind), what)

        def by_hand(who, may, when):
            found = self.ask(f"may {who} place {x} {Y} {z}")
            self.check(found == str(may).lower(), f"by hand {who} may {when}: {found}")

        def turns(player, state):
            told = self.answer(player, "/plot toggle worldedit")
            self.check(f"worldedit is {state} for you now." in told, f"{player.name} turns it {state}: {told}")

        self.stands(alan, 12, 12)
        self.stands(olga, 10, 10)
        by_hand("Alan", True, "while the owner is online")
        fills(alan, False, "though")
        self.ask("grant Alan soulplots.worldedit.bypass")
        fills(alan, False, "with the permission alone")
        turns(alan, "on")
        fills(alan, True, "after turning the limits off")
        fills(alan, False, "on somebody else's plot even so", z=-14)
        self.ask("grant Olga soulplots.set.flag.no-worldedit")
        self.ask("grant Olga soulplots.set.flag.no-worldedit.*")
        fills(olga, True, "on the own plot")
        self.answer(olga, "/plot flag set no-worldedit true")
        by_hand("Olga", True, "with no-worldedit")
        fills(olga, False, "with no-worldedit, though it is the own plot")
        fills(alan, True, "with no-worldedit, as the limits are off")
        turns(alan, "off")
        self.answer(olga, "/plot flag remove no-worldedit")
        fills(olga, True, "once the flag is gone")
        olga.leave()
        by_hand("Alan", False, "once the owner has left")
        fills(alan, False, "then")
        turns(alan, "on")
        fills(alan, False, "then, with the limits off either")
        alan.leave()
        olga.__init__(self.trial.program, self.server, "Olga")
        self.may_edit("Olga")

    def shop(self, olga, greg):
        """A single plot of what is selected with SoulEdit, on the roof of the nether. Around it is no
        plot, so there everybody edits."""
        nether, low, high = "the_nether", (100, 150, 100), (109, 154, 109)
        for player in (olga, greg):
            self.server.say(f"execute in minecraft:{nether} run tp {player.name} 105.5 128 95.5")
            self.wait(f"{player.name} is there", lambda: self.is_in_nether(player), 20)
        self.ask("grant Olga soulplots.area.single")
        corners = [f"//pos{number} {','.join(map(str, at))}" for number, at in ((1, low), (2, high))]
        self.edit(olga, *corners)
        start = len(olga.heard)
        told = self.answer(olga, "/plot area single shop")
        ready = lambda: "is written down" in " ".join(olga.told(start))
        self.wait(f"the selection is a plot: {told}", ready, 30)
        self.check(True, f"Olga makes a plot of the selection: {olga.told(start)}")
        self.server.say(f"execute in minecraft:{nether} run tp Olga 105.5 156 105.5")
        self.until("Olga claims it", lambda: "yours now" in " ".join(self.answer(olga, "/plot claim")), 20)

        def block(x, kind):
            return self.trial.passes(f"in minecraft:{nether} if block {x} 150 105 {kind}")

        row = ("//pos1 95,150,105", "//pos2 114,150,105")
        told = self.edit(greg, *row, "//set stone")
        self.until(f"Greg edits beside it: {told}", lambda: block(99, "stone") and block(110, "stone"))
        self.check(block(100, "air") and block(109, "air"), "but nothing in it")
        told = self.edit(olga, *row, "//set dirt")
        self.until(f"Olga edits both: {told}", lambda: all(block(x, "dirt") for x in (99, 100, 109, 110)))
        for player, x in ((olga, 10), (greg, 12)):
            self.server.say(f"execute in minecraft:overworld run tp {player.name} {x}.5 {Y} 10.5")
            self.wait(f"{player.name} is back", lambda: not self.is_in_nether(player), 20)

    def edits(self, olga, greg):
        """One selection from Greg's plot over the road into Olga's: everybody changes the own part."""
        edit = self.edit
        depths = range(-6, 7)
        self.server.ask(f"fill 10 {Y} -6 10 {Y} 6 glass", "filled")

        def blocks():
            """What stands at each depth, by the first letter."""
            # No dirt: grass would grow over it.
            kinds = ("glass", "stone", "clay")
            return "".join(next((k[0] for k in kinds if self.trial.block(10, z, k)), "?") for z in depths)

        select = (f"//pos1 10,{Y},-6", f"//pos2 10,{Y},6")
        self.stands(greg, 12, -10)
        told = edit(greg, *select, "//set stone")
        # Three blocks of each plot, and seven of the road and its walls.
        self.until(f"Greg changes only Greg's plot: {told}", lambda: blocks() == "sss" + 10 * "g")
        self.stands(olga, 12, 10)
        told = edit(olga, *select, "//set clay")
        self.until(f"Olga changes only Olga's: {told}", lambda: blocks() == "sss" + 7 * "g" + "ccc")
        told = edit(olga, "//undo")
        self.until(f"and undoes only that: {told}", lambda: blocks() == "sss" + 10 * "g")
        # Whose plot it is counts when somebody edits, not when they selected.
        self.server.ask("plot world;1;1 setowner Greg", "Type /plot confirm")
        self.server.ask("plot confirm", "1;1 belongs to Greg now")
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
