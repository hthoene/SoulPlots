//! What becomes of the flags of other plugins when plots are joined, parted, copied and deleted.

use super::*;
use crate::flag::{Foreign, Kind};

/// Joins the plots 1;1 and 2;1 and has done with it.
fn merge(view: &mut View, area: AreaNo) {
    let work = view.merge(area, &[(id(1, 1), Side::East)], false, None);
    view.end_work(work.unwrap());
}

fn flags(view: &View, area: AreaNo, at: PlotId) -> String {
    let plots = &view.area(area).unwrap().plots;
    let plot = plots.get(plots.at(at).unwrap()).unwrap();
    let flags = plot.foreign().iter();
    let flags = flags.map(|one| format!("{}={}", one.name, one.text));
    flags.collect::<Vec<_>>().join(" ")
}

#[test]
fn flags_of_other_plugins_go_with_their_plot() {
    let mut view = View::default();
    let mut plots = Plots::new(Grid::new(10, 4, None).unwrap());
    for (x, texts) in [
        (1, [("goods", "axe"), ("tax", "5")]),
        (2, [("goods", "axe,bow"), ("data", "x")]),
    ] {
        let mut plot = Plot::new(id(x, 1), 7, 0);
        plot.edit_more(|more| {
            for (name, text) in texts {
                more.set_foreign(name, Some(text)).unwrap();
            }
        });
        plot.set_alias(Some(&format!("shop{x}"))).unwrap();
        plots.insert(plot).unwrap();
    }
    let area = view.insert(Area::new("a", "a", plots)).unwrap();

    // Nobody knows them now, so the values of the plot that takes in the other one stay.
    let mut unknown = view.clone();
    merge(&mut unknown, area);
    assert_eq!(flags(&unknown, area, id(2, 1)), "goods=axe tax=5 data=x");

    let flag = |name: &str, kind, is_hidden| Foreign {
        name: name.into(),
        kind,
        default: None,
        help: "".into(),
        is_hidden,
    };
    let described = [
        flag("goods", Kind::Words, false),
        flag("data", Kind::Text, true),
    ];
    assert_eq!(view.foreign_mut().add("shop", described), []);
    merge(&mut view, area);
    let all = "goods=axe,bow tax=5 data=x";
    assert_eq!(flags(&view, area, id(1, 1)), all);

    let number = |view: &View, at| view.area(area).unwrap().plots.at(at);
    let plot = number(&view, id(1, 1)).unwrap();
    let work = view.unlink(area, plot, false, None).unwrap();
    view.end_work(work);
    for x in 1..=2 {
        assert_eq!(flags(&view, area, id(x, 1)), all);
    }
    let asked = Asked {
        by: Some(8),
        now_ms: 1,
    };
    let work = view.copy_plot((area, plot), (area, id(3, 1)), asked);
    view.end_work(work.unwrap());
    assert_eq!(flags(&view, area, id(3, 1)), all);

    let work = view.delete(area, plot, None).unwrap();
    view.end_work(work);
    assert_eq!(number(&view, id(1, 1)), None);
    let plots = &mut view.area_mut(area).unwrap().plots;
    plots.insert(Plot::new(id(1, 1), 9, 2)).unwrap();
    assert_eq!(flags(&view, area, id(1, 1)), "");
}
