#!/usr/bin/env python3
"""The interface for other plugins (docs/api.md) between real plugins on real servers: SoulPlots, and
the example Market, which uses it, each as native and as WASM build.

usage: interface.py [native-native | wasm-native | native-wasm | wasm-wasm | crash-here | crash-away]...

The first word is the build of SoulPlots, the second that of Market. The last two kill native servers
in the middle of each work. All of them run side by side if none is named. Builds the packages first; SKIP_BUILD=1 uses those in dist/, and that of SoulPlots has
to be built with SOULPLOTS_TRIAL=1. SERVER and LAYER are those of server.py. By starting the servers
you accept Minecraft's EULA (https://aka.ms/MinecraftEULA).
"""

import json
import os
import re
import subprocess
import sys
import threading

import tester
from project import ROOT
from server import CACHE, Server, report, server_program
from trial_orders import LARGE, Middle, crash, orders
from trial_players import OLGA, Player

PAIRS = ["native-native", "wasm-native", "native-wasm", "wasm-wasm"]
CRASHES = {"crash-here": Middle.here, "crash-away": Middle.away}
NOBODY = "00000000-0000-0000-0000-000000000001"
# A plot is 20 wide and a road 7. 1;1 lies from 4,4 to 23,23 and is joined with 2;1 behind the road.
PLOTS = {"world;1;1": {"lots": {"1;1": {"owner": NOBODY, "joins": "e"}, "2;1": {"owner": NOBODY, "joins": "w"}}}}
PLOTS |= {f"world;{x};{z}": {"owner": NOBODY} for x in range(100, 125) for z in range(100, 110)}
AREA = '[worlds.world]\nplot.size = 20\nworld.gamemode = "none"\n'
FILES = {
    "worlds.toml": AREA,
    "plots.log": json.dumps({"plots": PLOTS}),
    "config.toml": "[messages]\nrepeat-after-ms = 0\n[enabled-components]\neconomy = true\n[api]\nenabled = true\n",
}
HERE = "area=world world=minecraft:overworld"
ADDS = "market adds flags: market-goods, market-note"
# What an area says for a flag of Market.
TAXED = f"{AREA}flags = {{ market-tax = 9 }}\n"


class Trial(Server):
    """A server with both plugins, and what has gone wrong on it."""

    def __init__(self, pair, files=FILES):
        self.pair, self.failed = pair, []
        self.ours_wasm, self.market_wasm = (build == "wasm" for build in pair.split("-"))
        market = ROOT / "dist" / f"market.{'wasm' if self.market_wasm else 'soul'}"
        super().__init__(self.ours_wasm, trial=f"-interface-{pair}", files=files, beside={market: {}}, examples=["purses", "neighbour"])
        self.data = self.folder / ("plugins/wasm" if self.ours_wasm else "plugins") / "soulplots"

    def check(self, is_right, what):
        if not is_right:
            self.failed.append(what)
        report("ok " if is_right else "FAILED", f"{self.pair}: {what}")

    def expect(self, what, pattern, start, seconds=10):
        """Goes on after a miss, so that one run shows all of them."""

        def find():
            return next((l for l in self.lines[start:] if re.search(pattern, l)), None)

        with self.news:
            line = self.news.wait_for(find, seconds) and find()
        if line:
            line = re.sub(r"^.*?(INFO|WARN|ERROR)\S*\s*", "", line)
            report("ok ", f"{self.pair}: {what}:", line[:200])
        else:
            tail = "\n     ".join([l for l in self.lines[start:] if "/DEBUG]" not in l][-8:])
            self.failed.append(what)
            report("FAILED", f"{self.pair}: {what}: no line like {pattern!r} in\n     {tail}")

    def expect_not(self, what, pattern, start):
        """After something that comes later."""
        line = next((l for l in self.lines[start:] if re.search(pattern, l)), None)
        self.check(not line, f"{what}{f': {line}' if line else ''}")

    def try_it(self, what, command, *patterns):
        start = len(self.lines)
        self.say(command)
        for pattern in patterns:
            self.expect(what, pattern, start)

    def market(self, what, command, *patterns):
        self.try_it(what, f"market {command} {HERE}", *patterns)

    def turn(self, on, plugin="soulplots"):
        word = "(turned )?on|enabled" if on else "(turned )?off|disabled"
        self.try_it(
            f"{plugin} is {'on' if on else 'off'}",
            f"soulshale plugins {'enable' if on else 'disable'} {plugin}",
            rf"(?i){plugin}.* (is )?({word})",
        )

    def finds(self, what, start):
        """SoulPlots finds the flags of Market when it is switched on after Market."""
        with self.news:
            line = self.news.wait_for(lambda: next((l for l in self.lines[start:] if re.search(f"{ADDS}|WrongPhase", l)), None), 10)
        if line and "WrongPhase" in line:
            # Until the WebAssembly layer lets a plugin call others in its `enable`.
            report("WAITS ", f"{self.pair}: for Soulshale: a WASM build asks other plugins in its `enable`")
            start = len(self.lines)
            self.say("plot reload")
        self.expect(what, ADDS, start)

    def reads(self, **files):
        """Writes files of SoulPlots and has it read them."""
        for name, text in files.items():
            (self.data / f"{name}.toml").write_text(text)
        self.try_it("settings are read again", "plot reload", "Settings and texts are up to date")

    def api(self, lines):
        self.reads(config=f"{FILES['config.toml'].split('[api]')[0]}[api]\n{lines}\n")


def trial(server, program):
    market = server.market
    server.expect("flags are found at the start", ADDS, 0)
    market("an open function", "at 9,70,9", r"At: plot 1;1 of world, owned, pvp is Some")
    if server.market_wasm:
        market("without the grant", "areas", "market Areas: .*(?i:denied|grant)")
        server.try_it("the grant", "wasm grant market plugins.call.soulplots", "market may call every function of soulplots")
        if server.ours_wasm:
            # The sandbox lets nobody ask one who may do more than they.
            server.try_it("a grant back", "wasm grant soulplots plugins.call.market", "soulplots may call every function of market")

    market("the former road", "at 27,70,9", "At: plot 1;1 of world, owned")
    market("the other part", "at 35,70,9", "At: plot 1;1 of world, owned")
    market("a road", "at 27,70,40", "At: road of world")
    market("a crossing", "at 0,70,0", "At: road of world")
    market("a free plot", "at 9,70,40", "At: plot 1;2 of world, free")
    market("a world without plots", "at 9,70,9 world=minecraft:the_nether", "At: outside, pvp is None")
    market("no such flag", "at 9,70,9 flag=pvpp", "SoulPlots refuses, not-found: .*pvpp")
    market("no such world", "at 9,70,9 world=minecraft:nowhere", "SoulPlots refuses, not-loaded: ")
    market("many places", "many 1000", "Many: 1000 places, [0-9]+ on plots, [0-9]+ on roads")
    market("too many", "many 1001", "SoulPlots refuses, limit: ")
    market("the areas", "areas", 'world in Some."minecraft:overworld".* is normal, plots of 20x20 with roads of 7, .* 251 owned')
    market("a merged plot", "show 2;1", r"1;1 is \[1;1 2;1\] at \[4,4..23,23 31,4..50,23\], owned true, owners 1")
    market("a free one", "show 1;2", r"1;2 is \[1;2\] at \[4,31..23,50\], owned false, owners 0")
    market("in parts", "list", "List: 251 plots, 100 in the first part: ")
    market("of an owner", "list owner=nobody count=1000", "List: 251 plots, 251 in the first part")
    market("too many at once", "list count=1001", "failed: .*count")

    claims(server, program)
    changes(server)
    flags(server)
    events(server)
    orders(server)
    ends(server)


def claims(server, program):
    market = server.market
    market("not in the game", "open nobody", "SoulPlots refuses, offline: ")
    market("a gift", "open nobody free plot=5;5", "Open: 5;5 is claimed", "hears: made 5;5 .*, by market", r"hears: changed 5;5 \[flag.pvp\], by market")
    market("the flag of the shop", "at 117,70,117", "At: plot 5;5 of world, owned, pvp is Some..true")
    market("a plot with an owner", "open nobody free plot=5;5", "SoulPlots refuses, exists: ")
    server.try_it("no such area", "market show 1;1 area=other", "SoulPlots refuses, not-found: .*other")
    market("several", "open nobody free size=2,1", r"Open: [-0-9]+;[-0-9]+ is claimed, and work is running")
    olga = Player(program, server, "Olga")
    server.olga = olga
    market("somebody in the game", "left Olga", r"Left: has 0, Some\(4\) left")
    market("the next free one", "open Olga", r"Open: [-0-9]+;[-0-9]+ is claimed")
    market("a certain one", "open Olga plot=7;7", "Open: 7;7 is claimed")
    market("two are left", "left Olga", r"Left: has 2, Some\(2\) left")
    market("too many", "open Olga size=3,1", "SoulPlots refuses, limit: ")
    market("theirs", "list owner=Olga", "List: 2 plots")

    server.reads(worlds=f"{AREA}economy.use = true\neconomy.prices.claim = 700\n")
    market("a price", "open Olga plot=8;8", "Open: 8;8 is being paid", "hears: made 8;8 .*, by market")
    market("it is paid", "show 8;8", "8;8 is .* owned true, owners 1")
    market("no more money", "open Olga plot=9;9", "SoulPlots refuses, no-money: ")
    market("a present", "open Olga plot=9;9 free", "Open: 9;9 is claimed")
    server.reads(worlds=AREA)


def changes(server):
    market = server.market
    market(
        "many things at once", "change 2;1 flag.greeting=Hello+there alias=market-1 trust=Olga add=* home=3,70,5",
        r"Change: \[.*alias.*\] changed", r"hears: changed 1;1 \[.*alias.*\]",
    )  # fmt: skip
    market(
        "what it has now", "show 1;1",
        rf'trusted \[{OLGA}\], added \[\*\], denied \[\], alias Some."market-1".*3.5, 70.0, 5.5.*"greeting": "Hello there"',
    )  # fmt: skip
    market("where they are trusted", "list member=Olga", "List: 1 plots, 1 in the first part: 1;1")
    market("the same once more", "change 1;1 alias=market-1", r"Change: \[\] changed")
    market("another with this name", "change 5;5 alias=market-1", "SoulPlots refuses, exists: ")
    market("nobody owns it", "change 1;2 alias=x", "SoulPlots refuses, not-found: ")
    market("no such value", "change 1;1 alias=other flag.pvp=perhaps", "SoulPlots refuses, unreadable: ")
    market("no such flag", "change 1;1 flag.pvpp=true", "SoulPlots refuses, not-found: ")
    market("so nothing has changed", "show 1;1", 'alias Some."market-1"')
    market("no plot", "change 1:1 alias=x", "SoulPlots refuses, not-found: ")
    market("away with it", "change 1;1 flag.greeting= home= remove=*", r"Change: \[.*\] changed")
    market("a new owner", "change 7;7 owner=nobody", r"Change: \[owners\] changed", r"hears: changed 7;7 \[owners\]")
    market("whose it is now", "list owner=Olga", "List: 3 plots")

    # What a handler of `soulplots:ask` can do depends on the build of SoulPlots: a sandbox lets nobody
    # in twice.
    server.try_it("an operator gives it up", "plot world;1;1 delete", "plot confirm")
    if server.ours_wasm:
        server.try_it("its name is not told", "plot confirm", "market does not know whose plot 1;1 is: .*(?i:busy|running)")
    else:
        server.try_it("the market keeps it", "plot confirm", 'market keeps Some."1;1". from delete', "does not allow")
        market("so it is still there", "show 1;1", 'owned true.*alias Some."market-1"')

    start = len(server.lines)
    server.olga.go(117, 108)
    server.olga.go(117, 120)
    server.expect("a step onto a plot", "market hears: into 5;5", start)
    server.olga.leave()


def flags(server):
    """Flags of Market, set by hand, by an area and by a call, and those of a second plugin."""
    market, try_it = server.market, server.try_it
    server.expect("flags of two plugins", "neighbour adds flags: .*neighbour-note", 0)
    server.expect("another kind", "neighbour adds the flag neighbour-note in vain: neighbour has a flag", 0)
    server.expect("one of ours", "neighbour adds the flag pvp in vain: SoulPlots has", 0)
    server.expect("no name", "neighbour adds the flag Note in vain: a name has", 0)
    server.expect_not("a shared one", "adds the flag market-tax in vain", 0)
    market("the default of a flag", "stall 5;5", r"Stall: a sale costs 5, sells \[\], note None")
    try_it("a flag by hand", "plot world;5;5 flag set market-tax 7", r"hears: changed 5;5 \[flag.market-tax\], by nobody else")
    try_it("a wrong value", "plot world;5;5 flag set market-tax much", "much does not fit the flag market-tax")
    try_it("words by hand", "plot world;5;5 flag set market-goods Axe,hoe", r"hears: changed 5;5 \[flag.market-goods\]")
    try_it("words are added", "plot world;5;5 flag add market-goods bow", r"hears: changed 5;5 \[flag.market-goods\]")
    start = len(server.lines)
    market("something of its own", "change 5;5 flag.market-note=paid", r"Change: \[\] changed")
    market("what it comes to", "stall 5;5", r'Stall: a sale costs 7, sells \["axe", "hoe", "bow"\], note Some\("paid"\)')
    server.expect_not("nobody hears of that", "hears: changed 5;5", start)
    try_it("nobody sets it by hand", "plot world;5;5 flag set market-note mine", "(?i)market-note")
    market("as wrong as by hand", "change 5;5 flag.market-tax=much", "SoulPlots refuses, unreadable: ")
    market("so it is as before", "stall 5;5", r'note Some\("paid"\)')

    server.reads(worlds=TAXED)
    market("an area sets it", "stall 6;6", "Stall: a sale costs 9, ")
    market("the plot goes first", "stall 5;5", "Stall: a sale costs 7, ")
    start = len(server.lines)
    server.reads(worlds=TAXED.replace("= 9", '= "much"'))
    server.expect("an area with a wrong value", "This is no value of the flag market-tax", start)
    market("the default counts", "stall 6;6", "Stall: a sale costs 5, ")
    server.reads(worlds=TAXED)

    server.turn(False, "market")
    try_it("they stay without their plugin", "plot world;5;5 flag set market-tax 8", "heard soulplots:plot: .*differs=flag.market-tax")
    start = len(server.lines)
    server.turn(True, "market")
    market("their plugin is back", "stall 5;5", r'Stall: a sale costs 8, .* note Some\("paid"\)')
    server.expect_not("a flag that is known is not new", "market adds", start)


def events(server):
    """A second plugin says things in the name of SoulPlots, and hears whom a change comes from."""
    start = len(server.lines)
    place = "area=world|world=world|plot=66;6"
    for event, lines in (("plot", f"change=removed|{place}"), ("ask", f"what=delete|player=|{place}|owners=")):
        server.try_it("a lie", f"neighbour forge soulplots:{event} {lines}", "neighbour: forged")
    server.market(
        "the truth", "change 5;5 flag.pvp=false",
        r"hears: changed 5;5 \[flag.pvp\], by market", r"heard soulplots:ask: what=flag\|player=\|.*by=market",
        r"heard soulplots:plot: change=changed\|.*\|by=market",
    )  # fmt: skip
    server.try_it("nobody by hand", "plot world;5;5 flag set pvp true", "heard soulplots:plot: change=changed")
    server.expect_not("nobody believes a lie", "hears: removed|heard soulplots:plot: .*66;6|66;6 is: ", start)
    asked = [line for line in server.lines[start:] if "heard soulplots:plot: change=changed" in line]
    server.check([line.endswith("|by=market") for line in asked] == [True, False], "only the plugin is named")
    server.market("work on the ground", "work 5;5 do=set component=floor blocks=stone", r"heard soulplots:ground: work=set\|.*\|by=market")


def ends(server):
    market = server.market
    crash(server)
    market("flags after a crash", "stall 5;5", "Stall: a sale costs 8, sells .*axe.*, note Some")
    market("those of areas", "stall 6;6", "Stall: a sale costs 9, ")
    if not server.ours_wasm:
        server.expect_not("they are known before the plots", "Nobody on this server knows this flag", 0)
    server.api("log-changes = true")
    market("a line in the log", "change 5;5 alias=logged", "the plugin market has called plot.change")
    server.api('denied-plugins = ["market"]')
    market("a plugin that is shut out", "at 9,70,40", "SoulPlots refuses, off: ")
    server.api("enabled = false")
    market("switched off", "at 9,70,40", "SoulPlots refuses, off: ")
    server.api("enabled = true")
    # The native build makes the ground of worlds, so it stays as long as the server runs.
    if server.ours_wasm:
        server.turn(False)
        market("without SoulPlots", "at 9,70,40", "no SoulPlots: ")
        start = len(server.lines)
        server.turn(True)
        server.finds("flags are found again", start)
        market("with their values", "stall 5;5", "Stall: a sale costs 8, sells .*axe.*, note Some")
    market("with it again", "at 117,70,117", "At: plot 5;5 of world, owned, pvp is Some..true")
    # In the sandbox 50 ms are the end of a call.
    market("cost", f"cost {200 if server.market_wasm else 20_000}", "market Cost: .* µs a call")
    report("   ", f"{server.pair}: load {os.getloadavg()[0]:.0f} on {os.cpu_count()} processors")
    server.stop()
    # It was killed before, and the server says that it may have crashed.
    if problems := [l for l in server.lines if re.search(r"panick|crashed(?! without)", l)]:
        server.failed.append("no crash")
        report("FAILED", f"{server.pair}:", *problems)


def main():
    pairs = sys.argv[1:] or [*PAIRS, *CRASHES]
    if unknown := set(pairs) - {*PAIRS, *CRASHES}:
        sys.exit(f"{', '.join(unknown)}?\n{__doc__}")
    # Plots that went elsewhere are closed until the next commit. This is the shortest pause there is.
    os.environ["SOULSHALE_STORAGE__COMMIT_INTERVAL"] = "5"
    server_program()
    if not os.environ.get("SKIP_BUILD"):
        build = os.environ | {"SOULPLOTS_TRIAL": "1"}
        for plugin in (".", "examples/market"):
            subprocess.run([ROOT / "scripts/package.sh"], check=True, env=build | {"PLUGIN": plugin})
        subprocess.run(["cargo", "build", "--locked", "-p", "soulplots", "--example", "purses", "--example", "neighbour"], check=True, cwd=ROOT)
    program = tester.build(ROOT, CACHE) / "player"
    failed = {pair: ["it did not come to its end"] for pair in pairs}

    def one(pair):
        try:
            if act := CRASHES.get(pair):
                server = Trial(pair, FILES | {"worlds.toml": f"[worlds.{LARGE}]\nplot.size = 256\n"})
                act(Middle(server))
                server.stop()
            else:
                server = Trial(pair)
                trial(server, program)
            failed[pair] = server.failed
        except (SystemExit, Exception) as end:
            failed[pair] = [str(end)]

    threads = [threading.Thread(target=one, args=(pair,)) for pair in pairs]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    for pair in pairs:
        report(f"{pair}:", "; ".join(failed[pair]) or "everything works")
    if any(failed.values()):
        sys.exit(1)


if __name__ == "__main__":
    main()
