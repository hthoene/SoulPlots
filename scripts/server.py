#!/usr/bin/env python3
"""A real Soulshale server with this plugin, in a new world below target/server.

usage: server.py run [--wasm]                     starts it with its console; `stop` ends it
       server.py test [--native|--wasm]           tries both builds, or one: commands, permissions,
                                                  settings, and what players may do on a fixed plot area
       server.py tricks [--native|--wasm] [<case>...]
                                                  the known tricks one by one, without a road between
                                                  the plots and with roads of 1 and 6 blocks
       server.py trim [--native|--wasm]           /plot trim, also when the server is killed in between.
                                                  Needs a Soulshale that removes chunks of plot worlds,
                                                  with any other one it has to say so and do nothing
       server.py landscape [works] [crash]        areas with the landscape of their world: new chunks, works, and a
                                                  crash. Needs a Soulshale that generates apart from the world
       server.py untouched [--native|--wasm]      chunk-processor.auto-trim: what is saved and what is not when
                                                  chunks unload and when the server stops or is killed. Needs
                                                  a Soulshale with soulshale.chunks 1.16; SOULEDIT=<folder>
                                                  tries it with SoulEdit too
       server.py costs [<name>...]                what plots cost, for the targets of docs/architecture.md:
                                                  idle, claims, works, import, single, beside, town,
                                                  untouched, landscape
       server.py measure [--wasm] <command>...    tick time and peak memory after each command

Builds the packages first; SKIP_BUILD=1 uses those in dist/, such as the ones of a release. `test` and
`tricks` run several servers side by side, fewer on a busy machine and SERVERS=<n> at most. With
SOULGUARD=<folder with its packages> SoulGuard is tried beside it, with SOULEDIT=<folder with its
packages> players edit plots with SoulEdit. The server is the release of Soulshale the plugin needs, or
the program SERVER names. LAYER names a folder with the WebAssembly layer to use instead of the one that
comes with the server; the WASM build needs 0.1.7 or newer. By starting the server you accept Minecraft's EULA
(https://aka.ms/MinecraftEULA). `measure` needs Linux.
"""

import functools
import hashlib
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request

import measurements
import tester
import trial_neighbour
from project import ID, ROOT, TARGET, VERSION, WASM_WAITS
from trial_admin import test_admin, test_purge
from trial_analysis import test_analysis
from trial_builds import test_both_builds
from trial_chunks import test_chunks
from trial_clusters import test_clusters
from trial_condense import test_condense
from trial_deleted import test_deleted
from side_by_side import claimed, compiled_once, free_port, launched, share_out, unpacked_once
from trial_identity import test_identity
from trial_import import test_import
from trial_landscape import test_landscape
from trial_packs import test_packs
from trial_players import test_players
from trial_schematics import test_schematics
from trial_setup import test_setup
from trial_single import test_single
from trial_together import FILES, REGIONS, test_together
from trial_templates import test_templates
from trial_tricks import try_tricks
from trial_trim import test_trim
from trial_untouched import test_untouched
from trial_visit import test_visits
from trial_works import test_works
from trial_worlds import test_worlds

# The release of Soulshale the plugin needs, with the SHA-256 of its programs.
RELEASE = "0.1.0-beta.45"
GAME = "26.4.1"
BUILDS = {
    ("Linux", "x86_64"): ("linux-x86_64-gnu", "c95b0c24a7ef9838c73d411e102548a44eee24417ece2033482ab1e4b23466df"),
    ("Linux", "aarch64"): ("linux-aarch64-gnu", "b722d155b218013021b780fa8dcb8255809da53911ff3e10e4aafdab3f5d19ad"),
    ("Darwin", "arm64"): ("macos-aarch64", "a8c731933e1b5124273198d71f2db660850a857c3f8df477b3b9cf9b4f6101c6"),
    ("Darwin", "x86_64"): ("macos-x86_64", "8e1ea6c6821c8553ea21bfdc0b5df27ddca5fdabfebf07a91c1143405dd737ec"),
}
# Nobody is thrown out for typing fast: how fast that is counts in ticks, which a busy machine has few of.
SETTINGS = """online-mode=false
level-type=minecraft\\:flat
level-seed=1
gamemode=creative
allow-flight=true
spawn-protection=0
spawn-monsters=false
max-tick-time=-1
chat-spam-threshold-seconds=0
command-spam-threshold-seconds=0
pause-when-empty-seconds=-1
max-players=1000
"""
CACHE = pathlib.Path(os.environ.get("XDG_CACHE_HOME") or pathlib.Path.home() / ".cache") / "soulshale-plugin-tools"
START_SECONDS = 120
STOP_SECONDS = 60
# On a loaded machine a server stands still for a while. So much longer than expected is waited for
# what has to come.
PATIENCE = 4


@functools.cache
def server_program():
    """The server of the variable SERVER, or the release, downloaded once and checked."""
    if named := os.environ.get("SERVER"):
        return pathlib.Path(named).resolve(strict=True)
    key = (platform.system(), platform.machine())
    if key not in BUILDS:
        sys.exit(f"no server build for {key}; name a program with SERVER=<path>")
    build, sha256 = BUILDS[key]
    name = f"soulshale-{RELEASE}-mc{GAME}-{build}"
    program = CACHE / name
    if program.exists():
        return program
    url = f"https://github.com/hthoene/soulshale/releases/download/v{RELEASE}%2Bmc{GAME}/{name}"
    print(f"downloading {url}", flush=True)
    try:
        with urllib.request.urlopen(url) as answer:
            content = answer.read()
    except urllib.error.URLError as error:
        sys.exit(f"{name} cannot be downloaded ({error}); name a program with SERVER=<path>")
    if hashlib.sha256(content).hexdigest() != sha256:
        sys.exit(f"{name}: the download has another SHA-256 than expected")
    CACHE.mkdir(parents=True, exist_ok=True)
    part = CACHE / f"part-{os.getpid()}"
    part.write_bytes(content)
    part.chmod(0o755)
    part.replace(program)
    return program


# The other plugins of the tests, from crates/soulplots/examples. Debug builds are ready sooner.
EXAMPLES = TARGET / "debug/examples"
MANIFEST = """id = "{name}"
name = "{name}"
version = "0.1.0"
api = "1.0"
library = "{name}"
threading = "concurrent"
description = "Is there for tests."
"""


class Server:
    """A running server; its console output is kept in console.log and in `lines`."""

    # The examples that are on all servers.
    everywhere = ()

    def __init__(self, wasm, console=False, trial="", files=None, beside=None, examples=(), under=(), has_plugin=True, properties=""):
        """Servers side by side are a `trial` each. `files` are those of the plugin by name, such as
        config.toml. `beside` are packages of other plugins with their files, native, WASM or Java
        whatever the build of this one is, or whole folders. `examples` are the names of those in crates/soulplots/examples that are
        there too, or libraries from elsewhere. `under` is a command that starts the server.
        `properties` are more lines of server.properties."""
        kind = ("wasm" if wasm else "native") + trial
        own = {ROOT / "dist" / f"{ID}.{'wasm' if wasm else 'soul'}": files or {}} if has_plugin else {}
        both = {**own, **(beside or {})}
        self.is_wasm = wasm or any(package.suffix == ".wasm" for package in both)
        self.under = under
        self.folder = TARGET / "server" / kind
        # What the plugin keeps: its settings, plots and works.
        self.own = self.folder / ("plugins/wasm" if wasm else "plugins") / ID
        claimed(self.folder).close()
        # Everything is new but Minecraft's data, which is unpacked once for all servers.
        shutil.rmtree(self.folder, ignore_errors=True)
        unpacked_once(self.folder, CACHE, GAME)
        sandbox = self.folder / "plugins" / "wasm"
        (sandbox if self.is_wasm else sandbox.parent).mkdir(parents=True)
        for package, files in both.items():
            plugins = sandbox if package.suffix == ".wasm" else sandbox.parent
            if package.is_dir():
                shutil.copytree(package, plugins / package.name)
                continue
            shutil.copy(package, plugins)
            for name, text in {"": "", **files}.items():
                file = plugins / package.stem / name
                file.parent.mkdir(parents=True, exist_ok=True)
                if name:
                    file.write_text(text)
        if self.is_wasm:
            if layer := os.environ.get("LAYER"):
                shutil.copytree(layer, sandbox, dirs_exist_ok=True)
            # Without them other plugins get no answers, plots block no commands, and nobody knows who is
            # banned; the others are for the import, worlds of plots and /plot trim.
            names = '["commands.watch", "services.provide", "server.lists", "worldgen.areas", "files.read.PlotSquared", "worlds.manage", "trim.manage", "trim.delete"]'
            grants = "".join(f"{package.stem} = {names}\n" for package in both if package.suffix == ".wasm")
            (sandbox / "permissions.toml").write_text(f"[grants]\n{grants}")
        for example in (*self.everywhere, *examples):
            library = EXAMPLES / f"lib{example}.so" if isinstance(example, str) else example
            name = library.stem.removeprefix("lib")
            folder = self.folder / "plugins" / name
            folder.mkdir()
            shutil.copy(library, folder)
            (folder / "plugin.toml").write_text(MANIFEST.format(name=name))
        self.port = 25565 if console else free_port(CACHE)
        (self.folder / "eula.txt").write_text("eula=true\n")
        (self.folder / "server.properties").write_text(f"server-port={self.port}\n{SETTINGS}{properties}")
        self.start(console)

    def start(self, console=False):
        """Starts it with everything as it is, also after `stop`."""
        with compiled_once(self.folder / "plugins/wasm", TARGET / "server/compiled"):
            self.launch(console)

    def launch(self, console):
        self.lines = []
        self.news = threading.Condition()
        self.process = launched(self.folder, [*self.under, server_program()], console)
        if not console:
            threading.Thread(target=self.read, daemon=True).start()
            self.wait_for(r"Done \(", START_SECONDS)
            if self.is_wasm:
                # On a busy machine it is only ready some seconds later.
                self.wait_for("Enabled plugin wasm", START_SECONDS)

    def read(self):
        with open(self.folder / "console.log", "w") as log:
            for line in self.process.stdout:
                line = re.sub(r"\x1b\[[0-9;]*m", "", line.rstrip())
                print(line, file=log, flush=True)
                with self.news:
                    self.lines.append(line)
                    self.news.notify_all()

    def wait_for(self, pattern, seconds, start=0):
        """The first line from `start` on that matches."""

        def find():
            return next((l for l in self.lines[start:] if re.search(pattern, l)), None)

        with self.news:
            if self.news.wait_for(find, seconds * PATIENCE):
                return find()
        self.process.kill()
        tail = "\n".join(self.lines[-30:])
        sys.exit(f"no line like {pattern!r} within {seconds} s:\n{tail}")

    def say(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def ask(self, command, pattern, seconds=10):
        start = len(self.lines)
        self.say(command)
        return self.wait_for(pattern, seconds, start)

    def stop(self):
        self.process.stdin.write("stop\n")
        self.process.stdin.flush()
        try:
            code = self.process.wait(STOP_SECONDS)
        except subprocess.TimeoutExpired:
            self.process.kill()
            sys.exit(f"the server did not stop within {STOP_SECONDS} s")
        if code:
            sys.exit(f"the server ended with {code}, see {self.folder / 'console.log'}")

    def kill(self):
        """Ends it at once, as a crash does: nothing more is saved."""
        self.process.kill()
        self.process.wait(STOP_SECONDS)

    def memory_mb(self, field):
        status = pathlib.Path(f"/proc/{self.process.pid}/status").read_text()
        return int(re.search(rf"{field}:\s+(\d+)", status)[1]) // 1024

    def reset_peak(self):
        pathlib.Path(f"/proc/{self.process.pid}/clear_refs").write_text("5")


class Bare(Server):
    """One on which nobody has any permission."""

    everywhere = ()


def report(*words):
    # In one piece, since both builds are tried at the same time.
    sys.stdout.write(" ".join(str(word) for word in words) + "\n")
    sys.stdout.flush()


def test(builds):
    # By themselves the server's workers get only cores nobody else wants. On a busy machine chunks
    # then come after seconds, and ticks that need them wait as long.
    os.environ["SOULSHALE_PERFORMANCE__THREADS__COMPUTE_IDLE"] = "false"
    os.environ["SOULSHALE_PERFORMANCE__THREADS__COMPUTE_NICE"] = "0"
    # Plots that went elsewhere are closed until the next commit. This is the shortest pause there is.
    os.environ["SOULSHALE_STORAGE__COMMIT_INTERVAL"] = "5"
    player = tester.build(ROOT, CACHE) / "player"

    def rights(wasm):
        build = "WASM" if wasm else "native"
        start = lambda name, files: Server(wasm, trial=f"-{name}", files=files, examples=["purses"] if name == "paying" else [])
        test_players(start, player, lambda ok, what: report(ok, build, what))

    def visits(wasm):
        build = "WASM" if wasm else "native"
        start = lambda name, files: Server(wasm, trial=f"-{name}", files=files)
        test_visits(start, player, lambda ok, what: report(ok, build, what))

    def together(wasm):
        build = "WASM" if wasm else "native"
        package = pathlib.Path(os.environ["SOULGUARD"]) / f"soulguard.{'wasm' if wasm else 'soul'}"
        beside = {package: {"worlds/world/regions.yml": REGIONS}}
        server = Server(wasm, trial="-together", files=FILES, beside=beside, examples=["neighbour"])
        test_together(server, player, lambda ok, what: report(ok, build, what))

    def neighbour(wasm):
        build = "WASM" if wasm else "native"
        editor = os.environ.get("SOULEDIT")
        beside = {pathlib.Path(editor) / f"souledit.{'wasm' if wasm else 'soul'}": {}} if editor else {}
        server = Server(wasm, trial="-neighbour", files=trial_neighbour.FILES, beside=beside, examples=["neighbour"])
        trial_neighbour.test(server, player, lambda ok, what: report(ok, build, what), wasm, bool(editor))

    def packs(wasm):
        build = "WASM" if wasm else "native"
        server = Bare(wasm, trial="-packs", files=trial_neighbour.FILES, examples=["neighbour"])
        test_packs(server, player, lambda ok, what: report(ok, build, what))

    def works(wasm):
        build = "WASM" if wasm else "native"
        start = lambda name, files: Server(wasm, trial=f"-{name}", files=files)
        test_works(start, player, lambda ok, what: report(ok, build, what))

    def areas(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-setup", files=files)
        test_setup(start, player, lambda ok, what: report(ok, build, what), wasm)

    def single(wasm):
        build = "WASM" if wasm else "native"
        editor = os.environ.get("SOULEDIT")
        more = {"beside": {pathlib.Path(editor) / f"souledit.{'wasm' if wasm else 'soul'}": {}}} if editor else {"examples": ["neighbour"]}
        start = lambda files: Server(wasm, trial="-single", files=files, **more)
        test_single(start, player, lambda ok, what: report(ok, build, what), bool(editor))

    def admins(wasm):
        build = "WASM" if wasm else "native"
        start = lambda name, files: Server(wasm, trial=f"-{name}", files=files)
        test_admin(start, player, lambda ok, what: report(ok, build, what))

    def clusters(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-clusters", files=files, examples=["neighbour"])
        test_clusters(start, player, lambda ok, what: report(ok, build, what))

    def condense(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-condense", files=files)
        test_condense(start, lambda ok, what: report(ok, build, what))

    def deleted(wasm):
        build = "WASM" if wasm else "native"
        start = lambda name, files: Server(wasm, trial=f"-{name}", files=files)
        test_deleted(start, lambda ok, what: report(ok, build, what))

    def analysis(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-analysis", files=files)
        test_analysis(start, lambda ok, what: report(ok, build, what))

    def chunks(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-chunks", files=files)
        test_chunks(start, player, lambda ok, what: report(ok, build, what))

    def worlds(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-worlds", files=files)
        test_worlds(start, lambda ok, what: report(ok, build, what))

    def identity(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-identity", files=files, examples=["neighbour"])
        test_identity(start, lambda ok, what: report(ok, build, what))

    def templates(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-templates", files=files)
        test_templates(start, lambda ok, what: report(ok, build, what))

    def purge(wasm):
        build = "WASM" if wasm else "native"
        start = lambda name, files: Server(wasm, trial=f"-{name}", files=files)
        test_purge(start, player, lambda ok, what: report(ok, build, what))

    def schematics(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-schematics", files=files)
        test_schematics(start, player, lambda ok, what: report(ok, build, what))

    def imports(wasm):
        build = "WASM" if wasm else "native"
        start = lambda files: Server(wasm, trial="-import", files=files)
        test_import(start, wasm, lambda what: report("ok ", build, what))

    def both_builds(_):
        """One world with either build after the other."""
        test_both_builds(lambda wasm, name, files: Server(wasm, trial=f"-{name}", files=files), lambda ok, what: report(ok, "both", what))

    def one(kind, _, tasks):
        for _, trial in tasks:
            trial(kind.startswith("WASM"))

    trials = [(trial, wasm) for trial in (works, schematics, purge, areas) for wasm in (False, True)]
    if os.environ.get("SOULGUARD"):
        trials += [(together, False), (together, True)]
    if len(builds) == 2:
        trials += [(both_builds, True)]
    trials += [(trial, wasm) for trial in (visits, rights, admins, condense, deleted, analysis, chunks, clusters, worlds, identity, templates, neighbour, packs, single, imports, test_build, test_files) for wasm in (False, True)]
    # Each on servers of its own.
    kinds = {f"{'WASM' if wasm else 'native'} {trial.__name__}": {trial.__name__: trial} for trial, wasm in trials if wasm in builds}
    failed = share_out(kinds, one, TARGET / "server/took-test.json")
    for kind, _, error in failed:
        report("FAILED", f"{kind}:", error)
    if failed:
        sys.exit(1)


AREAS = """[worlds.plotworld]
[worlds.mixed]
plot.size = 20
plot.filling = "stone:3,andesite:1"
road.width = 3
[worlds.wrong.plot]
floor = "stnoe"
[worlds.typo.rood]
width = 5
"""


def try_plot_worlds(server, ask):
    """Makes plot worlds, starts again, and looks at their blocks before and after."""

    def look(world, blocks):
        for (x, y, z), block in blocks.items():
            ask(f"execute in minecraft:{world} if block {x} {y} {z} {block}", "Test passed")

    def load(world, x, z):
        ask(f"execute in minecraft:{world} run forceload add {x} {z} {x + 47} {z + 47}", "force load")
        # Until the last one is there.
        for _ in range(100):
            start = len(server.lines)
            server.process.stdin.write(f"execute in minecraft:{world} if loaded {x + 47} 0 {z + 47}\n")
            server.process.stdin.flush()
            if "Test passed" in server.wait_for(r"Test (passed|failed)", 10, start):
                return
            time.sleep(0.1)
        sys.exit(f"the chunks at {x} {z} in {world} do not come")

    def ground(x, z):
        """Columns of the cell that begins here."""
        plot, wall, road = (x + 4, z + 4), (x + 3, z + 20), (x, z + 20)
        return {
            (at[0], y, at[1]): block
            for at, column in {
                plot: ["bedrock", "stone", "stone", "grass_block", "air"],
                wall: ["bedrock", "stone", "stone", "stone", "stone_slab"],
                road: ["bedrock", "quartz_block", "quartz_block", "quartz_block", "air"],
            }.items()
            for y, block in zip([-64, -63, 61, 62, 63], column)
        }

    # Wrong ground would stay for good, so there is none.
    for name in ("wrong", "typo"):
        ask(f"execute in minecraft:{name} run seed", "Unknown dimension")
    load("plotworld", 0, 0)
    look("plotworld", ground(0, 0))
    ask("execute in minecraft:plotworld if biome 4 62 4 forest", "Test passed")
    ask("execute in minecraft:plotworld run setblock 10 63 10 diamond_block", "Changed the block")
    load("mixed", 0, 0)
    look("mixed", {(1, 63, 5): "stone_slab", (2, 62, 5): "grass_block", (0, 62, 5): "quartz_block"})
    server.stop()
    server.start()
    # Worlds of plugins come a moment after the server is ready.
    server.wait_for("Loaded world plotworld", 20)
    # The world and its old chunks are back, and new ones fit.
    load("plotworld", 0, 0)
    look("plotworld", {**ground(0, 0), (10, 63, 10): "diamond_block"})
    load("plotworld", -490, 490)
    look("plotworld", ground(-490, 490))


def test_build(wasm):
    build = "WASM" if wasm else "native"
    server = Server(wasm, files={"worlds.toml": AREAS})

    def ask(command, pattern):
        report("ok ", build, server.ask(command, pattern))

    version = rf"Version {re.escape(VERSION)}, {build}, on Soulshale \S+ for Minecraft \d"
    for name in ("plot", "soulplots", "plots", "p"):
        ask(f"{name} plugin", version)
    ask("plot version", "https://github.com/hthoene/SoulPlots")
    # A text of the library, and the marked line.
    ask("plot plugin nonsense", "plot plugin nonsense ← here")
    settings = next((server.folder / "plugins").rglob("config.toml")).read_text()
    if "\nop-permissions = false\n" not in settings or '\nname = "#e6b04a"\n' not in settings:
        sys.exit(f"config.toml lacks its defaults:\n{settings}")
    report("ok ", build, server.wait_for(r"worlds\.wrong\.plot\.floor", 5))
    try_plot_worlds(server, ask)
    server.stop()
    report("ok ", build, "stopped")


def test_files(wasm):
    """Files with mistakes, mended and read again while the server runs."""
    build = "WASM" if wasm else "native"
    owner = '{"owner":"00000000-0000-0000-0000-00000000000%d"}'
    good = '{"plots":{"world;1;1":%s}}\n{"plots":{"world;2;1":%s}}\n' % (owner % 1, owner % 2)
    bad = good.replace('"world;2;1"', '"world;2"')
    area = "[worlds.world]\nflags = { pvp = true }\n"
    server = Server(wasm, trial="-files", files={"worlds.toml": area, "plots.log": bad})
    folder = next((server.folder / "plugins").rglob("plots.log")).parent

    def says(command, *patterns):
        start = len(server.lines)
        report("ok ", build, server.ask(command, patterns[0]))
        for pattern in patterns[1:]:
            report("ok ", build, server.wait_for(pattern, 10, start))

    report("ok ", build, server.wait_for(r"plots\.log:2: world;2: .*no name of a plot", 10, 0))
    report("ok ", build, server.wait_for("All areas are closed", 10, 0))
    says("plot reload", "Settings and texts are up to date", r"plots\.log:2: ", "All areas are closed")
    if (folder / "plots.log").read_text() != bad:
        sys.exit("a damaged plots.log was written to")
    # What shapes the ground was written into the section.
    settings = (folder / "worlds.toml").read_text()
    if "size = 42" not in settings or "flags = { pvp = true }" not in settings:
        sys.exit(f"worlds.toml lacks its ground:\n{settings}")
    (folder / "plots.log").write_text(good)
    (folder / "worlds.toml").write_text(settings.replace("pvp = true", 'pvp = "maybe"'))
    says("plot rl", "the old ones stay in force", r"worlds\.toml:\d+: worlds\.world\.flags\.pvp")
    (folder / "worlds.toml").write_text(settings.replace("size = 42", "size = 43"))
    says("plot reload", "Settings and texts are up to date", "ground stays as it is until the next start")
    server.stop()
    server.start()
    report("ok ", build, server.wait_for("2 plots in 1 areas", 10, 0))
    server.stop()


def measure(wasm, commands):
    server = Server(wasm)
    for command in commands:
        server.reset_peak()
        before = server.memory_mb("VmRSS")
        start = len(server.lines)
        server.process.stdin.write(command + "\n")
        server.process.stdin.flush()
        # `tick query` covers the last 100 ticks, so they shall all be ticks after the command.
        time.sleep(5.5)
        for line in server.lines[start:]:
            print("   ", line)
        ticks = server.ask("tick query", r"[Pp]ercentiles")
        print(f"{command}: {ticks.split(': ', 1)[1]}")
        print(f"{command}: peak memory {server.memory_mb('VmHWM')} MiB, {before} MiB before", flush=True)
    server.stop()


def main():
    match sys.argv[1:]:
        case ["run" | "test" | "tricks" | "trim" | "landscape" | "untouched" | "costs" | "measure" as mode, *rest]:
            wasm = "--wasm" in rest
            commands = [a for a in rest if a not in ("--native", "--wasm")]
        case _:
            sys.exit(__doc__)
    builds = [name == "--wasm" for name in ("--native", "--wasm") if name in rest] or ([False] if WASM_WAITS else [False, True])
    # Once for all servers that start side by side, and before the build takes its time.
    server_program()
    if not os.environ.get("SKIP_BUILD"):
        both = mode in ("test", "tricks", "trim", "untouched") and "--native" not in rest and not wasm
        # `landscape` and `costs` need the generator of the native build.
        only = [] if both else ["--wasm" if wasm else "--native"]
        subprocess.run([ROOT / "scripts/package.sh", *only], check=True)
        subprocess.run(["cargo", "build", "--locked", "-p", ID, "--examples"], check=True, cwd=ROOT)
    if mode == "run":
        Server(wasm, console=True).process.wait()
    elif mode == "test":
        # Players get what they may do from a plugin, as on other servers.
        Server.everywhere = ("rights",)
        test(builds)
    elif mode == "tricks":
        start = lambda wasm, name, files, neighbour: Server(wasm, trial=name, files=files, examples=[neighbour])
        try_tricks(start, CACHE, ROOT, builds, commands)
    elif mode == "trim":
        for wasm in builds:
            build = "WASM" if wasm else "native"
            test_trim(lambda name, files: Server(wasm, trial=f"-{name}", files=files), lambda ok, what: report(ok, build, what))
    elif mode == "landscape":
        test_landscape(lambda name, files, more: Server(False, trial=f"-{name}", files=files, properties=more), tester.build(ROOT, CACHE) / "player", report, commands)
    elif mode == "untouched":
        editor = os.environ.get("SOULEDIT")
        program = tester.build(ROOT, CACHE) / "player"
        for wasm in builds:
            build = "WASM" if wasm else "native"
            beside = {pathlib.Path(editor) / f"souledit.{'wasm' if wasm else 'soul'}": {}} if editor else {}
            start = lambda name, files: Server(wasm, trial=f"-{name}", files=files, beside=beside)
            test_untouched(start, program, lambda ok, what: report(ok, build, what), bool(editor))
    elif mode == "costs":
        start = lambda name, files, **more: Server(False, trial=name, files=files, **more)
        measurements.measure(start, CACHE, ROOT, commands)
    else:
        measure(wasm, commands)


if __name__ == "__main__":
    main()
