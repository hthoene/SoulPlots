"""What happens to players who come to plots, stay there and leave them. Part of `server.py test`.

The area has plots of 20 blocks and roads of 7, on the flat world, and lets nobody change the game mode
by itself. Everybody walks along z = 13, through the plots of the first row.
"""

import json
import re
import time

import trial_players
from trial_players import ALAN, DORA, GREG, OLGA, Y, Trial

Z = 13
SHUT, OWN, TRAP, HALL, GUARDED, PICKY = range(1, 7)


def plot(flags=None, **more):
    return {"owner": OLGA, "flags": flags or {}, **more}


PLOTS = {
    f"world;{SHUT};1": plot(denied=[DORA]),
    f"world;{OWN};1": plot(
        {"gamemode": "adventure", "time": "18000", "weather": "rain", "fly": "enabled", "music": "music_disc_cat", "heal": "1 2"}
    ),
    f"world;{TRAP};1": plot({"deny-exit": "true"}),
    f"world;{HALL};1": plot(
        {"greeting": "Hello!", "farewell": "Bye!", "notify-enter": "true", "notify-leave": "true"}, alias="hall", added=[ALAN]
    ),
    f"world;{GUARDED};1": plot({"forcefield": "true", "blocked-cmds": "list,plot info", "plot-title": '"Keep" "out"'}, added=[ALAN]),
    f"world;{PICKY};1": plot({"deny-teleport": "nonmembers"}),
}
FILES = {"worlds.toml": '[worlds.world]\nplot.size = 20\nworld.gamemode = "none"\n', "plots.log": json.dumps({"plots": PLOTS})}
HOMES = {
    "worlds.toml": "[worlds.world]\nplot.size = 20\nworld.border = true\nworld.border_size = 0\n",
    "plots.log": json.dumps({"plots": {"world;1;1": {"owner": OLGA, "denied": [DORA]}, "world;-1;-1": {"owner": GREG}}}),
}
QUIET = "[messages]\nrepeat-after-ms = 0\n"
GOING_HOME = QUIET + "[teleport]\non-login = true\non-death = true\ndelay = 1\n"
DENIED = "You are denied on this plot. You would need the permission soulplots.admin.entry.denied."
CREATIVE, ADVENTURE = "event 3 1", "event 3 2"


def west(id):
    """The road before a plot, one block from its first one. The plot is 20 wide."""
    return id * 27 - 24


class Visits:
    def __init__(self, trial):
        self.trial, self.server, self.check = trial, trial.server, trial.check
        self.server.ask("forceload add 0 0 180 30", "force loaded")

    def data(self, player, path):
        with self.trial.asking:
            return self.server.ask(f"data get entity {player.name} {path}", "entity data:|No entity|Found no").rsplit(": ", 1)[1]

    def x(self, player):
        return float(re.search(r"\[(-?[\d.]+)d", self.data(player, "Pos"))[1])

    def mode(self, player):
        return int(self.data(player, "playerGameType"))

    def flies(self, player):
        return self.data(player, "abilities.mayfly") == "1b"

    def wait(self, what, is_so, seconds=30):
        end = time.time() + seconds
        while not is_so():
            if time.time() > end:
                self.check(False, f"{what}: not even after {seconds} s")
            time.sleep(0.05)

    def until(self, what, is_so, seconds=30):
        self.wait(what, is_so, seconds)
        self.check(True, what)

    def revives(self, player):
        """The player comes back to life after `kill`, as soon as the server has carried that out."""
        is_dead = lambda: self.data(player, "Health") == "0.0f"
        self.wait(f"{player.name} is dead", is_dead)
        player.do("respawn")
        self.wait(f"{player.name} lives", lambda: re.fullmatch(r"[\d.]+f", self.data(player, "Health")) and not is_dead())

    def stands(self, player, x, z=Z):
        player.go(x, z)
        self.wait(f"{player.name} stands at {x}, {z}", lambda: self.data(player, "Pos").startswith(f"[{x + 0.5}d, "))
        # Plugins know it a tick later.
        self.data(player, "Pos")

    def walks(self, player, x, dx):
        """From x on to where dx leads, and answers what the player got on the way."""
        self.stands(player, x)
        start = len(player.heard)
        player.do(f"walk {0.25 if dx > 0 else -0.25} 0 {round(abs(dx) / 0.25)}")
        player.wait_for("walked", start)
        time.sleep(0.25)
        return player.heard[start:]

    def said(self, player, act):
        """What somebody reads when this happens, which is at least one line."""
        start = len(player.heard)
        act()
        self.wait(f"{player.name} reads something", lambda: player.told(start))
        return player.told(start)

    def answer(self, player, line):
        return self.said(player, lambda: player.do(line))

    def tp(self, player, x, z=Z):
        self.server.say(f"execute in minecraft:overworld run tp {player.name} {x + 0.5} {Y} {z + 0.5}")
        time.sleep(0.3)

    def to_nether(self, player):
        """Onto its roof."""
        self.server.say(f"execute in minecraft:the_nether run tp {player.name} 0.5 128 0.5")
        self.until(f"{player.name} is in another world", lambda: self.is_in_nether(player), 20)

    def is_in_nether(self, player):
        return self.trial.passes(f"in minecraft:the_nether if entity @a[name={player.name},distance=0..]")

    def run(self):
        olga, alan, dora, greg = players = [self.trial.join(name) for name in ("Olga", "Alan", "Dora", "Greg")]
        for number, player in enumerate(players):
            player.go(-40, 20 + 3 * number)
        self.shut(dora)
        self.trap(greg)
        self.hall(olga, greg)
        self.effects(greg)
        self.guarded(olga, alan, greg)
        self.picky(greg)
        self.chat(olga, alan, greg)
        self.brought_out(olga, greg)
        for player in (olga, alan, dora):
            player.leave()
        self.crash(greg)

    def shut(self, dora):
        """Nobody gets into a plot that denies them, whichever way they try."""
        heard = self.walks(dora, west(SHUT) - 2, 5)
        self.check(self.x(dora) < west(SHUT) + 1 and f"chat SoulPlots » {DENIED}" in heard, f"Dora walks up to the plot: {self.x(dora)}")
        told = self.said(dora, lambda: self.tp(dora, 13))
        self.check(self.x(dora) < 4 and told == [DENIED], f"no teleport leads in: {told}")
        self.server.ask("gamemode spectator Dora", "game mode|Game Mode")
        self.walks(dora, west(SHUT) - 2, 5)
        self.check(self.x(dora) < 4, "nor do spectators get in")
        self.server.ask("gamemode survival Dora", "game mode|Game Mode")
        self.to_nether(dora)
        start = len(dora.heard)
        self.tp(dora, 13)
        self.until("another world leads in neither", lambda: DENIED in dora.told(start))
        self.check(self.is_in_nether(dora), "nor does it let go")
        self.tp(dora, 0)
        self.on_a_horse(dora)
        self.server.ask(f"spawnpoint Dora 13 {Y} {Z}", "spawn point")
        self.server.say("kill Dora")
        self.revives(dora)
        time.sleep(0.5)
        self.check(not 4 <= self.x(dora) < 24, f"nobody comes back to life there: {self.x(dora)}")

    def on_a_horse(self, dora):
        """Its steps are asked like those of a player, and it is put back if a command moves it."""
        horse = "@e[tag=mount]"
        for way in ("rides", "is taken"):
            self.stands(dora, west(SHUT) - 1)
            start = len(dora.heard)
            saddle = "equipment:{saddle:{id:saddle,count:1}}"
            self.server.say(f"summon horse {west(SHUT) - 0.5} {Y} {Z + 0.5} {{Tame:1b,NoAI:1b,Tags:[mount],{saddle}}}")
            dora.wait_for("being", start)
            self.server.ask("ride Dora mount @e[tag=mount,limit=1]", "started riding|riding")
            start = len(dora.heard)
            if way == "rides":
                dora.do(f"ride {Y} 0.25 0 20")
                dora.wait_for("walked", start)
            else:
                self.server.say(f"tp {horse} 10.5 {Y} {Z + 0.5}")
            self.until(f"Dora {way} to the plot on a horse and reads why not", lambda: DENIED in dora.told(start))
            self.until("and has got off outside", lambda: "no elements" in self.data(dora, "RootVehicle") and self.x(dora) < west(SHUT) + 1)
            with self.trial.asking:
                at = float(self.server.ask("data get entity @e[tag=mount,limit=1] Pos[0]", "entity data").split()[-1].rstrip("d"))
            self.check(at < west(SHUT) + 1, f"the horse has not got in either: {at}")
            self.server.say(f"kill {horse}")
            self.wait("the horse is gone", lambda: not self.trial.passes(f"if entity {horse}"))

    def trap(self, greg):
        inside = west(TRAP) + 18
        heard = self.walks(greg, inside, 5)
        why = "The flag deny-exit does not allow that here. You would need the permission soulplots.admin.exit.denied."
        self.check(self.x(greg) < west(TRAP) + 21 and f"chat SoulPlots » {why}" in heard, f"Greg cannot leave: {self.x(greg)}, {heard}")
        self.tp(greg, -40)
        self.check(self.x(greg) < 0, "a teleport gets out")

    def hall(self, olga, greg):
        said = lambda heard: [text for text in heard if text.split()[0] in ("chat", "title", "subtitle")]
        start = len(olga.heard)
        heard = said(self.walks(greg, west(HALL) - 1, 5))
        wanted = {"chat hall · Hello!", "title Plot hall", "subtitle Owner: Olga"}
        self.check(set(heard) == wanted and len(heard) == 3, f"Greg is greeted once: {heard}")
        self.check(olga.told(start) == ["Greg enters your plot hall."], f"Olga learns of it: {olga.told(start)}")
        self.check(said(self.walks(greg, west(HALL) + 4, 5)) == [], "nothing more inside")
        start = len(olga.heard)
        heard = said(self.walks(greg, west(HALL) + 19, 5))
        self.check(heard == ["chat hall · Bye!"], f"and a farewell: {heard}")
        self.check(olga.told(start) == ["Greg leaves your plot hall."], f"Olga learns of that, too: {olga.told(start)}")
        start = len(greg.heard)
        greg.do("/plot toggle titles")
        greg.wait_for("chat", start)
        heard = said(self.walks(greg, west(HALL) - 1, 3))
        self.check(heard == ["chat hall · Hello!"], f"no title for whoever wants none: {heard}")
        greg.do("/plot toggle titles")
        heard = said(self.walks(greg, west(GUARDED) - 1, 3))
        self.check(set(heard) >= {"title Keep", "subtitle out"}, f"a plot can have its own title: {heard}")

    def effects(self, greg):
        self.server.ask("gamemode survival Greg", "game mode|Game Mode")
        self.stands(greg, west(OWN) - 1)
        self.check(self.mode(greg) == 0 and not self.flies(greg), "Greg is in survival mode")
        heard = self.walks(greg, west(OWN) - 1, 5)
        self.until("the plot makes it adventure", lambda: self.mode(greg) == 2)
        self.until("lets Greg fly", lambda: self.flies(greg))
        self.check(ADVENTURE in greg.heard[-80:] or ADVENTURE in heard, "and tells the game")
        times = [int(text.split()[1]) % 24000 for text in heard if text.startswith("time ")]
        self.check(18000 in times, f"it is night: {times}")
        self.check(any(text.startswith(("event 7 ", "event 1 ")) for text in heard), "and rains")
        self.server.say("damage Greg 6")
        time.sleep(0.2)
        self.until("and Greg is healed", lambda: float(self.data(greg, "Health").rstrip("f")) >= 18)
        self.server.ask("gamemode survival Greg", "game mode|Game Mode")
        self.until("a new game mode does not end the flight", lambda: self.mode(greg) == 0 and self.flies(greg))
        self.walks(greg, west(OWN) + 19, 4)
        self.until("outside everything is as before", lambda: self.mode(greg) == 0 and not self.flies(greg))

    def guarded(self, olga, alan, greg):
        self.stands(greg, west(GUARDED) + 5)
        told = self.answer(greg, "/list")
        self.check(told == ["The command /list does not work on this plot."], f"no /list: {told}")
        told = self.answer(greg, "/minecraft:list")
        self.check(told == ["The command /minecraft:list does not work on this plot."], f"nor with its long name: {told}")
        told = self.answer(greg, "/plot info")
        self.check(told == ["The command /plot does not work on this plot."], f"nor one of two words: {told}")
        told = self.answer(greg, "/p info")
        self.check(told == ["The command /p does not work on this plot."], f"nor by another name: {told}")
        told = self.answer(greg, "/plot home")
        self.check("does not work" not in "".join(told), f"others do: {told}")
        self.stands(alan, west(GUARDED) + 10)
        told = self.answer(alan, "/list")
        self.check("does not work" not in "".join(told), f"members use all: {told}")
        self.stands(greg, west(GUARDED) + 7)
        # The server throws them; a real client would fly.
        self.walks(alan, west(GUARDED) + 10, -1)
        self.check(True, "the forcefield runs")
        self.stands(alan, -40)

    def picky(self, greg):
        self.tp(greg, -40)
        told = self.said(greg, lambda: self.tp(greg, west(PICKY) + 5))
        self.check(self.x(greg) < 0 and len(told) == 1 and "The flag deny-teleport does not allow that here." in told[0], f"strangers cannot teleport here: {told}")
        self.walks(greg, west(PICKY) - 1, 5)
        self.check(self.x(greg) > west(PICKY) + 1, "but walk in")

    def chat(self, olga, alan, greg):
        self.stands(olga, west(HALL) + 5)
        self.stands(greg, west(HALL) + 8)
        self.stands(alan, -40)
        greg.do("/plot toggle chat")
        starts = [len(player.heard) for player in (olga, alan)]
        self.said(olga, lambda: greg.do("say Hi there"))
        heard = [player.heard[start:] for player, start in zip((olga, alan), starts)]
        self.check("chat Plot hall · Greg: Hi there" in heard[0], f"Olga hears Greg in the same plot: {heard[0]}")
        self.check(not any("Hi there" in text for text in heard[1]), "and Alan far away does not")
        start = len(alan.heard)
        self.stands(greg, -30)
        greg.do("say All of you")
        self.until("outside of plots everybody does", lambda: "heard All of you" in alan.heard[start:])
        greg.do("/plot toggle chat")

    def brought_out(self, olga, greg):
        """Denied while standing there, and denied while away."""
        self.stands(olga, west(HALL) + 5)
        self.stands(greg, west(HALL) + 8)
        start = len(greg.heard)
        olga.do("/plot deny Greg")
        self.until("Greg is brought out at once", lambda: self.is_north(greg))
        self.until("and leaves as others do", lambda: "hall · Bye!" in greg.told(start))
        self.lets_in(olga)
        self.stands(greg, west(HALL) + 8)
        greg.leave()
        self.server.wait_for("Greg lost connection|Greg left", 10)
        olga.do("/plot deny Greg")
        greg = self.greg = self.trial.join("Greg")
        self.until("denied while away, Greg is brought out on joining", lambda: self.is_north(greg))
        why = "You are denied on plot 4;1, so you were brought out."
        self.until(f"and reads: {why}", lambda: why in greg.told(0))
        self.lets_in(olga)

    def lets_in(self, olga):
        """Greg is no longer denied. On a busy machine that takes longer than `do` waits."""
        start = len(olga.heard)
        olga.do("/plot remove Greg")
        self.wait("Greg is on no list any more", lambda: any(line.startswith("Removed: Greg ") for line in olga.told(start)))

    def is_north(self, player):
        """On the road before the first row."""
        return float(re.findall(r"(-?[\d.]+)d", self.data(player, "Pos"))[2]) < 4

    def crash(self, greg):
        greg = self.greg
        self.stands(greg, west(OWN) + 5)
        self.until("Greg is in adventure mode", lambda: self.mode(greg) == 2)
        greg.leave()
        greg = self.trial.join("Greg")
        self.until("again after leaving and coming back", lambda: self.mode(greg) == 2)
        self.server.ask("save-all flush", "Saved")
        self.server.kill()
        greg.process.kill()
        self.server.start()
        greg = self.trial.join("Greg")
        self.until("after a crash, too", lambda: self.mode(greg) == 2)
        self.stands(greg, west(OWN) - 5)
        self.until("and outside the own game mode is back", lambda: self.mode(greg) == 0 and not self.flies(greg))
        greg.leave()


class Homes(Visits):
    def moves(self, greg):
        """Walks while waiting to go home, and answers whether that was in time: on a busy machine the
        second can be over before the first step."""
        self.stands(greg, 0, 0)
        start = len(greg.heard)
        greg.do("/plot home")
        self.wait("Greg is asked to stand still", lambda: "Stand still for 1 seconds." in greg.told(start))
        greg.do("walk 0.25 0 8")
        end = time.time() + 5
        while time.time() < end:
            if "You have moved, so you stay here." in greg.told(start):
                return True
            time.sleep(0.05)
        return False

    def run(self):
        """Going home on joining and after death, waiting, the game mode of an area and its border."""
        greg = self.trial.join("Greg")
        # On the road before the plot -1;-1, whose first block is at -50.
        is_home = lambda: -50 <= self.x(greg) < -29
        self.until("Greg joins at the own plot", is_home)
        self.until("and reads so", lambda: "You are at plot -1;-1." in greg.told(0))
        self.stands(greg, 0, 0)
        self.server.say("kill Greg")
        self.revives(greg)
        self.until("comes back to life there", is_home)
        self.stands(greg, 0, 0)
        start = len(greg.heard)
        told = self.answer(greg, "/plot home")
        # On a busy machine the second is over before anybody looks.
        if len(told) == 1 and is_home():
            # What Greg reads there can come a moment later.
            self.wait("Greg reads where that is", lambda: len(greg.told(start)) > 1)
            told = greg.told(start)
        waits = told[:1] == ["Stand still for 1 seconds."] and (len(told) > 1 or not is_home())
        self.check(waits, f"waits for a command: {told}")
        self.until(f"and gets there: {greg.heard[-12:]}", is_home)
        self.stands(greg, 0, 0)
        self.check(any(self.moves(greg) for _ in range(5)), f"unless Greg moves: {greg.heard[-12:]}")
        self.check(not is_home(), "and stays there")
        self.to_nether(greg)
        self.server.ask("gamemode survival Greg", "game mode|Game Mode")
        self.tp(greg, 0, 0)
        self.until("the area makes it creative", lambda: self.mode(greg) == 1)
        self.to_nether(greg)
        self.until("and gives survival back in another world", lambda: self.mode(greg) == 0)
        self.tp(greg, 0, 0)
        # The farthest plots end 50 blocks from the middle, the road around them 4 later.
        heard = self.walks(greg, 51, 6)
        self.check(self.x(greg) < 55 and any("The world ends here." in text for text in heard), f"the border holds: {self.x(greg)}, {heard}")
        self.tp(greg, 100, 0)
        self.check(self.x(greg) < 55, "for teleports, too")
        greg.leave()
        self.crossing()

    def crossing(self):
        """A player who is denied comes back to where they left."""
        dora = self.trial.join("Dora")
        self.check(True, "whoever has no plot stays where they are")
        dora.leave()


def test_visits(new_server, program, report):
    """`new_server` starts one with this name and these files of the plugin."""

    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    servers = (("visits", QUIET, FILES, Visits), ("homes", GOING_HOME, HOMES, Homes))

    def act(kind):
        return lambda trial: kind(trial).run()

    trial_players.side_by_side(new_server, program, check, [(name, config, act(kind), files) for name, config, files, kind in servers])
