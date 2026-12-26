//! `/plot import`: takes over the folder of the plugin admins come from. The command only looks and
//! writes down; everything comes into its place at the next start.

use std::path::{Path, PathBuf};

use soulkit::arguments;
use soulkit::command::kind::Words;
use soulkit::command::{Optional, Outcome, Switch};
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulplots_core::import::{Lost, NewArea, Now, Old, Plan, Staged, find};
use soulplots_core::plot::{Plot, Role};
use soulplots_core::view::Area;

use crate::{Asker, Command, PLOT, Server, SoulPlots, look};

/// The folder if none is named.
const FOLDER: &str = "PlotSquared";
/// Plots named in one line of the answer; the file with everything names all of them.
const PLOTS: usize = 5;
/// Lines about what is lost in the answer.
const LINES: usize = 15;
/// So many plots are shown with their members, so that an admin sees whether the right ones have
/// which rights.
const SAMPLES: usize = 3;

arguments! {
    struct Input for SoulPlots {
        only_shows: bool = Switch('n'),
        force: bool = Switch('f'),
        folder: Option<String> = Optional(Words),
    }
}

pub const COMMAND: Command = Command::new(&["import"], "soulplots.admin", |given, _| {
    let input = Input::read(given)?;
    Ok(Outcome::later(move |caller: Asker<'_>| {
        let server = &caller.own().server;
        let folder = input.folder.as_deref().unwrap_or(FOLDER);
        let Some(folder) = find(places(server.as_ref(), folder)) else {
            let why = if server.may_read(folder) {
                "admin.import.no-folder"
            } else {
                "admin.import.needs-grant"
            };
            return Err(Message::new(why).arg(folder).into());
        };
        let lines = take(caller, &folder, Old::open(&folder), input.only_shows, input.force);
        Ok(lines?.into())
    }))
})
.within(&PLOT)
.text("admin.import")
.takes(Input::PARAMS);

/// Where a path can lie: beside our folder, in it or anywhere.
pub(super) fn places(server: &dyn Server, path: &str) -> impl Iterator<Item = PathBuf> + use<> {
    let beside = server.plugins().map(|plugins| plugins.join(path));
    let others = [server.folder().join(path), PathBuf::from(path)];
    beside.into_iter().chain(others)
}

/// Off the tick: reads files, and waits for them.
pub(super) fn take(
    caller: Asker<'_>,
    from: &Path,
    old: Result<Old, Vec<Problem>>,
    only_shows: bool,
    force: bool,
) -> Result<Vec<Message>, Message> {
    let seen = caller.own();
    let server = &seen.server;
    let tables = server.read_tables();
    let tables = tables.ok_or_else(|| Message::new("admin.import.no-blocks"))?;
    let (areas, presets) = (server.areas(), server.presets());
    let now = Now {
        settings: &seen.settings,
        areas: &areas,
        presets: &presets,
        view: &seen.view,
        tables: &tables,
        now_ms: server.now_ms(),
    };
    let plan = match old.and_then(|old| Plan::new(&old, now)) {
        Ok(plan) => plan,
        Err(problems) => {
            let mut lines: Vec<_> = problems.iter().map(Problem::message).collect();
            lines.push(look::error(Message::new("admin.import.stopped")));
            return Ok(lines);
        }
    };
    let is_refused = plan.meets_plots() && !force;
    if is_refused && !only_shows {
        let taken = plan.areas.iter().filter(|area| area.before > 0);
        let taken = Message::listed(taken.map(|area| Message::text(&area.name)));
        return Err(Message::new("admin.import.exists").arg(taken));
    }
    if !only_shows && !plan.is_empty() {
        let written = Staged::of(&server.folder()).write(&plan, now.now_ms);
        written.map_err(|problem| problem.message())?;
    }

    let title = Message::new("admin.import.title").arg(from.display().to_string());
    let mut lines = vec![title.heading()];
    lines.extend(about(&plan));
    lines.extend(samples(caller, &plan));
    let lost = losses(&plan);
    let report = report(caller, &lines, &lost);
    lines.extend(shortened(&lost));
    lines.extend(report);
    if plan.is_empty() {
        lines.push(Message::new("admin.import.nothing"));
    } else if only_shows {
        lines.push(Message::new("admin.import.only-shown"));
        if is_refused {
            lines.push(look::error(Message::new("admin.import.needs-force")));
        }
    } else {
        lines.push(Message::new("admin.import.at-start"));
        let quiet = |key| Message::new(key).tone(Tone::Quiet);
        let has_world = |area: &&NewArea| area.settings.as_ref().is_some_and(|new| {
            !new.is_partial() && !new.is_augmented()
        });
        if let Some(area) = plan.areas.iter().find(has_world) {
            let world = area.world.to_ascii_lowercase();
            let command =
                format!("/soulshale config set worlds.minecraft:{world}.generation.switch true");
            lines.push(quiet("admin.import.generator").arg(command));
        }
        lines.push(quiet("admin.import.permissions"));
    }
    Ok(lines)
}

/// What comes over.
fn about(plan: &Plan) -> Vec<Message> {
    let area = |new: &NewArea| {
        let key = match (&new.settings, new.before) {
            (Some(_), _) => "admin.import.new-area",
            (None, 0) => "admin.import.area",
            (None, _) => "admin.import.more-plots",
        };
        let line = Message::new(key).arg(&*new.name);
        let line = line.arg(new.plots);
        if new.before > 0 {
            line.arg(new.before)
        } else {
            line
        }
    };
    let mut lines: Vec<_> = plan.areas.iter().map(area).collect();
    for (key, count) in [
        ("admin.import.clusters", plan.clusters),
        ("admin.import.presets", plan.presets.iter().count()),
        ("admin.import.players", plan.players.len()),
        ("admin.import.schematics", plan.schematics.len()),
        ("admin.import.backups", plan.backups.len()),
    ] {
        if count > 0 {
            lines.push(Message::new(key).arg(count));
        }
    }
    if !plan.settings.is_empty() {
        let values = plan.settings.iter();
        let values = values.map(|(key, value)| Message::text(format!("{key} = {value}")));
        lines.push(Message::new("admin.import.settings").arg(Message::listed(values)));
    }
    lines
}

/// The first plots with members, and who has which rights on them.
fn samples(caller: Asker<'_>, plan: &Plan) -> Vec<Message> {
    let plots = plan.view.areas().flat_map(|(_, area)| {
        let plots = area.plots.iter();
        plots.map(move |(_, plot)| (area, plot))
    });
    // Those that show the most come first.
    let lists = |plot: &Plot| {
        let roles = [Role::Trusted, Role::Added, Role::Denied];
        let used = roles.into_iter().filter(|role| {
            plot.members.everybody() == Some(*role) || plot.members.list(*role).len() > 0
        });
        used.collect::<Vec<_>>()
    };
    let mut best: Vec<(usize, &Area, &Plot)> = Vec::new();
    for (area, plot) in plots {
        let count = lists(plot).len();
        if count > 0 && (best.len() < SAMPLES || best[SAMPLES - 1].0 < count) {
            best.push((count, area, plot));
            best.sort_by_key(|(count, ..)| std::cmp::Reverse(*count));
            best.truncate(SAMPLES);
        }
    }
    let shown = best.into_iter().map(|(_, area, plot)| {
        let of = |role: Role| {
            let everybody = plot.members.everybody() == Some(role);
            let everybody = everybody.then(|| Message::text("*"));
            let named = plot.members.list(role).take(PLOTS);
            let named = named.map(|player| look::player(caller, player));
            let mut names: Vec<_> = everybody.into_iter().chain(named).collect();
            if plot.members.list(role).len() > PLOTS {
                names.push(Message::text("…"));
            }
            if names.is_empty() {
                names.push(Message::new("access.none"));
            }
            Message::listed(names)
        };
        let id = format!("{};{}", area.name, plot.id());
        let line = Message::new("admin.import.sample").arg(id);
        [Role::Trusted, Role::Added, Role::Denied]
            .into_iter()
            .fold(line, |line, role| line.arg(of(role)))
    });
    shown.collect()
}

/// Something that is not taken over: its line in the answer, and that in the file.
struct Loss([Message; 2]);

fn losses(plan: &Plan) -> Vec<Loss> {
    let settings = plan.problems.iter().map(|problem| {
        let line = problem.message();
        Loss([line.clone(), line])
    });
    settings.chain(plan.lost.iter().map(of_plots)).collect()
}

fn of_plots(lost: &Lost) -> Loss {
    let line = |most: usize| {
        let mut names: Vec<_> = lost.plots.iter().take(most).map(ToString::to_string).collect();
        if lost.plots.len() > most {
            names.push("…".to_owned());
        }
        let key = if names.is_empty() {
            "admin.import.in-area"
        } else {
            "admin.import.in-plots"
        };
        let line = Message::new(key).arg(lost.area.as_str()).arg(lost.what.clone().tone(Tone::Quiet));
        if names.is_empty() {
            line
        } else {
            line.arg(lost.plots.len()).arg(names.join(", "))
        }
    };
    Loss([line(PLOTS), line(usize::MAX)])
}

/// The first of what is lost.
fn shortened(lost: &[Loss]) -> Vec<Message> {
    if lost.is_empty() {
        return vec![Message::new("admin.import.complete")];
    }
    let mut lines = vec![look::error(Message::new("admin.import.lost").arg(lost.len()))];
    let shown = lost.iter().take(LINES);
    lines.extend(shown.map(|loss| loss.0[0].clone()));
    if lost.len() > LINES {
        let more = Message::new("admin.import.more").arg(lost.len() - LINES);
        lines.push(look::error(more));
    }
    lines
}

/// Writes everything into a file and says where that is.
fn report(caller: Asker<'_>, lines: &[Message], lost: &[Loss]) -> Option<Message> {
    if lost.is_empty() {
        return None;
    }
    let title = Message::new("admin.import.lost").arg(lost.len());
    let lost = lost.iter().map(|loss| loss.0[1].clone());
    let all: Vec<_> = lines.iter().cloned().chain([title]).chain(lost).collect();
    Some(match caller.own().server.write_report(&all) {
        Ok(file) => Message::new("admin.import.report").arg(file),
        Err(why) => look::error(why),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::testing::folder;
    use soulplots_core::import::{Staged, unchecked};

    use crate::testing::{ANNA, Town, lines};

    /// The original's own file, with plots of every kind.
    const PLOTS: &[u8] = include_bytes!("../../../soulplots-core/src/import/tests/original.db");
    const WORLDS: &str = "\
worlds:
  p1:
    plot: {size: 20, filling: stone, floor: stone, biome: plains}
    wall: {filling: stone, block: stone, block_claimed: stone, place_top_block: false}
    road: {width: 1, block: stone}
";

    #[test]
    fn it_shows_writes_down_and_asks_before_it_adds() {
        let town = Town::new();
        let plugins = folder("import-command");
        let own = plugins.join("soulplots");
        fs::create_dir_all(plugins.join("PlotSquared/config")).unwrap();
        fs::create_dir_all(&own).unwrap();
        town.lies_in(&own);
        let console = town.console();
        assert!(lines("/plot import", &console)[0].starts_with("There is no folder PlotSquared"));

        fs::write(plugins.join("PlotSquared/storage.db"), PLOTS).unwrap();
        let worlds = plugins.join("PlotSquared/config/worlds.yml");
        fs::write(&worlds, WORLDS).unwrap();
        let shown = lines("/plot import -n", &console);
        assert!(shown.contains(&"p1: new area, 16 plots".to_owned()), "{shown:#?}");
        assert!(shown.contains(&"Nothing has changed yet.".to_owned()));
        assert!(!Staged::of(&own).is_ready());
        assert!(town.report() > 0);

        let told = lines("/plot import", &console);
        assert_eq!(told.last().unwrap(), "Permissions begin with soulplots. now instead of plots., otherwise they have the same names.");
        assert!(Staged::of(&own).is_ready());

        // The world of this server has plots already.
        town.plot(1, 1, ANNA);
        fs::write(&worlds, "worlds:\n  world: {plot: {size: 10}, road: {width: 4}}\n").unwrap();
        let console = town.console();
        let refused = lines("/plot import", &console);
        assert!(refused[0].starts_with("There are plots already: world."), "{refused:?}");
        let forced = lines("/plot import -f", &console);
        assert_eq!(forced[1], "world: 0 plots that are missing; 1 are here already and stay");
    }

    #[test]
    fn an_admin_agrees_to_other_ground() {
        let town = Town::new();
        let own = folder("import-agree");
        town.lies_in(&own);
        assert!(lines("/plot import agree world", &town.console())[0].contains("world was compared"));
        fs::write(own.join("unchecked-areas.txt"), "world\nother\n").unwrap();
        town.edit(|area| area.is_unsure = true);
        town.plot(1, 1, ANNA);
        let refused = lines("/plot delete", &town.anna());
        assert!(refused[0].starts_with("Area world was taken over"), "{refused:?}");
        lines("/plot import agree world", &town.console());
        assert_eq!(unchecked(&own).into_iter().collect::<Vec<_>>(), ["other"]);
        assert_eq!(lines("/plot delete", &town.anna()).len(), 1);
    }
}
