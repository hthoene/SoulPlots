"""The permissions that bring many others, given and denied by another plugin. Part of `server.py test`."""

import re
import time

from trial_players import Trial
from trial_visit import Visits

BASIC, FLAGS, INBOX = (f"soulplots.permpack.{name}" for name in ("basic", "basicflags", "basicinbox"))
REFUSED = re.compile("nknown|ermission|may not")


class Packs(Visits):
    def run(self):
        greg = self.greg = self.trial.join("Greg")
        greg.go(10, -10)
        self.may("/plot info", False)

        self.neighbour("deny Greg soulplots.list")
        self.neighbour(f"grant Greg {BASIC}")
        self.may("/plot info", True)
        self.may("/plot list mine", False)
        self.may("/plot flag set pvp true", False)
        self.may("/plot inbox", False)

        self.neighbour("deny Greg soulplots.set.flag.pvp.false")
        self.neighbour("deny Greg soulplots.set.flag.fly")
        self.neighbour(f"grant Greg {FLAGS}")
        for value, allowed in (
            ("pvp true", True),
            ("pvp false", False),
            ("greeting Hello", True),
            ("feed 10 5", True),
            ("fly enabled", False),
            ("gamemode creative", True),
            ("gamemode spectator", False),
            ("keep true", False),
        ):
            self.may(f"/plot flag set {value}", allowed)
        self.neighbour("grant Greg soulplots.set.flag.feed.3")
        self.may("/plot flag set feed 10 5", False)
        self.may("/plot flag set feed 10 3", True)
        self.neighbour(f"grant Greg {INBOX}")
        self.may("/plot inbox", True)

        self.neighbour("deny Greg soulplots.info")
        self.may("/plot info", False)
        self.neighbour("grant Greg soulplots.info")
        self.may("/plot info", True)
        self.neighbour(f"deny Greg {BASIC}")
        self.may("/plot middle", False)
        self.may("/plot flag set pvp true", True)
        self.neighbour(f"grant Greg {BASIC}")
        self.may("/plot middle", True)

        self.server.ask("execute in the_nether run tp Greg 0 100 0", "Teleported")
        self.may("/plot toggle titles", True)
        greg.leave()
        self.greg = self.trial.join("Greg")
        self.may("/plot middle", False)
        self.neighbour(f"grant Greg {BASIC}")
        self.may("/plot middle", True)
        self.greg.leave()

    def neighbour(self, line):
        self.server.ask(f"neighbour {line}", "neighbour:")

    def may(self, line, allowed):
        """Until the player may, or may not, use a command."""
        told = []

        def is_so():
            # Whoever sends many lines at once is kicked.
            time.sleep(0.4)
            told[:] = self.greg.do(line)
            return bool(told) and (REFUSED.search(" ".join(told)) is None) == allowed

        self.until(f"{line} is {'allowed' if allowed else 'refused'}", is_so)
        self.check(True, f"  {told[0]}")


def test_packs(server, program, report):
    def check(is_right, what):
        if not is_right:
            raise ValueError(what)
        report("ok ", what)

    Packs(Trial(server, program, check)).run()
    server.stop()
