//! Days as they stand in the names of copies, by UTC.

const DAY_MS: i64 = 86_400_000;

/// The date of a moment, in milliseconds since 1970: `2026-12-24`.
pub(super) fn date(now_ms: i64) -> String {
    let mut day = now_ms.div_euclid(DAY_MS).max(0);
    let mut year = 1970;
    let is_leap = |year: i64| (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = |year| 365 + i64::from(is_leap(year));
    // A clock that is far off does not hold anything up.
    while day >= days(year) && year < 9999 {
        day -= days(year);
        year += 1;
    }
    let february = 28 + i64::from(is_leap(year));
    let months = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 1;
    for days in &months[..11] {
        if day < *days {
            break;
        }
        day -= days;
        month += 1;
    }
    format!("{year:04}-{month:02}-{:02}", day.min(30) + 1)
}

/// The same with the time of day, for the name of a file: `2026-12-24-153000`.
pub(super) fn moment(now_ms: i64) -> String {
    let seconds = now_ms.rem_euclid(DAY_MS) / 1000;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{}-{hours:02}{minutes:02}{:02}", date(now_ms), seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_those_of_the_calendar() {
        for (day, expected) in [
            (0, "1970-01-01"),
            (59, "1970-03-01"),
            (789, "1972-02-29"),
            (11_016, "2000-02-29"),
            (20_811, "2026-12-24"),
            (20_818, "2026-12-31"),
            (20_819, "2027-01-01"),
        ] {
            assert_eq!(date(day * DAY_MS), expected);
            assert_eq!(date((day + 1) * DAY_MS - 1), expected);
        }
        assert_eq!(moment(3_723_999), "1970-01-01-010203");
        assert_eq!(date(-5), "1970-01-01");
        assert_eq!(date(i64::MAX).len(), 10);
    }
}
