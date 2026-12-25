use soulplots_core::grid::PlotId;
use soulplots_core::view::Cluster;

use crate::arrive::Goal;
use crate::testing::{ANNA, BEN, CLEO, Town, confirmed, lines, trips};

/// 1;1 and 2;2 are Anna's, 2;1 is Ben's.
fn town() -> Town {
    let town = Town::new();
    for (x, z, owner) in [(1, 1, ANNA), (2, 2, ANNA), (2, 1, BEN)] {
        town.plot(x, z, owner);
    }
    town
}

/// The same with the cluster `market` of Anna's from 1;1 to 3;3, Ben being invited.
fn market() -> Town {
    let town = town();
    let said = lines("/plot cluster create market 3;1 1;3", &town.anna());
    assert_eq!(
        said,
        ["The cluster market is made of 9 plots. Only you and those you invite can claim there."]
    );
    town
}

fn cluster(town: &Town) -> Cluster {
    let view = town.view();
    let area = view.area(town.area()).unwrap();
    area.cluster("market").unwrap().clone()
}

#[test]
fn whoever_has_a_plot_inside_is_invited() {
    let town = market();
    let made = cluster(&town);
    assert_eq!((made.owner, &*made.invited), (ANNA, &[BEN][..]));
    assert_eq!(made.limits.min, PlotId::new(1, 1));
    // Only with the permission for plots of others.
    let town = self::town();
    let anna = town.ordinary(1);
    let said = lines("/plot cluster create market 1;1 3;3", &anna);
    assert_eq!(
        said,
        [
            "There are plots of other players in it. You would need the permission \
          soulplots.cluster.create.other."
        ]
    );
    assert!(lines("/plot cluster create market 1;1 1;3", &anna)[0].contains("made of 3 plots"));
}

#[test]
fn a_permission_says_how_many_one_can_have() {
    let town = Town::new();
    let said = |number, line: &str| lines(line, &town.ordinary(number));
    assert_eq!(
        said(0, "/plot cluster create a 1;1 2;2"),
        ["You cannot have clusters. You would need the permission soulplots.cluster.1."]
    );
    assert!(said(1, "/plot cluster create a 1;1 2;2")[0].starts_with("The cluster a is made"));
    assert_eq!(
        said(1, "/plot cluster create b 5;5 6;6"),
        [
            "You have 1 clusters, and cannot have more. You would need the permission \
          soulplots.cluster.2."
        ]
    );
    assert_eq!(
        said(2, "/plot cluster create b 2;2 6;6"),
        ["It would share plots with the cluster a."]
    );
    assert_eq!(
        said(2, "/plot cluster create A 5;5 6;6"),
        ["There is a cluster of this name already."]
    );
}

#[test]
fn helpers_do_nearly_what_the_owner_does() {
    let town = market();
    let ben = |line: &str| lines(line, &town.ben());
    assert!(ben("/plot cluster invite Cleo")[0].contains("soulplots.cluster.invite.other."));
    assert_eq!(
        lines("/plot cluster helpers add Ben", &town.anna()),
        [
            "Helpers now: Ben in the cluster market",
            "To 2: You are a helper of the cluster market now."
        ]
    );
    assert_eq!(
        ben("/plot cluster invite Cleo,Anna"),
        [
            "Invited: Cleo into the cluster market",
            "Can claim there already: Anna"
        ]
    );
    assert_eq!(cluster(&town).invited, [BEN, CLEO]);
    assert!(ben("/plot cluster delete")[0].contains("soulplots.cluster.delete.other."));
    assert!(ben("/plot cluster helpers add Cleo")[0].contains("cluster.helpers.other."));
    // Not each other, though.
    lines("/plot cluster helpers add Cleo", &town.anna());
    assert_eq!(
        ben("/plot cluster kick Cleo,Anna"),
        ["On no list, or not yours to take off: Cleo, Anna"]
    );
    assert_eq!(
        lines("/plot cluster kick Cleo,Ben", &town.anna()),
        [
            "Taken off the lists: Cleo, Ben in the cluster market",
            "Keep the plots they have there: Ben",
            "To 2: You cannot claim plots in the cluster market any more."
        ]
    );
    let left = cluster(&town);
    assert!(left.helpers.is_empty() && left.invited.is_empty());
    assert!(town.show(2, 1).is_some());
}

#[test]
fn other_ends_need_a_permission_for_each_way() {
    let town = market();
    let anna = |without: &str| {
        let anna = town.anna().without("soulplots.cluster.resize.other");
        anna.without(&format!("soulplots.cluster.{without}"))
    };
    let smaller = "/plot cluster resize 1;1 2;2";
    assert!(lines(smaller, &anna("resize.shrink"))[0].contains("cluster.resize.shrink."));
    assert_eq!(
        lines(smaller, &anna("resize.expand")),
        ["The cluster market goes from 1;1 to 2;2 now."]
    );
    let bigger = "/plot cluster resize 0;1 2;2";
    assert!(lines(bigger, &anna("resize.expand"))[0].contains("cluster.resize.expand."));
    town.plot(0, 2, CLEO);
    assert!(lines(bigger, &anna("none"))[0].starts_with("There are plots of other players in it."));
    assert_eq!(
        lines(bigger, &town.anna()),
        ["The cluster market goes from 0;1 to 2;2 now."]
    );
    assert_eq!(cluster(&town).invited, [BEN, CLEO]);
}

#[test]
fn one_arrives_at_the_home_or_in_the_middle() {
    let town = market();
    let at = |line: &str| match &trips(line, &town.anna())[0].to {
        Goal::Column { at, height, .. } => (*at, *height),
        Goal::Spawn { .. } => panic!("the spawn"),
    };
    let middle = at("/plot visit 2;2");
    let (place, height) = at("/plot cluster tp market");
    assert_eq!((place[0], height), (middle.0[0], None));
    assert_eq!(
        lines("/plot cluster sethome", &town.anna()),
        ["One arrives at the cluster market where you stand now."]
    );
    let stands = town.at(ANNA);
    let home = [f64::from(stands.x) + 0.25, f64::from(stands.z) + 0.5];
    assert_eq!(at("/plot cluster tp"), (home, Some(64.0)));
    // It lay on 1;1.
    let said = lines("/plot cluster resize 2;1 3;3", &town.anna());
    assert!(said[1].starts_with("The place where one arrived lies outside now"));
    assert_eq!(at("/plot cluster tp market").1, None);
    assert_eq!(
        lines("/plot cluster sethome", &town.anna()),
        ["There is no cluster here."]
    );
    // Whoever does not belong to it needs a permission.
    let mut ben = town.ben();
    assert_eq!(trips("/plot cluster tp market", &ben).len(), 1);
    lines("/plot 2;1 cluster kick Ben", &town.anna());
    ben = town.ben();
    assert!(lines("/plot cluster tp market", &ben)[0].contains("soulplots.cluster.tp.other"));
}

#[test]
fn a_cluster_is_shown_left_and_deleted() {
    let town = market();
    assert_eq!(
        lines("/plot cluster list", &town.anna()),
        ["Clusters: 1", "market · 1;1 to 3;3 · owner: Anna"]
    );
    let info = [
        "Cluster market",
        "Area: world",
        "Owner: Anna",
        "Plots: 1;1 to 3;3, 3 of 9 have an owner",
        "Invited: Ben",
    ];
    assert_eq!(lines("/plot 2;3 cluster info", &town.anna()), info);
    assert_eq!(lines("/plot cluster info MARKET", &town.ben())[0], info[0]);
    // The console has to say which one.
    assert_eq!(lines("/plot 2;3 cluster info", &town.console())[0], info[0]);
    assert!(lines("/plot cluster info", &town.console())[0].starts_with("Which cluster"));
    assert_eq!(
        lines("/plot cluster leave", &town.ben()),
        ["You do not belong to the cluster market any more."]
    );
    assert_eq!(
        lines("/plot cluster leave", &town.ben()),
        ["You do not belong to the cluster market."]
    );
    assert!(lines("/plot cluster leave", &town.anna())[0].starts_with("This cluster is yours."));
    assert_eq!(
        lines("/plot cluster delete", &town.anna()),
        ["There is no cluster market any more. Its plots stay whose they are."]
    );
    assert_eq!(
        lines("/plot cluster list", &town.anna()),
        ["There are no clusters."]
    );
    assert_eq!(
        lines("/plot cluster info market", &town.anna()),
        ["There is no cluster market."]
    );
}

#[test]
fn other_plugins_can_refuse_it() {
    let ben = "00000000-0000-0000-0000-000000000002";
    let head = "area=world world=world cluster=market owner=00000000-0000-0000-0000-000000000001";
    for (line, what, rest) in [
        (
            "/plot cluster delete",
            "delete",
            "from=1;1 to=3;3".to_owned(),
        ),
        (
            "/plot cluster resize 1;1 2;2",
            "resize",
            "from=1;1 to=2;2".to_owned(),
        ),
        (
            "/plot cluster kick Ben",
            "kick",
            format!("from=1;1 to=3;3 players={ben}"),
        ),
        (
            "/plot cluster helpers add Ben",
            "helpers-add",
            format!("from=1;1 to=3;3 players={ben}"),
        ),
    ] {
        let town = market();
        let mut anna = town.anna();
        anna.plugins.refuse = vec!["what=cluster".to_owned()];
        let before = cluster(&town);
        assert_eq!(lines(line, &anna), ["Another plugin does not allow that."]);
        let heard = anna.plugins.heard();
        let heard: Vec<_> = heard
            .iter()
            .map(|(_, data)| data.replace('\n', " "))
            .collect();
        let anna = "player=00000000-0000-0000-0000-000000000001";
        assert_eq!(
            heard,
            [format!("what=cluster-{what} {anna} {head} {rest} ")]
        );
        assert_eq!(cluster(&town), before);
    }
    // Nobody is asked about what changes nothing.
    let town = market();
    let anna = town.anna();
    lines("/plot cluster invite Ben", &anna);
    assert_eq!(anna.plugins.heard().len(), 0);
}

#[test]
fn an_area_inside_of_a_world_has_clusters_up_to_its_ends() {
    let town = Town::new();
    town.clear_world();
    town.select("cuboid minecraft:overworld 0,0,0 19,5,19");
    let typed = |line: &str| lines(line, &town.anna());
    typed("/plot area create world:a size=10 gap=0 terrain=all");
    confirmed("/plot area create selection", &town.anna());
    town.put(ANNA, 5, 5);
    let told = typed("/plot cluster create market 1;1 3;1");
    assert_eq!(told[0], "There is no plot 3;1 here.");
    assert!(typed("/plot cluster create market 1;1 2;1")[0].contains("made of 2 plots"));
    assert!(typed("/plot cluster resize 1;1 2;2")[0].contains("from 1;1 to 2;2"));
    // Its ground is what the area has.
    assert_eq!(town.done(), []);
}
