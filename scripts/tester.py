"""The player and the other plugin of the server tests, and SoulGuard's cases of known tricks. All of
them are in SoulGuard's repository and are taken from the commit below.
"""

import os
import pathlib
import subprocess

REV = "23c85d1bf3b60abdb9506567e78c9f14a204d7b7"


def source(cache):
    """The folder of SoulGuard at that commit, fetched once. SOULGUARD_SOURCE names another one."""
    if given := os.environ.get("SOULGUARD_SOURCE"):
        return pathlib.Path(given)
    folder = cache / f"soulguard-{REV}"
    if not folder.exists():
        cache.mkdir(parents=True, exist_ok=True)
        part = folder.with_suffix(f".{os.getpid()}")
        address = "https://github.com/hthoene/SoulGuard"
        subprocess.run(["git", "clone", "--quiet", "--no-checkout", address, part], check=True)
        subprocess.run(["git", "-C", part, "checkout", "--quiet", REV], check=True)
        part.rename(folder)
    return folder


def build(root, cache):
    """The folder with `player` and `libneighbour.so`, built once."""
    folder = source(cache)
    target = folder / "tester"
    command = f"cargo build --quiet --locked --manifest-path {folder / "scripts/tester/Cargo.toml"} --target-dir {target}"
    subprocess.run(["bash", "-c", f". {root}/scripts/env.sh && {command}"], check=True)
    return target / "debug"
