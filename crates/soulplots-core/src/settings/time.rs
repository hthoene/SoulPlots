//! How a time is written.

use std::fmt::Write as _;

use soulkit::config::{Rule, Text, Value};
use soulkit::message::Message;
use soulkit::settings;

const DAY: i64 = 86_400;

settings! {
    /// How the time is written at which a plot was claimed.
    pub struct TimeFormat {
        /// yyyy, MM and dd stand for the date, HH, mm and ss for the time.
        time_format: String = "MM/dd/yyyy HH:mm".to_owned() => Text; mark(normal),
        /// GMT, or how far a zone is ahead of it, such as GMT+2 or GMT-3:30.
        time_zone: Zone = Zone::GMT => ZoneRule; mark(normal),
    }
}

/// How far a time zone is ahead of GMT, in minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zone(i32);

/// The rule for a [`Zone`].
struct ZoneRule;

impl Zone {
    /// Greenwich.
    pub const GMT: Self = Self(0);

    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let rest = ["GMT", "UTC"]
            .iter()
            .find_map(|name| text.strip_prefix(name))
            .unwrap_or(text);
        if rest.is_empty() {
            return (!text.is_empty()).then_some(Self::GMT);
        }
        let (sign, rest) = match (rest.strip_prefix('+'), rest.strip_prefix('-')) {
            (Some(rest), _) => (1, rest),
            (_, Some(rest)) => (-1, rest),
            _ => return None,
        };
        let (hours, minutes) = rest.split_once(':').unwrap_or((rest, "0"));
        let number = |text: &str, most: u8| text.parse::<u8>().ok().filter(|&n| n <= most);
        let (hours, minutes) = (number(hours, 18)?, number(minutes, 59)?);
        Some(Self(sign * (i32::from(hours) * 60 + i32::from(minutes))))
    }
}

impl Rule for ZoneRule {
    type Value = Zone;

    fn read(&self, value: &Value<'_>) -> Result<Zone, Message> {
        let zone = value.as_str().and_then(Zone::parse);
        zone.ok_or_else(|| Message::new("setup.not-zone"))
    }

    fn write(&self, zone: &Zone) -> String {
        let (sign, minutes) = (if zone.0 < 0 { '-' } else { '+' }, zone.0.abs());
        match (minutes / 60, minutes % 60) {
            (0, 0) => "\"GMT\"".to_owned(),
            (hours, 0) => format!("\"GMT{sign}{hours}\""),
            (hours, minutes) => format!("\"GMT{sign}{hours}:{minutes:02}\""),
        }
    }
}

impl TimeFormat {
    /// A moment in milliseconds since 1970, in this form.
    pub fn write(&self, ms: i64) -> String {
        let seconds = ms.div_euclid(1000);
        let seconds = seconds.saturating_add(i64::from(self.time_zone.0) * 60);
        let (year, month, day) = date(seconds.div_euclid(DAY));
        let of_day = seconds.rem_euclid(DAY);
        let mut out = String::new();
        let mut rest = self.time_format.as_str();
        while let Some(letter) = rest.chars().next() {
            let run = rest.len() - rest.trim_start_matches(letter).len();
            let number = match letter {
                'y' => year,
                'M' => month,
                'd' => day,
                'H' => of_day / 3600,
                'm' => of_day / 60 % 60,
                's' => of_day % 60,
                _ => {
                    out.push_str(&rest[..run]);
                    rest = &rest[run..];
                    continue;
                }
            };
            // `yy` is the year without its century.
            let is_short = letter == 'y' && run == 2;
            let number = if is_short { number % 100 } else { number };
            // Writing into a text never fails.
            let _ = write!(out, "{number:0width$}", width = run.min(9));
            rest = &rest[run..];
        }
        out
    }
}

/// Year, month and day of the day with this number, 1970-01-01 being 0.
fn date(day: i64) -> (i64, i64, i64) {
    // Counted from the first of March 0, so that the leap day is the last one of a year. 400 years
    // always have as many days.
    const CYCLE: i64 = 146_097;
    let day = day.saturating_add(719_468);
    let (cycle, day) = (day.div_euclid(CYCLE), day.rem_euclid(CYCLE));
    let year = (day - day / 1460 + day / 36_524 - day / (CYCLE - 1)) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let first = (153 * month + 2) / 5;
    let is_next_year = month >= 10;
    let month = if is_next_year { month - 9 } else { month + 3 };
    let year = year + cycle * 400 + i64::from(is_next_year);
    (year, month, day - first + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_written_in_the_form_and_zone_of_the_settings() {
        let write = |form: &str, zone: &str, ms| {
            let format = TimeFormat {
                time_format: form.to_owned(),
                time_zone: Zone::parse(zone).unwrap(),
            };
            format.write(ms)
        };
        let moment = 1_798_071_303_500;
        assert_eq!(write("MM/dd/yyyy HH:mm", "GMT", moment), "12/24/2026 00:15");
        assert_eq!(
            write("d.M.yy, HH:mm:ss", "GMT-3:30", moment),
            "23.12.26, 20:45:03"
        );
        assert_eq!(write("yyyy-MM-dd", "+2", 951_782_400_000), "2000-02-29");
        assert_eq!(write("yyyy-MM-dd HH", "UTC", -1), "1969-12-31 23");
        write("yyyy", "GMT", i64::MIN);
        write("yyyy", "GMT+18", i64::MAX);
    }

    #[test]
    fn a_zone_is_read_as_it_is_written() {
        for (text, written) in [
            ("UTC", "\"GMT\""),
            ("GMT+2", "\"GMT+2\""),
            ("-03:30", "\"GMT-3:30\""),
        ] {
            let zone = Zone::parse(text).unwrap();
            assert_eq!(ZoneRule.write(&zone), written);
            assert_eq!(Zone::parse(written.trim_matches('"')), Some(zone));
        }
        for wrong in ["", "Berlin", "GMT2", "GMT+19", "GMT+1:60"] {
            assert_eq!(Zone::parse(wrong), None, "{wrong}");
        }
    }
}
