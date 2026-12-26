//! Who has changed which value of a plot, for plugins that ask for versions. Rests until one does.

use std::collections::BTreeSet;

use soulkit_api::By;
use soulkit_server::api::{self, by};
use soulplots_commands::Changer;
use soulplots_core::grid::PlotId;
use soulplots_core::plot::{Lot, Plot, Role};
use soulplots_core::set::Plots;
use soulplots_core::view::{AreaNo, View};

use crate::foreign::Field;

/// So many plots of one change are looked at.
const MOST: usize = 1000;

/// What a change has made different about the plot an id belongs to.
#[derive(Debug)]
struct Touched {
    area: AreaNo,
    id: PlotId,
    fields: Vec<Field>,
}

/// Who has changed plots lately. Copies share it.
#[derive(Clone, Debug, Default)]
pub struct Changers(api::Changers<Touched>);

impl Changers {
    /// Somebody asks for versions. Before the plots are read.
    pub fn follow(&self) {
        self.0.follow();
    }

    /// Whether anybody has asked for versions.
    pub fn is_following(&self) -> bool {
        self.0.is_following()
    }

    /// Forgets everything, after a change that touches all plots.
    pub fn forget(&self) {
        self.0.forget();
    }

    /// The plots have changed from one state to another that has come from it.
    pub fn changed(&self, old: &View, new: &View, who: &Changer) {
        let mut touched = Vec::new();
        for (number, area) in new.areas() {
            let Some(before) = old.area(number) else {
                continue;
            };
            let changed = area.plots.changed_since(Some(&before.plots));
            if touched.len() + changed.len() > MOST {
                self.0.forget();
                return;
            }
            // By each id, as two plots can become one and one several.
            let plots = changed
                .into_iter()
                .flat_map(|(was, is)| [was, is])
                .flatten();
            let ids: BTreeSet<_> = plots.flat_map(Plot::lots).map(Lot::id).collect();
            let of =
                |plots: &'_ Plots, id| plots.at(id).and_then(|number| plots.get(number)).cloned();
            touched.extend(ids.into_iter().filter_map(|id| {
                let fields = fields(of(&before.plots, id).as_ref(), of(&area.plots, id).as_ref());
                (!fields.is_empty()).then_some(Touched {
                    area: number,
                    id,
                    fields,
                })
            }));
        }
        if touched.is_empty() {
            return;
        }
        self.0.note(&name(who), touched);
    }

    /// Who has changed a value of the plot that has this id last, if that is known.
    pub fn last(&self, area: AreaNo, id: PlotId, field: &Field) -> Option<By> {
        self.0.last(|touched| {
            (touched.area, touched.id) == (area, id) && touched.fields.contains(field)
        })
    }
}

/// How others are told who it was.
pub fn name(who: &Changer) -> By {
    match who {
        Changer::Plugin(plugin) => By::plugin(&**plugin),
        Changer::Sender(sender) => by(*sender),
        Changer::Own => By::plugin("soulplots"),
    }
}

/// What is different. Everything about a plot that comes or goes is.
fn fields(old: Option<&Plot>, new: Option<&Plot>) -> Vec<Field> {
    let both = old.zip(new);
    let differs =
        |is_other: &dyn Fn(&Plot, &Plot) -> bool| both.is_none_or(|(old, new)| is_other(old, new));
    let list = |role| {
        differs(&|old, new| {
            let everybody = |plot: &Plot| plot.members.everybody() == Some(role);
            everybody(old) != everybody(new) || !old.members.list(role).eq(new.members.list(role))
        })
    };
    let parts = [
        (
            Field::Owners,
            differs(&|old, new| !old.owners().eq(new.owners())),
        ),
        (Field::Trusted, list(Role::Trusted)),
        (Field::Added, list(Role::Added)),
        (Field::Denied, list(Role::Denied)),
        (
            Field::Alias,
            differs(&|old, new| old.alias() != new.alias()),
        ),
        (Field::Home, differs(&|old, new| old.home() != new.home())),
    ];
    let parts = parts.into_iter().filter(|(_, is_other)| *is_other);
    let mut fields: Vec<_> = parts.map(|(field, _)| field).collect();

    let flags = [old, new]
        .into_iter()
        .flatten()
        .flat_map(|plot| plot.flags.all().iter());
    let flags: BTreeSet<_> = flags.collect();
    let flags = flags
        .into_iter()
        .filter(|&flag| differs(&|old, new| old.flags.get(flag) != new.flags.get(flag)));
    fields.extend(flags.map(|flag| Field::Flag(flag.name().into())));
    let foreign = [old, new].into_iter().flatten().flat_map(Plot::foreign);
    let foreign: BTreeSet<_> = foreign.map(|one| &one.name).collect();
    let text = |plot: &Plot, name: &str| {
        plot.more()
            .and_then(|more| more.foreign_text(name))
            .map(str::to_owned)
    };
    let foreign = foreign
        .into_iter()
        .filter(|name| differs(&|old, new| text(old, name) != text(new, name)));
    fields.extend(foreign.map(|name| Field::Flag(name.to_ascii_lowercase().into())));
    if fields.iter().any(|field| matches!(field, Field::Flag(_))) || both.is_none() {
        fields.push(Field::Flags);
    }
    fields
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulkit::command::Sender;
    use soulplots_core::flag::{self, Value};
    use soulplots_core::grid::{Grid, Side};
    use soulplots_core::view::Area;

    use super::*;

    #[test]
    fn whoever_has_changed_the_value_last_is_named() {
        let [one, two] = [1, 2].map(|x| PlotId::new(x, 1));
        let mut view = View::default();
        let mut plots = Plots::new(Grid::new(10, 4, None).unwrap());
        for id in [one, two] {
            plots.insert(Plot::new(id, 1, 0)).unwrap();
        }
        let area = view.insert(Area::new("plots", "plots", plots)).unwrap();
        let changers = Changers::default();
        let change = |view: &mut View, who: Changer, edit: &dyn Fn(&mut Plots)| {
            let old = view.clone();
            edit(&mut view.area_mut(area).unwrap().plots);
            if changers.is_following() {
                changers.changed(&old, view, &who);
            }
        };
        let pvp = |plots: &mut Plots| {
            let number = plots.at(two).unwrap();
            let edit = |plot: &mut Plot| plot.flags.set(flag::PVP, Value::Switch(true));
            assert!(plots.change(number, edit).unwrap());
        };
        let name = |plots: &mut Plots| {
            let number = plots.at(one).unwrap();
            let named = plots.change(number, |plot| plot.set_alias(Some("inn")));
            named.unwrap().unwrap();
        };
        let jobs = Changer::Plugin(Arc::from("jobs"));
        let flag = Field::Flag("pvp".into());
        let last = |id, field| changers.last(area, id, field);
        change(&mut view, jobs.clone(), &name);
        assert_eq!(last(one, &Field::Alias), None);
        changers.follow();
        change(&mut view, jobs, &pvp);
        for field in [&flag, &Field::Flags] {
            assert_eq!(last(two, field), Some(By::plugin("jobs")));
        }
        assert_eq!(last(two, &Field::Alias), None);
        // Whoever has seen 2;1 finds the name of the other plot there now.
        let join = |plots: &mut Plots| _ = plots.join(one, Side::East).unwrap();
        change(&mut view, Changer::Sender(Sender::Console), &join);
        assert_eq!(last(two, &Field::Alias), Some(By::console()));
        assert_eq!(last(two, &Field::Owners), None);
        let gone = |plots: &mut Plots| drop(plots.remove(plots.at(one).unwrap()).unwrap());
        change(&mut view, Changer::Own, &gone);
        assert_eq!(last(two, &Field::Owners), Some(By::plugin("soulplots")));
    }
}
