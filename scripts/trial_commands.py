"""The commands of plots, typed by an owner, a member, a stranger and an admin on a real server. Part of
`server.py test`. The permissions are those of crates/soulplots/src/trial.rs."""

import json
import re
import time

SECONDS = 20

# Where the players begin: far from what they are taken to.
FAR = (400, 400)
# Only joining costs something, and nobody keeps the money.
AREA = "[worlds.world]\nplot.size = 20\neconomy.use = true\neconomy.prices"
COMMANDS = {"worlds.toml": f"{AREA} = {{ claim = 0, merge = 100, sell = 0 }}\n"}
# A payment was under way when the server crashed.
OPEN = {"number": 7, "at_ms": 5, "from": None, "to": None, "amount": 12.5, "command": "claim", "area": "world", "plot": "9;9"}
PAYING = {
    "worlds.toml": f'{AREA} = {{ claim = "100 * {{plots}}", merge = 30, sell = 40 }}\nplot.auto_merge = true\n',
    "payments.log": json.dumps(OPEN) + "\n",
    "lang/en_gb.json": json.dumps({"soulplots.flag.music.none": "Silence", "soulplots.ground.components.price": "%s, please"}),
}
NOBODY = "Nobody can pay here right now. No plugin on this server knows anything about money. .*"
NOT_YOURS = "Plot 1;1 is not yours. You would need the permission soulplots.admin.command.{}."


class Commands:
    def __init__(self, trial):
        self.trial, self.server, self.check = trial, trial.server, trial.check

    def types(self, player, line, *wanted):
        """Types a command. `wanted` are patterns, one for each line of the answer."""
        start = len(player.heard)
        player.do(f"/plot {line}".rstrip())
        with player.news:
            player.news.wait_for(lambda: len(player.told(start)) >= len(wanted), SECONDS)
        told = player.told(start)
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
        self.settings(olga, greg)
        self.social(olga, greg, tina)
        self.borders(anna)
        self.without_money(anna, olga, tina)
        self.grants(anna, greg)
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
        self.types(tina, "info biome 900;-900", "Plot 900;-900 has no owner.", "It becomes yours with /plot 900;-900 claim.")
        self.types(olga, "list mine", "Plots: mine, 2 found", "1;1 · owner: Olga", "1;2 · owner: Olga")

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
        greg.wait_for("chat SoulPlots » You are denied on plot 1;1 now.", start)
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
        self.server.ask("setblock 11 -60 11 oak_button[face=floor]", "Changed the block")
        self.go(greg, 9, 11)
        greg.do("click main 2 0 0")
        self.check(self.trial.block(11, 11, "oak_button[powered=true]"), "Greg uses what the flag allows")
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

    def settings(self, olga, greg):
        self.go(olga, 13, 13)
        self.types(olga, "alias set castle", "Plot 1;1 is called castle now.")
        self.types(greg, "visit castle", "You are at plot 1;1.")
        self.types(olga, "alias greg", "greg is the name of a player, so a plot cannot be called like this.")
        self.types(olga, "alias remove", "Plot 1;1 has no name any more.")
        self.types(olga, "desc <red>By the sea", "Plot 1;1 has a new description.")
        self.go(olga, 15, 16)
        self.types(olga, "sethome", "One arrives at plot 1;1 where you stand now.")
        self.types(greg, "visit 1;1", "You are at plot 1;1.")
        self.is_at(greg, 15, 16)
        self.types(olga, "sethome none", "One arrives at plot 1;1 where the area says again.")
        self.types(olga, "done", "Plot 1;1 is marked as done. .*")
        self.types(olga, "continue", "Plot 1;1 is not marked as done any more.")
        self.types(olga, "toggle titles", "titles is off for you now.")
        self.types(olga, "toggle", ".*Your switches.*", "chat: off", "titles: off")
        self.types(olga, "", ".*", *[".*"] * 10)

    def social(self, olga, greg, tina):
        self.types(greg, "rate 8", "You have rated plot 1;1: 8")
        self.types(greg, "rate 9", "You have already rated plot 1;1.")
        self.types(olga, "rate 9", "You cannot rate your own plot.")
        self.types(greg, "comment owner Nice roof", "Your comment on plot 1;1 was left.")
        self.types(tina, "1;1 inbox owner", ".*need the permission soulplots.admin.inbox.other.")
        self.types(olga, "inbox", ".*Comments on plot 1;1.*", "owner: 1, new: 1", "public: 0")
        self.types(olga, "inbox owner", ".*", "#1 Greg: Nice roof")
        self.types(olga, "inbox owner clear", "Deleted comments: 1")
        self.types(olga, "near", "Also on this plot: .*Greg.*")
        self.server.ask("summon cow 13 -60 16 {NoAI:1b}", "Summoned")
        some, any_number = r"[1-9]\d*", r"\d+"
        counts = {"entity": some, "mob": some, "animal": some, "hostile": any_number, "misc": any_number, "vehicle": "0"}
        self.types(olga, "caps", ".*Beings on plot 1;1.*", *(f"{kind}-cap: {count} of any number" for kind, count in counts.items()))

    def borders(self, anna):
        self.server.ask("worldborder set 100", "border")
        # The new size counts from the next tick on.
        time.sleep(0.3)
        self.types(anna, "4;4 claim", "Plot 4;4 lies beyond the border of the world.")
        self.server.ask("worldborder set 59999968", "border")
        time.sleep(0.3)
        self.types(anna, "4;4 claim", "Plot 4;4 is yours now.", "You are at plot 4;4.")

    def without_money(self, anna, olga, tina):
        self.go(olga, 13, 13)
        self.types(olga, "merge s", NOBODY)
        self.types(anna, "1;1 flag set price 5", "Flag price is 5 on plot 1;1 now.")
        self.types(tina, "1;1 buy", NOBODY)
        self.types(tina, "1;1 info owner", "Owner: Olga")

    def grants(self, anna, greg):
        self.types(greg, "4;5 claim", "You have 4 of 4 possible plots. .*")
        self.types(
            anna, "grant add Greg", "Greg can have one more plot than before.", "Plots Greg can still claim beyond their limit: 1"
        )
        used = "This has used up 1 of the plots you may have beyond your limit."
        self.types(greg, "4;5 claim", "Plot 4;5 is yours now.", used, "You are at plot 4;5.")
        self.types(greg, "grant check", "Plots you can still claim beyond your limit: 0")


class Paying(Commands):
    """With somebody who keeps the money: everybody begins with $1000."""

    def run(self):
        lines = "\n".join(self.server.lines)
        self.check("a payment was under way: 12.5 from nobody to nobody for /plot claim at plot world;9;9" in lines, "an open payment is named")
        olga, greg, anna = players = [self.trial.join(name) for name in ("Olga", "Greg", "Anna")]
        self.server.ask("op Anna", "operator")
        for number, player in enumerate(players):
            player.go(FAR[0] + 2 * number, FAR[1])
        # Greg has one plot already.
        self.types(greg, "2;1 claim", "Plot 2;1 is yours now.", r"You have paid \$100.", "You are at plot 2;1.")
        self.types(anna, "1;1 flag set price 500", "Flag price is 500 on plot 1;1 now.")
        start = len(olga.heard)
        self.types(greg, "1;1 buy", "Plot 1;1 is yours now.", r"You have paid \$500.")
        olga.wait_for("chat SoulPlots » Greg has bought your plot 1;1 for $500.", start)
        start = len(greg.heard)
        self.types(greg, "3;1 claim", "Plot 3;1 is yours now.", r"You have paid \$300.", "Plot 3;1 consists of 2 plots now.", r"You have paid \$30.", "You are at plot 3;1.")
        # Both plots are joined, and this is said when it is done.
        greg.wait_for("chat SoulPlots » The road between the plots is gone.", start)
        self.types(anna, "grant add Greg", ".*", ".*: 1")
        self.types(greg, "4;5 claim", r"This costs \$400, and you have \$70.")
        self.types(greg, "grant check", ".*: 1")
        self.menus(greg)
        self.menu(greg)
        for player in players:
            player.leave()
        left = json.loads(next(self.server.folder.glob("plugins/**/payments-open.log")).read_text())
        self.check(left == OPEN, f"it is kept: {left}")

    def menus(self, greg):
        for language, nothing, price in (("en_us", "No music", "Costs $100"), ("en_gb", "Silence", "$100, please")):
            greg.do(f"speak {language}")
            self.shows(greg, "1;2 rate", "0 of 8", "8 of 8")
            self.shows(greg, "2;1 music", "cat", nothing)
            self.shows(greg, "2;1 components", "Oak wall", "Wood around your plot.", price)

    def shows(self, player, line, *wanted):
        """Whether the items of a menu have these texts, as finished ones: a client knows no key of a
        plugin, and the server leaves the texts of items as they are."""
        start = len(player.heard)
        player.do(f"/plot {line}")
        player.wait_for("items", start)
        items = [heard.split(" ", 2)[2] for heard in player.heard[start:] if heard.startswith(("name ", "lore "))]
        keys = [text for text in items if '"translate"' in text]
        self.check(not keys, f"/plot {line}: no item shows a key: {keys[:2]}")
        texts = [words(json.loads(text)) for text in items]
        self.check(set(wanted) <= set(texts), f"/plot {line}: {texts}")
        player.do("close")

    def menu(self, greg):
        for line, answer in (
            ("/plot 1;2 rate", "screen"),
            ("pick 5", "screen"),
            ("pick 7", "chat SoulPlots » You have rated plot 1;2: 5, 7"),
        ):
            start = len(greg.heard)
            greg.do(line)
            greg.wait_for(answer, start)
        self.check(True, "a click on a menu rates")


def words(component):
    """What a text says, without its looks."""
    if isinstance(component, str):
        return component
    if isinstance(component, list):
        return "".join(map(words, component))
    return component.get("text", "") + words(component.get("extra", []))


def commands(trial):
    Commands(trial).run()


def paying(trial):
    Paying(trial).run()
