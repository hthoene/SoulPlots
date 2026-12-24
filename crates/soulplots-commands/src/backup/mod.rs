//! Backups of plots: making, listing and bringing them back.

use soulkit::command::{Failure, Outcome};
use soulkit::message::Message;
use soulplots_core::backup::{Backup, Why};

use crate::access::{self, Right, Spot};
use crate::{Asker, Command, SoulPlots, look};

soulkit::area! { Command: overview, save, list, load }

/// For the plots of others, and for what is left of those that were given up.
const OTHER: &str = "soulplots.admin.backup.other";

/// The right to a plot; `None` for one without an owner, which only admins have to do with.
fn right(caller: Asker<'_>, spot: Spot) -> Result<Option<Right>, Failure> {
    let area = access::area(&caller.own().view, spot)?;
    if access::owned(area, spot.id).is_ok() {
        return access::manage(caller, spot, OTHER).map(Some);
    }
    access::needs(caller, OTHER)?;
    Ok(None)
}

/// The backups of a plot the sender may see, the newest first. Only off the tick.
fn backups(caller: Asker<'_>, spot: Spot) -> Result<Vec<Backup>, Message> {
    let seen = caller.own();
    let area = access::area(&seen.view, spot)?;
    let all = seen.server.backups(&area.name, spot.id);
    let mut all = all.map_err(|error| Message::new("backup.unreadable").arg(error))?;
    if !access::may(caller, OTHER) {
        all.retain(|backup| backup.gone_ms.is_none());
    }
    Ok(all)
}

/// When and for what a backup was made, and by whom.
fn about(caller: Asker<'_>, backup: &Backup) -> Message {
    let made = caller.own().settings.timeformat.write(backup.made_ms);
    let by = match backup.by {
        Some(player) => look::player(caller, player),
        None => Message::new("backup.console"),
    };
    let why = Message::new(match backup.why {
        Why::Asked => "backup.why.asked",
        Why::Clear => "backup.why.clear",
        Why::Delete => "backup.why.delete",
        Why::Unlink => "backup.why.unlink",
        Why::Set => "backup.why.set",
        Why::Imported => "backup.why.imported",
        Why::Arrived => "backup.why.arrived",
    });
    let about = Message::new("backup.about");
    about.arg(look::value(made)).arg(why).arg(by)
}

/// All backups of a plot, each to click on.
fn listing(caller: Asker<'_>, plot: Option<Spot>) -> Result<Outcome<SoulPlots>, Failure> {
    let spot = access::spot(caller, plot)?;
    right(caller, spot)?;
    Ok(Outcome::later(move |caller: Asker<'_>| {
        let id = look::typed(&caller.own().view, spot);
        let all = backups(caller, spot)?;
        if all.is_empty() {
            return Ok(Message::new("backup.none").arg(look::value(id)).into());
        }
        let mut lines = vec![
            Message::new("backup.title")
                .arg(look::value(&*id))
                .heading(),
        ];
        for (number, backup) in (1..).zip(&all) {
            let load = look::writes(
                look::value(number),
                format!("/plot {id} backup load {number}"),
                Message::new("backup.load.help"),
            );
            let kib = backup.bytes.div_ceil(1024);
            let line = Message::new("backup.line")
                .arg(load)
                .arg(about(caller, backup));
            let mut line = line.arg(look::value(kib.to_string()));
            if backup.gone_ms.is_some() {
                line = Message::join([line, Message::text(" "), Message::new("backup.gone")]);
            }
            lines.push(line);
        }
        Ok(lines.into())
    }))
}

#[cfg(test)]
mod tests {
    use soulplots_core::backup::{Backup, Why};
    use soulplots_core::grid::PlotId;
    use soulplots_core::work::{Order, shape_at};

    use crate::testing::{ANNA, BEN, Town, confirmed, lines};

    fn backup(town: &Town, why: Why, made_ms: i64) -> Backup {
        let view = town.view();
        let area = view.area(town.area()).unwrap();
        let shape = shape_at(area, PlotId::new(1, 1));
        Backup {
            file: format!("{made_ms}"),
            bytes: 5000,
            made_ms,
            why,
            by: Some(ANNA),
            shape,
            gone_ms: None,
            seed: None,
        }
    }

    #[test]
    fn backups_are_made_before_something_is_lost() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let has_backup = || {
            let view = town.view();
            let all: Vec<_> = view
                .works()
                .iter()
                .map(|(_, work)| work.has_backup)
                .collect();
            town.done();
            all
        };
        for line in ["/plot set floor stone", "/plot clear", "/plot backup save"] {
            lines(line, &town.anna());
            assert_eq!(has_backup(), [true], "{line}");
        }
        lines("/plot setbiome desert", &town.anna());
        assert_eq!(has_backup(), [false]);
        town.settings(|settings| settings.backup.automatic_backups = false);
        lines("/plot clear", &town.anna());
        assert_eq!(has_backup(), [false]);
        lines("/plot backup save", &town.anna());
        assert_eq!(has_backup(), [true]);
    }

    #[test]
    fn a_backup_is_brought_back_by_its_number() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        assert_eq!(
            lines("/plot backup list", &town.ordinary(1)),
            ["There are no backups of plot 1;1."]
        );
        let gone = Backup {
            gone_ms: Some(1),
            ..backup(&town, Why::Delete, 200_000)
        };
        town.backups(vec![
            backup(&town, Why::Clear, 300_000),
            gone,
            backup(&town, Why::Asked, 100_000),
        ]);
        let all = lines("/plot backup", &town.ordinary(1));
        assert_eq!(all.len(), 3, "{all:?}");
        assert!(all[1].contains("before /plot clear by Anna"), "{all:?}");
        assert_eq!(lines("/plot backup list", &town.anna()).len(), 4);

        let told = confirmed("/plot backup load 2", &town.ordinary(1));
        assert!(
            told[0].starts_with("Bring back this backup of plot 1;1? "),
            "{told:?}"
        );
        let [Order::Load { file, .. }] = &town.done()[..] else {
            panic!("{told:?}");
        };
        assert_eq!(&**file, "100000");
        assert_eq!(
            lines("/plot backup load 3", &town.ordinary(1)),
            ["Plot 1;1 has no backup 3. /plot backup list shows all."]
        );

        // The answer is about one backup, whatever number it has by then.
        lines("/plot backup load 1", &town.ordinary(1));
        town.backups(vec![backup(&town, Why::Clear, 400_000)]);
        lines("/plot confirm", &town.ordinary(1));
        assert_eq!(town.done(), []);
        town.change(1, 1, |plot| plot.set_owner(BEN));
        assert!(lines("/plot backup", &town.ordinary(1))[0].starts_with("Plot 1;1 is not yours."));
    }

    #[test]
    fn only_missing_beings_come_back_from_ground_that_has_arrived() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        let arrived = Backup {
            seed: Some(7),
            ..backup(&town, Why::Arrived, 2)
        };
        town.backups(vec![arrived, backup(&town, Why::Asked, 1)]);
        // Nothing is lost by it, so nobody is asked.
        assert_eq!(
            lines("/plot backup load 1 missing", &town.ordinary(1)),
            ["What is missing on plot 1;1 is being brought back."]
        );
        let done = town.done();
        let [
            Order::Load {
                seed: 7,
                only_missing: true,
                ..
            },
        ] = done[..]
        else {
            panic!("{done:?}");
        };
        assert_eq!(
            lines("/plot backup load 2 missing", &town.ordinary(1)),
            [
                "Only from a backup of how the plot came here can missing beings be brought back. Backup 2 is another one."
            ]
        );
        assert_eq!(town.done(), []);
    }

    #[test]
    fn a_backup_fits_only_a_plot_of_its_shape() {
        let town = Town::new();
        town.plot(1, 1, ANNA);
        town.plot(2, 1, ANNA);
        town.backups(vec![backup(&town, Why::Asked, 1)]);
        lines("/plot merge east", &town.anna());
        town.done();
        assert_eq!(
            lines("/plot backup load 1", &town.anna()),
            [
                "This backup was made when plot 1;1 had another shape. It fits only when the same plots are joined as then."
            ]
        );
        assert_eq!(town.done(), []);
        // What was given up can be brought back by admins.
        town.backups(vec![backup(&Town::new(), Why::Delete, 1)]);
        assert!(lines("/plot 5;5 backup load 1", &town.ordinary(1))[0].starts_with("You may not"));
        lines("/plot 5;5 backup load 1", &town.anna());
        assert_eq!(town.done().len(), 1);
    }
}
