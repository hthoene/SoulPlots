"""The commands of plots, typed by an owner, a member, a stranger and an admin on a real server. Part of
`server.py test`. The area is that of crates/soulplots/src/trial.rs, and so are the permissions."""

import re

SECONDS = 20

# Where the players begin: far from what they are taken to.
FAR = (400, 400)
NOT_YOURS = "Plot 1;1 is not yours. You would need the permission soulplots.admin.command.{}."


class Commands:
    def __init__(self, trial):
        self.trial, self.server, self.check = trial, trial.server, trial.check

    def types(self, player, line, *wanted):
        """Types a command. `wanted` are patterns, one for each line of the answer."""
        start = len(player.heard)
        player.do(f"/plot {line}")
        chat = lambda: [l[5:] for l in player.heard[start:] if l.startswith("chat ") and "chat.type.admin" not in l]
        with player.news:
            player.news.wait_for(lambda: len(chat()) >= len(wanted), SECONDS)
        told = chat()
        is_right = len(told) == len(wanted) and all(map(re.fullmatch, wanted, told))
        self.check(is_right, f"{player.name}: /plot {line}: {told}")

    def go(self, player, x, z):
        """Takes the player there. Plugins read where players are as of the end of the last tick, and
        the answer to this check comes a tick later."""
        player.go(x, z)
        self.is_at(player, x, z)

    def is_at(self, player, x, z, y=None):
        """Whether the player stands on this block."""
        where = f"x={x},z={z},dx=0,dz=0,y={-64 if y is None else y},dy={384 if y is None else 0}"
        is_there = self.trial.passes(f"if entity @a[name={player.name},{where}]")
        self.check(is_there, f"{player.name} is at {x}, {z}")

    def run(self):
        olga, tina, greg, anna = players = [self.trial.join(name) for name in ("Olga", "Tina", "Greg", "Anna")]
        self.server.ask("op Anna", "operator")
        for number, player in enumerate(players):
            player.go(FAR[0] + 2 * number, FAR[1])
        self.finding(olga, tina, greg)
        self.claiming(olga, greg)
        self.members(olga, tina, greg)
        self.flags(olga, greg)
        self.admins(anna, olga, tina)
        for player in players:
            player.leave()

    def finding(self, olga, tina, greg):
        # The road before 1;1, whose blocks are 4 to 23.
        self.types(olga, "home", "You are at plot 1;1.")
        self.is_at(olga, 13, 2)
        self.types(olga, "1;1 middle", "You are at plot 1;1.")
        self.is_at(olga, 13, 13)
        self.types(olga, "home 2", "You are at plot 1;2.")
        self.types(olga, "home 3", "The number is too high, the last one is 2.")
        self.types(greg, "visit Olga", "You are at plot 1;1.")
        self.types(greg, "v 900;900", "You are at plot 900;900.")
        self.types(greg, "visit Nobody123", "Nobody123 has no plot.")
        self.types(tina, "1;1 info trusted", "Trusted: Tina")
        self.types(tina, "info biome 1;1", "Biome: minecraft:plains")
        self.types(tina, "info biome 900;-900", "Plot 900;-900 has no owner.", "It becomes yours with /plot claim.")
        self.types(olga, "list mine", r"-+ Plots: mine \(2\) -+", "1;1 of Olga", "1;2 of Olga")

    def claiming(self, olga, greg):
        self.go(greg, 38, 13)
        self.types(greg, "claim", "Plot 2;1 is yours now.", "You are at plot 2;1.")
        self.trial.tries(greg, "on the plot just claimed", 38, 10)
        self.go(greg, 38, 13)
        self.types(greg, "claim", "Plot 2;1 is yours already.")
        self.types(greg, "auto", "Plot 0;0 is yours now.", "You are at plot 0;0.")
        self.types(greg, "auto", "Plot 0;1 is yours now.", "You are at plot 0;1.")
        self.types(
            greg, "auto", "You have 4 of 4 possible plots. You would need the permission soulplots.plot.5."
        )
        self.go(greg, 13, 1)
        self.types(greg, "claim", "You are not on a plot.")
        self.types(greg, "1;1 claim", "Plot 1;1 belongs to Olga.")
        self.go(olga, 13, 13)

    def members(self, olga, tina, greg):
        self.trial.tries(greg, "on somebody's plot", 11, 6, "This is somebody else's plot.")
        self.go(olga, 13, 13)
        self.types(olga, "trust Greg", "Trusted: Greg on plot 1;1")
        self.trial.tries(greg, "as trusted", 11, 9)
        self.types(olga, "add Alan,Greg", "Added: Greg on plot 1;1", "Already added: Alan")
        self.types(olga, "trust *", "You may not do that. You would need the permission soulplots.trust.everyone.")
        self.go(tina, 16, 16)
        for name in ("trust", "add", "deny", "remove", "kick"):
            self.types(tina, f"{name} Greg", re.escape(NOT_YOURS.format(name)))
        self.go(greg, 18, 18)
        start = len(greg.heard)
        self.types(olga, "deny Greg", "Denied: Greg on plot 1;1")
        greg.wait_for("chat You are denied on plot 1;1 now.", start)
        self.is_at(greg, 13, 2)
        self.types(greg, "visit 1;1", "You are denied on plot 1;1.")
        self.types(greg, "1;1 leave", "You are neither added nor trusted here.")
        self.types(olga, "remove Greg", "Removed: Greg from the lists of plot 1;1")
        self.go(greg, 18, 18)
        self.types(olga, "kick Greg", "Brought out: Greg from plot 1;1")
        self.is_at(greg, 13, 2)
        self.types(tina, "leave", "You do not belong to plot 1;1 any more.")
        self.types(tina, "info trusted", "Trusted: none")

    def flags(self, olga, greg):
        self.types(olga, "flag set use #buttons", "Flag use is #buttons on plot 1;1 now.")
        self.server.ask("setblock 11 -60 11 stone_button[face=floor]", "Changed the block")
        self.go(greg, 9, 11)
        greg.do("click main 2 0 0")
        self.check(self.trial.block(11, 11, "stone_button[powered=true]"), "Greg uses what the flag allows")
        self.types(olga, "flag add use dirt", ".*need the permission soulplots.set.flag.use.dirt.")
        self.types(olga, "flag add use stone", "Flag use is #buttons,stone on plot 1;1 now.")
        self.types(olga, "flag set pvp true", ".*need the permission soulplots.set.flag.pvp.")
        self.types(olga, "flag remove use", "Flag use does not say anything on plot 1;1 any more.")
        self.types(greg, "flag set use stone", "Plot 1;1 is not yours. You would need the permission soulplots.set.flag.other.")

    def admins(self, anna, olga, tina):
        self.go(anna, 13, 13)
        self.types(anna, "trust Tina", "Trusted: Tina on plot 1;1")
        self.types(anna, "flag set pvp true", "Flag pvp is true on plot 1;1 now.")
        self.types(anna, "flag set music music_disc_cat", "Flag music is music_disc_cat on plot 1;1 now.")
        self.types(anna, "flag set music cat", "There is no item cat.")
        self.types(anna, "auto", "Plot -1;1 is yours now.", "You are at plot -1;1.")
        self.types(olga, "deny Anna", "Denied: Anna on plot 1;1", "Cannot be kept out because of a permission: Anna")
        self.types(anna, "visit 1;1", "You are at plot 1;1.")
        self.types(anna, "home 9", "The number is too high, the last one is 1.")
        self.server.ask("plot 1;1 info owner", "Owner: Olga")


def commands(trial):
    Commands(trial).run()
