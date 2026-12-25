//! `/plot debugexec`: how much work is in a plot, and weights for that from what players have rated.

use soulkit::arguments;
use soulkit::command::kind::{Choice, Whole};
use soulkit::command::{Before, Failure, Optional, Outcome, Required};
use soulkit::message::{Click, Message, Tone};
use soulplots_core::analysis::{LEAST_RATED, Metric, Values, calibrate};
use soulplots_core::plot::More;
use soulplots_core::settings::{Calibration, Expiry, Settings};

use crate::access::{self, Spot};
use crate::kind::OnePlot;
use crate::{Asker, Command, Effect, PLOT, SoulPlots, begin, look};

/// More plots make the weights no better.
const MOST: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Analyze,
    Calibrate,
}

const WHAT: Choice<What> = Choice(&[
    (&["analyze"], What::Analyze),
    (&["calibrate-analysis"], What::Calibrate),
]);

arguments! {
    struct Input for SoulPlots {
        plot: Option<Spot> = Before(OnePlot),
        what: What = Required(WHAT),
        percent: Option<u32> = Optional(Whole(0, 100)),
    }
}

pub const COMMAND: Command = Command::new(
    &["debugexec", "exec", "$"],
    "soulplots.admin",
    |given, call| {
        let (input, caller) = (Input::read(given)?, call.caller());
        match (input.what, input.percent) {
            (What::Analyze, _) => analyze(caller, access::spot(caller, input.plot)?),
            (What::Calibrate, None) => Err(Message::new("admin.analysis.no-percent").into()),
            (What::Calibrate, Some(percent)) => find_weights(caller, percent),
        }
    },
)
.within(&PLOT)
.takes(Input::PARAMS)
.text("admin.analysis");

/// The values of a plot, and what the rules of expiry make of them.
fn analyze(caller: Asker<'_>, spot: Spot) -> Result<Outcome<SoulPlots>, Failure> {
    let place = access::area(&caller.own().view, spot)?;
    if place.plots.at(spot.id).is_none() {
        return Err(Message::new("admin.analysis.unowned").into());
    }
    let (id, rules) = (begin::name(caller, spot), rules(&caller.own().settings));
    let answer = move |values: Vec<Option<Values>>| {
        let Some(Some(values)) = values.first() else {
            return vec![look::error(Message::new("admin.analysis.unknown").arg(id))];
        };
        let mut lines = vec![Message::new("admin.analysis.title").arg(id).heading()];
        for (at, metric) in Metric::ALL.into_iter().enumerate() {
            let line = Message::new("admin.analysis.metric").arg(look::value(metric.name()));
            let line = line.arg(look::value(values.means[at]));
            lines.push(line.arg(look::value(values.spreads[at])));
        }
        lines.extend(rules.into_iter().map(|(name, rule)| {
            let line = Message::new("admin.analysis.complexity")
                .arg(look::value(name))
                .arg(look::value(values.complexity(&rule.calibration)));
            let limit = if rule.threshold < 0 {
                Message::new("admin.analysis.no-threshold")
            } else {
                Message::new("admin.analysis.threshold").arg(look::value(rule.threshold))
            };
            Message::join([line, Message::text(" "), limit])
        }));
        lines
    };
    Ok(Outcome::Own(Effect::Measure {
        spots: vec![spot],
        answer: Box::new(answer),
    }))
}

/// The rules in force, or that would be if plots expired, with their names.
fn rules(settings: &Settings) -> Vec<(String, Expiry)> {
    let own = settings.auto_clear.iter();
    let own = own.map(|(name, rule)| (format!("auto-clear.{name}"), rule.clone()));
    let mut rules: Vec<_> = own.collect();
    if rules.is_empty() {
        let defaults = settings.auto_clear_defaults.clone();
        rules.push(("auto-clear-defaults".to_owned(), defaults));
    }
    rules
}

/// Measures rated plots and answers what to write into the settings.
fn find_weights(caller: Asker<'_>, percent: u32) -> Result<Outcome<SoulPlots>, Failure> {
    let (spots, ratings): (Vec<_>, Vec<_>) = rated(caller).into_iter().unzip();
    if spots.len() < LEAST_RATED {
        return Err(too_few(spots.len()).into());
    }
    let answer = move |values: Vec<Option<Values>>| {
        let measured = values.into_iter().zip(ratings);
        let measured: Vec<_> = measured
            .filter_map(|(values, rating)| Some((values?, rating)))
            .collect();
        if measured.len() < LEAST_RATED {
            return vec![look::error(too_few(measured.len()))];
        }
        let Some((weights, threshold)) = calibrate(&measured, percent) else {
            return vec![look::error(Message::new("admin.analysis.unrelated"))];
        };
        let title = Message::new("admin.analysis.found")
            .arg(look::value(measured.len()))
            .arg(look::value(percent));
        let copied = settings(&weights, threshold);
        let lines = copied.lines().map(|line| {
            let line = Message::text(line).tone(Tone::Accent);
            line.click(Click::Copy(copied.clone()))
        });
        [title].into_iter().chain(lines).collect()
    };
    Ok(Outcome::Own(Effect::Measure {
        spots,
        answer: Box::new(answer),
    }))
}

fn too_few(count: usize) -> Message {
    let line = Message::new("admin.analysis.too-few").arg(look::value(count));
    line.arg(look::value(LEAST_RATED))
}

/// Plots with ratings, and what players gave them on average.
fn rated(caller: Asker<'_>) -> Vec<(Spot, f64)> {
    let view = &caller.own().view;
    let open = view.loaded().filter(|(_, area)| area.is_open);
    let plots = open.flat_map(|(number, area)| {
        let plots = area.plots.iter();
        plots.filter_map(move |(_, plot)| {
            let (sum, count) = plot.more().map(More::points)?;
            let spot = Spot {
                area: number,
                id: plot.id(),
            };
            (count > 0).then(|| (spot, sum / f64::from(count)))
        })
    });
    plots.take(MOST).collect()
}

/// As they stand in `config.toml`.
fn settings(weights: &Calibration, threshold: i32) -> String {
    let (means, spreads) = weights.weights();
    let each = Metric::ALL.iter().zip(means.into_iter().zip(spreads));
    let each = each.map(|(metric, (mean, spread))| {
        let name = metric.name();
        format!("{name} = {mean}, {name}-sd = {spread}")
    });
    let each: Vec<_> = each.collect();
    format!(
        "[auto-clear-defaults]\nthreshold = {threshold}\ncalibration = {{ {} }}",
        each.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use soulkit::config::Section as _;
    use soulplots_core::plot::Rating;

    use super::*;
    use crate::testing::{ANNA, Town, lines};

    #[test]
    fn it_shows_the_values_and_what_the_rules_make_of_them() {
        let town = Town::new();
        town.plot(3, 1, ANNA);
        let console = || town.console();
        let told = lines("/plot 3;1 debugexec analyze", &console());
        assert_eq!(
            told,
            [
                "Work in plot 3;1, a hundred times what its columns have on average",
                "changes: 300, standard deviation 150",
                "faces: 200, standard deviation 0",
                "data: 300, standard deviation 0",
                "air: 30000, standard deviation 0",
                "variety: 250, standard deviation 10",
                "auto-clear-defaults: 150 in all. It asks for no threshold.",
            ]
        );
        town.settings(|settings| {
            settings.auto_clear.change("old", |rule| {
                rule.threshold = 700;
                rule.calibration.changes = 2;
            });
        });
        assert_eq!(
            lines("/plot 3;1 $ analyze", &console())[6],
            "auto-clear.old: 750 in all. Expired plots with less than 700 go."
        );
        assert_eq!(
            lines("/plot 4;1 exec analyze", &console()),
            ["Nobody owns this plot, so it does not expire."]
        );
        town.plot(-2, 0, ANNA);
        assert!(
            lines("/plot -2;0 exec analyze", &console())[0].starts_with("What is in plot -2;0")
        );
    }

    #[test]
    fn weights_from_ratings_fit_into_the_settings() {
        let town = Town::new();
        let line = "/plot debugexec calibrate-analysis 20";
        let console = || town.console();
        for x in 0..10 {
            town.plot(x, 0, ANNA);
            assert_eq!(
                lines(line, &console()),
                [format!(
                    "Only {x} plots have ratings and could be measured. At least 10 are needed."
                )]
            );
            town.change(x, 0, move |plot| {
                let points = Box::new([u8::try_from(x).unwrap()]);
                plot.edit_more(|more| more.ratings.push(Rating { player: 5, points }));
            });
        }
        let told = lines(line, &console());
        assert!(told[0].starts_with("Weights and a threshold from 10 rated plots"));
        let (read, problems) = Settings::parse("config.toml", &told[1..].join("\n"));
        assert_eq!(problems, []);
        let rule = &read.auto_clear_defaults;
        // Half of the changes are their spread, so they weigh twice as much.
        assert_eq!(rule.calibration, {
            Calibration::with_weights([500, 0, 0, 0, 0], [1000, 0, 0, 0, 0])
        });
        assert_eq!(rule.threshold, 200 * 500 + 100 * 1000);
        assert!(lines("/plot debugexec calibrate-analysis", &console())[0].contains("<percent>"));
    }
}
