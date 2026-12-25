//! `/plot cluster list`: the clusters of an area, or of all.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::page::page_turned;
use soulkit::command::{Optional, Outcome};
use soulkit::message::Message;
use soulplots_core::view::{Area, AreaNo, Cluster};

use crate::kind::OneArea;
use crate::{Asker, Command, PLOT, SoulPlots, access, look};

arguments! {
    struct Input for SoulPlots {
        area: Option<AreaNo> = Optional(OneArea),
        page: Option<usize> = Optional(PAGE),
    }
}

pub const COMMAND: Command = Command::new(
    &["cluster list", "clusters list"],
    "soulplots.cluster.list",
    |given, call| {
        let input = Input::read(given)?;
        let meant = input.area.or_else(|| access::area_here(call.caller()));
        // The names of the owners may have to be looked up.
        Ok(Outcome::later(move |caller: Asker<'_>| {
            let areas = caller.own().view.areas();
            let areas = areas.filter(|(number, area)| {
                area.is_open && meant.is_none_or(|meant| meant == *number)
            });
            let clusters = areas.flat_map(|(_, area)| {
                let clusters = area.clusters.iter();
                clusters.map(move |cluster| (area, cluster))
            });
            let mut clusters: Vec<(&Area, &Cluster)> = clusters.collect();
            if clusters.is_empty() {
                return Err(Message::new("cluster.list.none").into());
            }
            clusters.sort_by_cached_key(|(area, cluster)| (&area.name, cluster.name.to_lowercase()));
            let area = meant.and_then(|area| caller.own().view.area(area));
            let turn = |page: usize| match area {
                Some(area) => format!("/plot cluster list {} {page}", area.name),
                None => format!("/plot cluster list {page}"),
            };
            let title = Message::new("cluster.list.title").arg(look::value(clusters.len()));
            let lines = page_turned(title, &clusters, input.page, turn, |(area, cluster)| {
                let name = look::value(&*cluster.name);
                let first = cluster.limits.min;
                // By a plot in it, since others can have the same name in other areas.
                let command = format!("/plot {};{first} cluster info", area.name);
                let name = look::runs(name, command, Message::new("cluster.info.help"));
                let plots = Message::new("cluster.list.from-to")
                    .arg(first.to_string())
                    .arg(cluster.limits.max.to_string());
                let owner = look::player(caller, cluster.owner);
                let owner = Message::new("cluster.info.owner").arg(owner);
                Message::dotted([name, plots, owner])
            })?;
            Ok(lines.into())
        }))
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("cluster.list");
