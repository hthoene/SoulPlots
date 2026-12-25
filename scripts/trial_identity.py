"""Plots go by the name of a world. With `new_world_starts_empty` a new world under an old name
begins without any, and the old one finds its own again. Part of `server.py test`, on a server of its own."""

import json
import shutil
import time

NAME, OWN = "mine", "mine:yard"
MAIN = "world:yard"
OWNER = "00000000-0000-0000-0000-00000000000"
OTHER = "This is another world than before with the same name. The plots of the old one"
KEEPS = f"{NAME}: This is another world than before with the same name. It keeps the plots of {OWN}"
STARTS_EMPTY = "new_world_starts_empty = {}"
SECTION = """[worlds."{}"]
plot = {{ size = 40, height = 62 }}
road = {{ width = 4, height = 62 }}
wall.height = 62
generator = {{ type = "partial", min = "1;1", max = "2;2" }}
"""
FILES = {
    "config.toml": 'op-permissions = true\n[messages]\nrepeat-after-ms = 0\nprefix = ""\n',
    "worlds.toml": SECTION.format(OWN) + SECTION.format(MAIN),
    # As the published version leaves it: nothing says whose the plots are.
    "plots.log": json.dumps({"plots": {f"{area};1;1": {"owner": OWNER + "1"} for area in (OWN, MAIN)}}) + "\n",
}
IDENTITY = ("data/paper/metadata.dat", "uid.dat")


def test_identity(new_server, report):
    """`new_server` starts one with these files and the other plugin."""
    server = new_server(FILES)
    main = server.folder / "world"
    folder = main / "dimensions/minecraft" / NAME
    home = next((server.folder / "plugins").rglob("plots.log")).parent

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    def owners(area):
        """The last character of each owner."""
        start = len(server.lines)
        server.say("plot database export")
        line = server.wait_for(r"exports/\S+\.json", 20, start)
        file = home / line[line.index("exports/") :].split(".json")[0]
        plots = json.loads(file.with_name(file.name + ".json").read_text())["plots"]
        return sorted(plot["owner"][-1] for name, plot in plots.items() if name.startswith(area + ";"))

    def has(area, *wanted):
        """An area is exchanged in the background."""
        end = time.monotonic() + 10
        while (found := owners(area)) != list(wanted):
            if time.monotonic() > end:
                raise ValueError(f"{area}: {found} in place of {wanted}")
            time.sleep(0.3)
        report("ok ", f"{area}: {wanted or 'no plots'}")

    def comes(is_other):
        start = len(server.lines)
        server.ask(f"neighbour create {NAME}", "created")
        server.wait_for(rf"Loaded world {NAME}\b", 20, start)
        if is_other:
            server.wait_for(f"{OWN}: ({OTHER}|The plots of this world are back)", 20, start)

    def goes(to=None):
        # The server refuses while a plot's walls are still being changed there.
        end = time.monotonic() + 20
        while "Cannot" in server.ask(f"neighbour unload {NAME}", rf"Unloaded world {NAME}\b|Cannot unload", 20):
            if time.monotonic() > end:
                raise ValueError(f"{NAME} cannot be unloaded")
            time.sleep(0.3)
        if to:
            shutil.move(folder, server.folder / to)

    def aside(area):
        """What the console names."""
        return [line for line in server.lines if f"{area}: {OTHER}" in line]

    def kept():
        """How often the console has said that the plots stay."""
        return sum(KEEPS in line for line in server.lines)

    def starts_empty(is_on):
        config = home / "config.toml"
        text = config.read_text()
        old, new = STARTS_EMPTY.format(str(not is_on).lower()), STARTS_EMPTY.format(str(is_on).lower())
        config.write_text(text.replace(old, new) if old in text else f"{text}\n[area-defaults]\n{new}\n")
        server.ask("plot reload", "up to date", 20)

    comes(False)
    has(OWN, "1")

    # As shipped, plots stay with the name; the console says so once, not for each world.
    for number in range(2):
        goes(f"shipped-{number}")
        comes(False)
        has(OWN, "1")
        check(kept() == 1, "the console says once that the plots stay")
    check(not aside(OWN), "nothing is put aside")

    starts_empty(True)
    goes("first")
    comes(True)
    has(OWN)
    check(len(aside(OWN)) == 1 and "/plot takeback" in aside(OWN)[0], "the console names the command")
    server.ask(f"plot {OWN};2;2 setowner {OWNER}2", "owner|belongs", 20)
    has(OWN, "2")

    # The second one has plots now that are put aside in turn.
    goes("second")
    shutil.move(server.folder / "first", folder)
    comes(True)
    has(OWN, "1")

    # Without its identity, as some ways of copying leave it.
    goes()
    for file in IDENTITY:
        (folder / file).unlink(missing_ok=True)
    comes(True)
    has(OWN)

    # Switched off again: nothing comes back by itself, and nothing is lost.
    starts_empty(False)
    goes("shipped-2")
    comes(False)
    has(OWN)
    server.ask(f"plot takeback {OWN}", f"{OWN} has the plots of .* again", 20)
    has(OWN, "1")
    starts_empty(True)
    server.stop()

    # The first world of the server is there before the plots are read.
    shutil.move(folder, server.folder / "kept")
    shutil.move(main, server.folder / "old")
    server.start()
    has(MAIN)
    shutil.move(server.folder / "kept", folder)
    comes(False)
    has(OWN, "1")
    server.stop()
    shutil.rmtree(main)
    shutil.move(server.folder / "old", main)
    server.start()
    has(MAIN, "1")
    check(any(f"{MAIN}: The plots of this world are back" in line for line in server.lines), "the console says so")

    # A damaged file closes all areas; nothing is given away before it is mended.
    server.stop()
    log = home / "plots.log"
    whole = log.read_bytes()
    log.write_bytes(b"damaged\n" + whole)
    server.start()
    server.wait_for("All areas are closed", 20)
    check(log.read_bytes().endswith(whole), "a damaged file stays as it is")
    log.write_bytes(whole)
    server.ask("plot reload", "up to date", 20)
    has(MAIN, "1")
    server.stop()
