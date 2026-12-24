#!/usr/bin/env python3
"""A real Soulshale server with this plugin, in a new world below target/server.

usage: server.py run [--wasm]                     starts it with its console; `stop` ends it
       server.py test                             tries both builds: commands, permissions, settings,
                                                  and what players may do on a fixed plot area
       server.py measure [--wasm] <command>...    tick time and peak memory after each command

Builds the packages first; SKIP_BUILD=1 uses those in dist/. For `test` they have to be built with
SOULPLOTS_TRIAL_AREA=1: such a package is for nothing else. By starting the server you accept
Minecraft's EULA (https://aka.ms/MinecraftEULA). `measure` needs Linux.
"""

import hashlib
import os
import pathlib
import platform
import re
import shutil
import socket
import subprocess
import sys
import threading
import time
import urllib.request

from project import ID, ROOT, TARGET, VERSION
from trial_players import build_player, test_players

RELEASE = "0.1.0-beta.38"
GAME = "26.4.1"
BUILDS = {
    ("Linux", "x86_64"): ("linux-x86_64-gnu", "78e7d2655be1fef3c818e6fc2bd46ef2bbe79017ffcf3e46d3c57d852f47c794"),
    ("Linux", "aarch64"): ("linux-aarch64-gnu", "c17682c8733aabc289bcf90e5707ea86117adbb1605c4ee612c14fe5589a940d"),
    ("Darwin", "arm64"): ("macos-aarch64", "219840ec99b83aadb9e14a4ed849e4f6aa0d8fb475e22e148f2ab4fb5704f4af"),
    ("Darwin", "x86_64"): ("macos-x86_64", "b15ce6844fac11d5383725cf748d1a32e534264d622d293aeea3788ffdf4a812"),
}
SETTINGS = """online-mode=false
level-type=minecraft\\:flat
level-seed=1
gamemode=creative
allow-flight=true
spawn-protection=0
spawn-monsters=false
max-tick-time=-1
pause-when-empty-seconds=-1
"""
CACHE = pathlib.Path(os.environ.get("XDG_CACHE_HOME") or pathlib.Path.home() / ".cache") / "soulshale-plugin-tools"
START_SECONDS = 120
STOP_SECONDS = 60


def server_program():
    """The pinned release, downloaded once and checked."""
    key = (platform.system(), platform.machine())
    if key not in BUILDS:
        sys.exit(f"no server build for {key}")
    build, sha256 = BUILDS[key]
    name = f"soulshale-{RELEASE}-mc{GAME}-{build}"
    program = CACHE / name
    if not program.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        url = f"https://github.com/hthoene/soulshale/releases/download/v{RELEASE}%2Bmc{GAME}/{name}"
        print(f"downloading {url}", flush=True)
        with urllib.request.urlopen(url) as answer:
            content = answer.read()
        if hashlib.sha256(content).hexdigest() != sha256:
            sys.exit(f"{name}: the download has another SHA-256 than expected")
        part = program.with_suffix(f".{os.getpid()}")
        part.write_bytes(content)
        part.chmod(0o755)
        part.replace(program)
    return program


class Server:
    """A running server; its console output is kept in console.log and in `lines`."""

    def __init__(self, wasm, console=False, trial="", config=""):
        """Servers side by side are a `trial` each. `config` is the plugin's config.toml."""
        kind = ("wasm" if wasm else "native") + trial
        self.folder = TARGET / "server" / kind
        # Minecraft's data stays unpacked for the next start, everything else is new.
        for entry in self.folder.glob("*"):
            if entry.name != "cache":
                shutil.rmtree(entry) if entry.is_dir() else entry.unlink()
        plugins = self.folder / "plugins" / "wasm" if wasm else self.folder / "plugins"
        plugins.mkdir(parents=True)
        shutil.copy(ROOT / "dist" / f"{ID}.{'wasm' if wasm else 'soul'}", plugins)
        if config:
            (plugins / ID).mkdir()
            (plugins / ID / "config.toml").write_text(config)
        if wasm:
            # Without it other plugins get no answers.
            (plugins / "permissions.toml").write_text(f'[grants]\n{ID} = ["services.provide"]\n')
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            self.port = 25565 if console else free.getsockname()[1]
        (self.folder / "eula.txt").write_text("eula=true\n")
        (self.folder / "server.properties").write_text(f"server-port={self.port}\n{SETTINGS}")
        self.lines = []
        self.news = threading.Condition()
        self.process = subprocess.Popen(
            [server_program()],
            cwd=self.folder,
            stdin=None if console else subprocess.PIPE,
            stdout=None if console else subprocess.PIPE,
            stderr=None if console else subprocess.STDOUT,
            text=True,
            errors="replace",
        )
        if not console:
            threading.Thread(target=self.read, daemon=True).start()
            self.wait_for(r"Done \(", START_SECONDS)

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
            if self.news.wait_for(find, seconds):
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

    def memory_mb(self, field):
        status = pathlib.Path(f"/proc/{self.process.pid}/status").read_text()
        return int(re.search(rf"{field}:\s+(\d+)", status)[1]) // 1024

    def reset_peak(self):
        pathlib.Path(f"/proc/{self.process.pid}/clear_refs").write_text("5")


def report(*words):
    # In one piece, since both builds are tried at the same time.
    sys.stdout.write(" ".join(str(word) for word in words) + "\n")
    sys.stdout.flush()


def test():
    # Side by side: most of the time is the start of the servers.
    failed = []
    player = build_player(ROOT, CACHE, TARGET)

    def rights(wasm):
        build = "WASM" if wasm else "native"
        start = lambda name, config: Server(wasm, trial=f"-{name}", config=config)
        test_players(start, player, lambda ok, what: report(ok, build, what))

    def one(trial, wasm):
        try:
            trial(wasm)
        except (SystemExit, Exception) as end:
            failed.append(end)
            report("FAILED", "WASM:" if wasm else "native:", end)

    trials = [(trial, wasm) for trial in (test_build, rights) for wasm in (False, True)]
    threads = [threading.Thread(target=one, args=trial) for trial in trials]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if failed:
        sys.exit(1)


def test_build(wasm):
    build = "WASM" if wasm else "native"
    server = Server(wasm)

    def ask(command, pattern):
        report("ok ", build, server.ask(command, pattern))

    version = rf"SoulPlots {re.escape(VERSION)} \({build}\) on Soulshale {re.escape(RELEASE)} for Minecraft {GAME}"
    for name in ("plot", "soulplots", "plots", "p", "plotsquared", "p2", "ps", "2", "plotme"):
        ask(f"{name} plugin", version)
    ask("plot version", "https://github.com/hthoene/SoulPlots")
    # A text of the library, and the marked line.
    ask("plot plugin nonsense", "plot plugin nonsense ← here")
    settings = next((server.folder / "plugins").rglob("config.toml")).read_text()
    if "\nop-permissions = false\n" not in settings or '\ndone = "dark_aqua"\n' not in settings:
        sys.exit(f"config.toml lacks its defaults:\n{settings}")
    server.stop()
    report("ok ", build, "stopped")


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
        case ["run" | "test" | "measure" as mode, *rest]:
            wasm = "--wasm" in rest
            commands = [a for a in rest if a != "--wasm"]
        case _:
            sys.exit(__doc__)
    if not os.environ.get("SKIP_BUILD"):
        only = [] if mode == "test" else ["--wasm" if wasm else "--native"]
        area = {"SOULPLOTS_TRIAL_AREA": "1"} if mode == "test" else {}
        subprocess.run([ROOT / "scripts/package.sh", *only], check=True, env={**os.environ, **area})
    if mode == "run":
        Server(wasm, console=True).process.wait()
    elif mode == "test":
        test()
    else:
        measure(wasm, commands)


if __name__ == "__main__":
    main()
