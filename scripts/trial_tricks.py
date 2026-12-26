"""The known tricks one by one on plots: `server.py tricks`.

The general ones are SoulGuard's: its cases, its stages and its player are used as they are
(tester.py), so they are written down once. Here is only what is different with plots. The
closed stage is the border between a plot of Ben, who tries everything, and one of Anna; the open
one, as the control, is the same place inside a merged plot of Ben. Without a road the two plots
touch, and all cases are tried. With one, the first block behind the border is the wall, and those
are tried that reach over an edge. The tricks only plots have are in tricks_of_plots.py.
"""

import hashlib
import json
import re
import shutil
import sys
import time
import uuid

import tester
from project import TARGET
from side_by_side import share_out
from trial_players import Player

PLOT = 40
ANNA, BEN, OPEN = "6;6", "5;6", "5;7"
ROADS = (0, 1, 6)

# Everything works on Ben's plots that a flag can forbid, so that a case has a control. On Anna's,
# explosions break blocks, too: that they stay outside is not the merit of the flag.
OURS = {
    "explosion": True, "pve": True, "pvp": True, "mob-break": True, "mob-place": True, "entity-change-block": True,
    "projectile-change-block": True, "block-burn": True, "ice-form": True, "copper-oxide": True, "snow-form": True,
}
THEIRS = {"explosion": True}
CONFIG = "op-permissions = true\n[messages]\nrepeat-after-ms = 0\n"

# What a flag of a region means for a plot. None: a plot has nothing like it.
FLAGS = {
    ("use", "allow"): ("use", "crafting_table,lever"),
    ("use", "deny"): None,
    ("wind-charge-burst", "allow"): None,
    ("wind-charge-burst", "deny"): None,
    ("breeze-charge-explosion", "deny"): ("explosion", "false"),
    ("pistons", "deny"): ("redstone", "false"),
    ("blocked-cmds", "/list"): ("blocked-cmds", "list"),
    ("item-pickup", "deny"): ("drop-protection", "true"),
    ("item-drop", "deny"): ("item-drop", "false"),
    ("ghast-fireball", "deny"): ("explosion", "false"),
    ("creeper-explosion", "deny"): ("explosion", "false"),
    ("enderdragon-block-damage", "deny"): ("explosion", "false"),
    # Set in Ben's plots only, or the same without a flag.
    **{(name, "deny"): None for name in ("pvp", "interact", "enderman-grief", "wither-damage", "other-explosion", "frosted-ice-form",
                                         "snowman-trails", "copper-fade")},
    ("pvp", "allow"): ("pvp", "true"),
    ("invincible", "allow"): ("invincible", "true"),
    ("tnt", "allow"): None,
    ("allowed-cmds", "/me"): None,
}

# Cases that say nothing about plots, with the reason.
WITHOUT = {
    "15": "plots have no floor",
    "22": "plots have no floor",
    "35": "trial_flags.py tries portals",
    "41": "limits of owners are SoulGuard's",
    "43": "server.py test breaks the files",
    "pushed players": "plots have other flags for it, tricks_of_plots.py",
    "51": "plots.log has only UUIDs",
    "sand through an end portal": "needs a region that comes and goes",
    "bed in the Nether": "needs a region that comes and goes",
    "experience": "no flag",
    "health and food": "no flag",
    "two plugins and one game mode": "trial_together.py tries it",
    "sculk": "no flag",
    "lava hardens": "no flag",
    "pauses": "trial_players.py tries it",
    "slimes": "no mobs appear by themselves",
    "exit portal": "no plots in the End",
}
# The same for a single line of a case.
FLOORS = "plots have no floor"
SKIPPED = {
    "a hopper below a chest": FLOORS,
    "the refused hopper stays": FLOORS,
    "TNT at the lower half of a door": FLOORS,
    "allowed-cmds /me: '/list'": "no such flag",
    "allowed-cmds /me: '/me'": "no such flag",
}
# Whether it happens inside where plots answer in another way than regions.
DIFFERENT = {
    **dict.fromkeys(("water flows in", "lava flows in", "a sponge outside", "a spawn egg at water", "lighting a creeper", "trading"),
                    (False, "needs no setting here")),
    **{f"{block} becomes one item": (False, "it disappears, section 6") for block in ("sand", "anvil", "dragon_egg", "red_concrete_powder")},
    **dict.fromkeys(("a sulfur cube with TNT", "a plugin's explosion inside", "a creeper kills whom it hunts"), (True, "explosions are allowed there")),
    "a wither that hunts nobody breaks blocks": (False, "the flag mob-break"),
    "a hopper minecart of a member": (True, "it is Anna's own plot"),
    **{f"a {what} that Anna lit": (False, "nothing explodes over an edge") for what in ("chain of TNT", "creeper outside")},
    "Anna's TNT pushes a cow": (False, "nothing explodes over an edge"),
    **{f"{what} at a lever{flag}": (False, "nothing explodes over an edge") for what, flag in (
        ("Anna's wind", ""), ("Ben's wind", " wind_charge_burst allow"), ("Ben's wind", " use allow"), ("a breeze", ""), ("the gust of Ben's mace", ""))},
    **{f"{what} at a candle {flag}": (False, "nothing explodes over an edge") for what, flag in (
        ("Anna's wind", "use deny"), ("Ben's wind", "wind_charge_burst allow, interact deny"), ("a breeze", "use deny"))},
    "a copper golem carries a diamond out": (False, "as a hopper, section 6"),
    "a melon grows over the border": (False, "needs no setting here"),
    "a dragon egg jumps in": (False, "needs no setting here"),
    "a charge unseats an invincible player": (True, "invincible only stops damage"),
    "shooting out of a safe zone": (True, "the place of the victim counts"),
}
PUSHED = "a mace pushes a cow beside the one it hits"
# The other cases with SoulGuard's strict settings are answered so by default.
STRICT = ("20", "29", "39")
# What SoulGuard says there.
REFUSED = "SoulGuard » You are not allowed to use this command here."
OURS_TOPIC = "tricks_of_plots"
# Those that reach over an edge, for the plots with a road.
AT_ROADS = "1 2 3 4 7 8 9 12 14 16 18 19 28 32 45 46 48 fireball".split()


class Actor(Player):
    """A player as SoulGuard's cases expect one."""

    def send(self, line):
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()

    def settle(self):
        """Waits until the server has dealt with everything the player did."""
        start = len(self.heard)
        self.send("settle")
        self.wait_for("settled", start)

    def do(self, line):
        """Does it and answers what the server sent since."""
        start = len(self.heard)
        self.send(line)
        word = line.split()[0]
        if word in ("click", "use", "break", "against"):
            self.wait_for("done", start)
        else:
            time.sleep(0.05)
            self.settle()
        if word in ("click", "use", "break", "against", "jab"):
            # What the player is told can come a moment later.
            time.sleep(0.1)
        return self.heard[start:]

    def told(self, line, answers=False):
        start = len(self.heard)
        self.do(line)
        if answers:
            self.wait_for("chat", start)
        return [re.sub("The command .* does not work on this plot.", REFUSED, text) for text in super().told(start)]


def offline(name):
    """On a server without accounts the UUID comes from the name."""
    return str(uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{name}".encode()).digest(), version=3))


def files(road, strict):
    anna, ben = ({"owner": offline(name), "flags": flags, "trusted": trusted} for name, flags, trusted in (("Anna", THEIRS, []), ("Ben", OURS, [offline("Anna")])))
    plots = {f"world;{ANNA}": anna, f"world;{BEN}": ben}
    # The plots 5;7 and 6;7 are one.
    lots = {"5;7": {"owner": offline("Ben"), "joins": "e"}, "6;7": {"owner": offline("Ben"), "joins": "w"}}
    plots["world;5;7"] = {"flags": OURS, "trusted": [offline("Anna")], "lots": lots}
    area = f"""[worlds.world]
plot.size = {PLOT}
road.width = {road}
world.gamemode = "none"
event.spawn.egg = true
misc_spawn_unowned = true
world.max_height = 100
"""
    if strict:
        area += "strict.pushing-vehicles = true\nstrict.double-chests = true\nstrict.mace-pushes = true\n"
    return {"worlds.toml": area, "plots.log": json.dumps({"plots": plots}), "config.toml": CONFIG}


def stages(road):
    """Where the closed and the open stage begin: the first block east of Ben's plot, in the middle
    of its side, and the same place of the merged plot south of it."""
    cell = PLOT + road
    x = 5 * cell - road // 2
    return (x, -60, 5 * cell + 20), (x, -60, 6 * cell + 20)


def trial_of(frame):
    """SoulGuard's Trial, whose region is a plot here. `frame` is its module."""

    class Plots(frame.Trial):
        def __init__(self, server, anna, ben, build, settings, log, road):
            super().__init__(server, anna, ben, build, settings, log)
            home, open_ = stages(road)
            self.home = frame.Stage(server, "home", *home)
            self.open = frame.Stage(server, "open", *open_)
            self.stages = (self.home, self.open)
            self.road = road

        def flag(self, region="home", **flags):
            for flag, value in flags.items():
                flag = flag.replace("_", "-")
                if flag == "entry":
                    word, told = ("deny", "Denied") if value else ("remove", "Removed")
                    self.server.ask(f"plot {ANNA} {word} Ben", f"{told}: Ben")
                    continue
                if value is None:
                    for (name, _), meaning in FLAGS.items():
                        if name == flag and meaning:
                            self.reset(meaning[0])
                    continue
                if meaning := FLAGS[flag, value]:
                    name, value = meaning
                    self.server.ask(f"plot {ANNA} flag set {name} {value}", f"Flag {name} is")

        def reset(self, name):
            if name in THEIRS:
                self.server.ask(f"plot {ANNA} flag set {name} {str(THEIRS[name]).lower()}", f"Flag {name} is")
            else:
                self.server.ask(f"plot {ANNA} flag remove {name}", rf"(?i)flag.*{name}")

        def both(self, what, happens, before=(), act=None, inside=False, **options):
            # With a road, the first blocks behind the border are not Anna's.
            inside, why = self.expected(what, inside)
            if what in SKIPPED or self.road and inside:
                return True
            if why:
                options["why"] = f"({why})"
            return super().both(what, happens, before, act, inside, **options)

        def note(self, what, inside, is_open, expected, is_right, why=""):
            wanted, reason = self.expected(what, expected)
            if wanted != expected:
                expected, why = wanted, f"({reason})"
                is_right = inside == wanted and is_open is not False
            super().note(what, inside, is_open, expected, is_right, why)

        def expected(self, what, inside):
            if what == PUSHED and self.settings != "strict":
                return True, "a mace pushes everybody, setting strict.mace-pushes"
            return DIFFERENT.get(what, (inside, ""))

    return Plots


def jobs(cases, names):
    """What is tried: by width of the road and whether the area is strict, the cases by name."""
    found = {}
    for name, settings, act in cases:
        topic = act.__module__.removeprefix("tricks.")
        is_strict = settings == "strict"
        if name in WITHOUT or names and name not in names or settings not in ("default", "strict"):
            continue
        for road in ROADS:
            if (road == 0 or topic == OURS_TOPIC or name in AT_ROADS) and (not is_strict or road == 0 and name in STRICT):
                found.setdefault((road, is_strict), {})[f"{topic} {name} {act.__name__}"] = (name, act)
    return found


class NotAsExpected(SystemExit):
    """A case is in the results as wrong already."""


def try_tricks(new_server, cache, root, builds, names):
    """All cases or those named, without stopping at a failure. The servers of a build with the same
    road share them out. The results of a build are in target/server/tricks-<build>.json."""
    programs = tester.build(root, cache)
    sys.path.insert(0, str(tester.source(cache) / "scripts"))
    import tricks

    # Registers its cases beside the others.
    import tricks_of_plots  # noqa: F401

    trial, found, kinds = trial_of(tricks.frame), {}, {}
    for wasm in builds:
        for (road, is_strict), cases in jobs(tricks.frame.CASES, names).items():
            kind = f"{'WASM' if wasm else 'native'} {road} {'strict' if is_strict else 'default'}"
            kinds[kind] = cases
            # In the order of the files, whatever is tried first.
            found |= {(kind, key): [] for key in cases}

    def one(kind, number, cases):
        build, road, settings = kind.split()
        name = f"-tricks-{road}-{settings}-{number}"
        server = new_server(build == "WASM", name, files(int(road), settings == "strict"), programs / "libneighbour.so")
        anna, ben = Actor(programs / "player", server, "Anna"), Actor(programs / "player", server, "Ben")
        tries = trial(server, anna, ben, build, settings, sys.stdout, int(road))
        tries.ready()
        for key, case in cases:
            tries.results = found[kind, key]
            tries.run([case])
            if not all(result["right"] for result in tries.results):
                server.kill()
                # The next server empties the folder.
                words = re.sub(r"[^a-z0-9]+", "-", f"{kind} {key}".lower())
                shutil.copy(server.folder / "console.log", TARGET / "server" / f"failed-{words[:60]}.log")
                raise NotAsExpected
        server.stop()

    for kind, key, error in share_out(kinds, one, TARGET / "server/took-tricks.json"):
        if not isinstance(error, NotAsExpected):
            found[kind, key].append({"case": key, "what": f"the run itself: {error!r}", "right": False})
    wrong = 0
    for wasm in builds:
        build, results = "WASM" if wasm else "native", []
        for (kind, _), some in found.items():
            if kind.startswith(build):
                results += [{**result, "road": int(kind.split()[1])} for result in some]
        (TARGET / "server" / f"tricks-{build.lower()}.json").write_text(json.dumps(results, indent=1))
        for result in results:
            if not result["right"]:
                wrong += 1
                print("FAILED", build.lower(), "road", result["road"], result["case"], result["what"], result.get("why", ""))
    print(sum(map(len, found.values())), "tried,", wrong, "not as expected")
    if wrong:
        sys.exit(1)
