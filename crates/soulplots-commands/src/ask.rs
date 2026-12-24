//! Asking other plugins before something happens to a plot. They hear the event
//! [`ASK`](outside::ASK) and can refuse; `docs/for-developers.md` lists what they are told.

use soulkit::message::Message;
use soulplots_core::outside::{self, Lines};
use soulplots_core::view::{Area, Cluster};

use crate::access::{self, Spot};
use crate::{Asker, begin};

/// What stands in the data behind the plot, by key.
pub type More<'a> = &'a [(&'a str, String)];

/// An error if another plugin refuses that `what` happens to a plot. Belongs behind all checks and
/// before the money and the change.
pub fn others(caller: Asker<'_>, what: &str, spot: Spot, more: More<'_>) -> Result<(), Message> {
    let area = access::area(&caller.own().view, spot)?;
    let lines = outside::ask(what, begin::who(caller), area, spot.id);
    sent(caller, lines, more)
}

fn sent(caller: Asker<'_>, lines: Lines, more: More<'_>) -> Result<(), Message> {
    let lines = more
        .iter()
        .fold(lines, |lines, (key, value)| lines.with(key, value));
    if caller.is_refused(outside::ASK, lines.as_str().as_bytes()) {
        return Err(Message::new("access.refused-by-plugin"));
    }
    Ok(())
}

/// The same about a cluster: how it will be, or how it was before it goes.
pub fn about_cluster(
    caller: Asker<'_>,
    what: &str,
    area: &Area,
    cluster: &Cluster,
    more: More<'_>,
) -> Result<(), Message> {
    let lines = outside::ask_cluster(what, begin::who(caller), area, cluster);
    sent(caller, lines, more)
}

/// The same for what also concerns another plot, where the ground goes to.
pub fn with_goal(caller: Asker<'_>, what: &str, from: Spot, goal: Spot) -> Result<(), Message> {
    let view = &caller.own().view;
    let area = access::area(view, goal)?;
    let more = [
        ("to", goal.id.to_string()),
        ("to-area", area.name.to_string()),
        ("to-world", area.world.to_string()),
    ];
    others(caller, what, from, &more)
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Somebody;

    use crate::SoulPlots;
    use crate::testing::{ANNA, BEN, Town, confirmed, lines, trips};

    /// What others heard, without the lines that are always there.
    fn heard(who: &Somebody<SoulPlots>) -> Vec<String> {
        let shorter = |(event, data): (String, String)| {
            assert_eq!(event, "soulplots:ask");
            let usual = ["player=", "area=", "world=", "owners="];
            let is_new = |line: &&str| !usual.iter().any(|key| line.starts_with(key));
            data.lines().filter(is_new).collect::<Vec<_>>().join(" ")
        };
        who.plugins.heard().into_iter().map(shorter).collect()
    }

    #[test]
    fn others_hear_what_is_about_to_happen() {
        let ben = "00000000-0000-0000-0000-000000000002";
        for (line, told) in [
            ("/plot 4;4 claim", "what=claim plot=4;4"),
            ("/plot auto 1,2", "what=auto plot=0;0 plots=0;0 0;1"),
            (
                "/plot merge east",
                "what=merge plot=1;1 way=east with=2;1 removes-roads=true",
            ),
            ("/plot clear", "what=clear plot=1;1"),
            ("/plot delete", "what=delete plot=1;1"),
            (
                "/plot 3;3 unlink false",
                "what=unlink plot=3;3 creates-roads=false",
            ),
            (
                "/plot set floor stone",
                "what=component plot=1;1 component=floor blocks=stone",
            ),
            ("/plot setbiome desert", "what=biome plot=1;1 biome=desert"),
            (
                "/plot setowner Ben",
                &format!("what=owner plot=1;1 owner={ben}"),
            ),
            ("/plot setowner none", "what=owner plot=1;1 owner="),
            (
                "/plot 4;4 setowner Ben",
                &format!("what=owner plot=4;4 owner={ben}"),
            ),
            (
                "/plot trust Ben,*",
                &format!("what=trust plot=1;1 players=*,{ben}"),
            ),
            ("/plot add Ben", &format!("what=add plot=1;1 players={ben}")),
            ("/plot deny *", "what=deny plot=1;1 players=*"),
            (
                "/plot 3;3 remove Ben,Cleo",
                &format!("what=remove plot=3;3 players={ben}"),
            ),
            (
                "/plot 5;5 leave",
                "what=remove plot=5;5 players=00000000-0000-0000-0000-000000000001",
            ),
            (
                "/plot flag set pvp true",
                "what=flag plot=1;1 flag=pvp value=true",
            ),
            (
                "/plot 3;3 flag add use dirt",
                "what=flag plot=3;3 flag=use value=stone,dirt",
            ),
            ("/plot 3;3 flag remove use", "what=flag plot=3;3 flag=use"),
            (
                "/plot desc Nice",
                "what=flag plot=1;1 flag=description value=Nice",
            ),
            (
                "/plot copy 4;4",
                "what=copy plot=1;1 to=4;4 to-area=world to-world=world",
            ),
            (
                "/plot move 4;4",
                "what=move plot=1;1 to=4;4 to-area=world to-world=world",
            ),
            (
                "/plot swap 2;1",
                "what=swap plot=1;1 to=2;1 to-area=world to-world=world",
            ),
            ("/plot backup save", "what=save plot=1;1"),
            ("/plot done", "what=done plot=1;1"),
            ("/plot 3;3 continue", "what=continue plot=3;3"),
            ("/plot 5;5 rate 7", "what=rate plot=5;5 points=7"),
            ("/plot visit 5;5", "what=teleport plot=5;5 cause=command"),
        ] {
            let town = town();
            let mut anna = town.anna();
            anna.plugins.refuse = vec!["what=".to_owned()];
            let before = town.view();
            let said = lines(line, &anna);
            assert_eq!(said, ["Another plugin does not allow that."], "{line}");
            assert_eq!(heard(&anna), [told], "{line}");
            let after = town.view();
            let [before, after] = [&before, &after].map(|view| {
                let (_, area) = view.find("world").unwrap();
                (area.plots.clone(), view.works().iter().count())
            });
            assert!(before.0.is_same(&after.0) && before.1 == after.1, "{line}");
            // Unless somebody refuses, it happens.
            let said = confirmed(line, &town.anna());
            assert!(!said[0].starts_with("Another plugin"), "{line}: {said:?}");
        }
    }

    /// 1;1, 2;1 and the merged 3;3 are Anna's, 5;5 is Ben's.
    fn town() -> Town {
        let town = Town::new();
        for (x, z, owner) in [
            (1, 1, ANNA),
            (2, 1, ANNA),
            (3, 3, ANNA),
            (3, 4, ANNA),
            (5, 5, BEN),
        ] {
            town.plot(x, z, owner);
        }
        lines("/plot 3;3 merge south", &town.anna());
        town.done();
        lines("/plot 3;3 add Ben", &town.anna());
        lines("/plot 3;3 done", &town.anna());
        lines("/plot 3;3 flag set use stone", &town.anna());
        lines("/plot 5;5 trust Anna", &town.ben());
        lines("/plot 5;5 trust Anna", &town.anna());
        town
    }

    #[test]
    fn nobody_is_asked_about_what_cannot_be() {
        let town = town();
        town.pays(0.0);
        let anna = town.ordinary(9);
        for line in [
            "/plot claim",
            "/plot 5;5 clear",
            "/plot clear",
            "/plot trust Anna",
            "/plot 5;5 rate 11",
            "/plot 3;3 done",
            "/plot unlink",
            // Costs more than she has.
            "/plot 4;4 claim",
            "/plot 5;5 buy",
        ] {
            lines(line, &anna);
            assert_eq!(heard(&anna), [""; 0], "{line}");
        }
    }

    #[test]
    fn a_claim_and_the_way_there_are_two_questions() {
        let town = Town::new();
        let anna = town.anna();
        assert_eq!(trips("/plot claim", &anna).len(), 1);
        assert_eq!(
            heard(&anna),
            ["what=claim plot=1;1", "what=teleport plot=1;1 cause=claim"]
        );
        let mut anna = town.anna();
        anna.plugins.refuse = vec!["cause=claim".to_owned()];
        assert_eq!(trips("/plot 2;2 claim", &anna), []);
        assert!(town.show(2, 2).is_some());
    }
}
