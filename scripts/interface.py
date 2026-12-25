#!/usr/bin/env python3
"""The interface for other plugins (docs/api.md) between real plugins on real servers: SoulPlots, and
the example Market, which uses it, each as native and as WASM build, and a plugin in Java, which
JAVA_HOME switches on: a JDK of version 25 or newer.

usage: interface.py [native-native | wasm-native | native-wasm | wasm-wasm | crash-here | crash-away]...

The first word is the build of SoulPlots, the second that of Market. The last two kill native servers
in the middle of each work. All of them run side by side if none is named. Builds the packages first;
SKIP_BUILD=1 uses those in dist/. SERVER and LAYER are those of server.py. By starting the servers you
accept Minecraft's EULA (https://aka.ms/MinecraftEULA).
"""

import json
import os
import re
import subprocess
import sys
import threading
import time

import java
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

    def __init__(self, pair, files=FILES, broker=None):
        self.pair, self.failed = pair, []
        self.ours_wasm, self.market_wasm = (build == "wasm" for build in pair.split("-"))
        market = ROOT / "dist" / f"market.{'wasm' if self.market_wasm else 'soul'}"
        # Java beside each build of SoulPlots, once.
        self.has_java = broker and not self.market_wasm
        beside = [market, *([java.layer(), broker] if self.has_java else [])]
        super().__init__(self.ours_wasm, trial=f"-interface-{pair}", files=files, beside=dict.fromkeys(beside, {}), examples=["rights", "purses", "neighbour"])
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
    versions(server)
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
    if server.has_java:
        server.expect("Java hears the step", f"broker hears: {OLGA} from .* to 5;5 by ", start)
        for right in ("create", "1"):
            server.try_it("a permission", f"neighbour grant Olga soulplots.cluster.{right}", "neighbour: soulplots")
        start = len(server.lines)
        server.olga.do("/plot cluster create town 50;50 51;51")
        # A sandbox cannot wait for an answer from beside the tick, so it does not ask there.
        if not server.ours_wasm:
            server.expect("Java is asked about a cluster", "broker lets go a cluster: cluster-create .*town", start)
        server.expect("Java hears of it", f"broker hears: made cluster town from 50;50 to 51;51 of {OLGA}", start)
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
    server.expect_not("nobody hears of that", r"hears: changed 5;5 .*\[flag.market-note", start)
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
    if server.has_java:
        try_java(server)


def try_java(server):
    """The same events as a plugin in Java hears them, and what it does with functions."""
    try_it = server.try_it
    flag = "plot world;5;5 flag set pvp"
    set_it = r"broker hears: changed 5;5 \{.*pvp=false.*\}, different \[flag.pvp\], by"
    server.market("Java hears a change", "change 5;5 flag.pvp=false", "broker lets go 5;5: flag .*value=false", f"{set_it} market")
    try_it("Java guards a plot", "broker guard 5;5", "broker guard: 5;5")
    start = len(server.lines)
    try_it("and keeps it", f"{flag} true", "broker keeps 5;5: flag .*pvp", "does not allow")
    server.expect_not("so nothing has changed", "hears: changed 5;5", start)
    try_it("Java lets go", "broker guard nothing", "broker guard: nothing")
    try_it("lines come first", "neighbour refuse what=flag", "neighbour: refuses")
    start = len(server.lines)
    try_it("somebody else refuses", f"{flag} true", "does not allow")
    try_it("nobody refuses", "neighbour refuse", "neighbour: refuses")
    server.expect_not("so Java is not asked", "broker (keeps|lets go)", start)
    try_it("by hand", f"{flag} true", r"broker hears: changed 5;5 \{.*pvp=true.*\}, different \[flag.pvp\], by null")
    try_it("Java changes a plot", "broker name 5;5 brokers", r"broker name: \{differs=\[alias\]\}", r"broker hears: changed 5;5 .*\[alias\], by (?i:broker)")
    try_it("Java reads a plot", "broker owners 5;5", rf"broker owners: \[{NOBODY}\]")
    try_it("Java works on a plot", "broker clear 5;5", "broker clear: ", r"broker hears: clear is done on \[5;5\]")


def version(server, field):
    """The version of a value of 5;5, as Market reads it."""
    line = server.ask(f"market show 5;5 versions {HERE}", "market Show: .*owners=")
    found = re.search(rf" {re.escape(field)}=(\w+)", line)
    return found[1] if found else "none"


def swap(server, value, seen):
    """Market sets `pvp` of 5;5, which it has seen with this version, and hears the new one."""
    line = server.ask(f"market change 5;5 flag.pvp={value} seen.flags.pvp={seen} {HERE}", r"market Change: \[flag.pvp\] changed, now")
    return re.search(r"flags\.pvp=(\w+)", line)[1]


def pvp_is_on(server):
    return 'pvp Some("true")' in server.ask(f"market show 5;5 {HERE}", "market Show: 5;5 is ")


def flip(server):
    """Market gives `pvp` of 5;5 the other value. The versions before and after."""
    now = version(server, "flags.pvp")
    return now, swap(server, "false" if pvp_is_on(server) else "true", now)


def wait_saved(server, now):
    end = time.monotonic() + 15
    while "Saved: saved, everything: true" not in server.ask(f"market saved 5;5 seen.flags.pvp={now} {HERE}", "market Saved: "):
        if time.monotonic() > end:
            sys.exit("a flag is not saved")
        time.sleep(0.1)


def full_disk(server):
    """The file cannot be written until what this answers is deleted: somebody has touched it, so a new one
    has to be made, and whatever goes there finds a full disk. A sandbox may not even open it."""
    wait_saved(server, version(server, "flags.pvp"))
    file = server.data / "plots.log"
    with open(file, "a") as end:
        end.write("\n")
    full = server.data / "plots.log.part"
    full.symlink_to("/dev/full")
    return full


def versions(server):
    """Two callers change the same plot, and whether that is on the disk."""
    market, try_it, pvp = server.market, server.try_it, "flags.pvp"
    server.say(f"market change 5;5 flag.pvp=true {HERE}")
    start = len(server.lines)
    seen, tnt = version(server, pvp), version(server, "flags.explosion")
    new = swap(server, "false", seen)
    refused = rf'conflict: .*; {pvp} is Some\(Text\("false"\)\), version {new}, by '
    market("the second one of two", f"change 5;5 flag.pvp=true seen.{pvp}={seen}", refused + "plugin market")
    market("another flag", f"change 5;5 flag.explosion=true seen.flags.explosion={tnt}", r"Change: \[flag.explosion\] changed, now ")
    market("it waits for the disk", f"saved 5;5 seen.{pvp}={new}", "Saved: (waiting|saved), ")
    server.expect("it is on the disk", "market hears: the plots are saved: true", start)
    wait_saved(server, new)
    market("not the one before", f"saved 5;5 seen.{pvp}={seen}", "Saved: different, ")
    try_it("by a command", "plot world;5;5 flag set pvp true", r"market hears: changed 5;5 \[flag.pvp\], by nobody else")
    market("which is a conflict", f"change 5;5 flag.pvp=true seen.{pvp}={new}", rf"conflict: .*version {seen}, by console")
    market("the field to blame", f"change 5;5 flag.nonsense=1 seen.nonsense={new}", "failed: .*expects.nonsense")
    if server.has_java:
        start = len(server.lines)
        look = server.ask(f"broker look 5;5 {pvp}", "broker look: ").split()[-1]
        server.check(look == seen, "Java sees the same version")
        try_it("Java changes it", f"broker swap 5;5 pvp false {look}", rf"broker swap: changed, now .*{pvp}={new}")
        try_it("Java is too late", f"broker swap 5;5 pvp false {look}", rf"(?i)broker swap: refused, conflict .*id=broker.*{new}")
        server.expect("Java hears of the disk", "broker hears: the plots are saved: true", start)
        wait_saved(server, new)
        try_it("Java asks for the disk", f"broker saved 5;5 {pvp} {new}", r"broker saved: \{all=true, plots=\[saved\]")

    full = full_disk(server)
    start = len(server.lines)
    _, now = flip(server)
    server.expect("the disk is full", "market hears: the plots are saved: false .*plots.log", start)
    market("which can be asked, too", f"saved 5;5 seen.{pvp}={now}", r"Saved: failed, everything: false\. .*plots.log")
    full.unlink(missing_ok=True)
    server.expect("there is room again", "market hears: the plots are saved: true", start, 20)
    market("and it is saved", f"saved 5;5 seen.{pvp}={now}", "Saved: saved, everything: true")


def lost(server):
    """The server is killed before a change is on the disk."""
    full = full_disk(server)
    start = len(server.lines)
    now, new = flip(server)
    server.expect("it cannot be saved", "market hears: the plots are saved: false", start)
    server.kill()
    full.unlink(missing_ok=True)
    server.start()
    server.market("the change is lost", f"saved 5;5 seen.flags.pvp={new}", "Saved: different, everything: true")
    server.market("the one before is there", f"saved 5;5 seen.flags.pvp={now}", "Saved: saved, everything: true")


def ends(server):
    market = server.market
    lost(server)
    crash(server)
    is_on = pvp_is_on(server)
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
        _, new = flip(server)
        is_on = not is_on
        # A plugin that is switched off saves first.
        server.turn(False)
        market("without SoulPlots", "at 9,70,40", "no SoulPlots: ")
        start = len(server.lines)
        server.turn(True)
        server.finds("flags are found again", start)
        market("with their values", "stall 5;5", "Stall: a sale costs 8, sells .*axe.*, note Some")
        market("saved at the end", f"saved 5;5 seen.flags.pvp={new}", "Saved: saved, everything: true")
    market("with it again", "at 117,70,117", f"At: plot 5;5 of world, owned, pvp is Some..{str(is_on).lower()}")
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
    server_program()
    if not os.environ.get("SKIP_BUILD"):
        for plugin in (".", "examples/market"):
            subprocess.run([ROOT / "scripts/package.sh"], check=True, env=os.environ | {"PLUGIN": plugin})
        subprocess.run(["cargo", "build", "--locked", "-p", "soulplots", "--examples"], check=True, cwd=ROOT)
    program = tester.build(ROOT, CACHE) / "player"
    broker = java.plugin(ROOT / "examples/market/java") if java.is_there() else None
    if not broker:
        report("without JAVA_HOME there is no plugin in Java")
    failed = {pair: ["it did not come to its end"] for pair in pairs}

    def one(pair):
        try:
            if act := CRASHES.get(pair):
                server = Trial(pair, FILES | {"worlds.toml": f"[worlds.{LARGE}]\nplot.size = 256\n"})
                act(Middle(server))
                server.stop()
            else:
                server = Trial(pair, broker=broker)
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
