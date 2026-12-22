//! The learner's local calendar. No crate here has a time zone, so the host says
//! what day an instant falls on and where its hour began.

/// The host's calendar.
pub trait LocalDay {
    /// `YYYY-MM-DD` for an epoch-milliseconds timestamp, in the host's zone.
    fn local_day(&self, at: f64) -> String;

    /// The epoch milliseconds at which the local hour holding `at` began: not
    /// a UTC hour, since some zones start theirs at :30.
    fn local_hour(&self, at: f64) -> f64;
}

const HOUR_MS: f64 = 3_600_000.0;

/// The UTC calendar, for the golden fixtures and tests.
#[derive(Debug, Clone, Copy, Default)]
pub struct Utc;

impl LocalDay for Utc {
    fn local_day(&self, at: f64) -> String {
        // `new Date(at)` truncates towards zero before it does anything else.
        day_name((at.trunc() / 86_400_000.0).floor() as i64)
    }

    fn local_hour(&self, at: f64) -> f64 {
        (at.trunc() / HOUR_MS).floor() * HOUR_MS
    }
}

/// A day counted from 1970-01-01, as `YYYY-MM-DD` (Howard Hinnant's algorithm).
pub fn day_name(number: i64) -> String {
    let z = number + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{day:02}")
}

/// The inverse of [`day_name`]; `None` for anything but a `YYYY-MM-DD`.
pub fn day_number(day: &str) -> Option<i64> {
    let mut parts = day.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let (year, month, date) = (parts.next()??, parts.next()??, parts.next()??);
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + date - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

/// Idle days a streak survives. They do not count towards it.
const STREAK_GRACE: i64 = 2;

/// Runs of active days, in days on which something happened.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Streaks {
    /// The run still going today; 0 once the last active day is out of grace.
    pub current: usize,
    pub longest: usize,
}

/// `days` are `YYYY-MM-DD`, oldest first, each once.
pub fn streaks<'d>(days: impl Iterator<Item = &'d str>, today: &str) -> Streaks {
    let mut run = 0;
    let mut longest = 0;
    let mut last: Option<i64> = None;
    for day in days.filter_map(day_number) {
        let goes_on = last.is_some_and(|last| day - last <= STREAK_GRACE + 1);
        run = if goes_on { run + 1 } else { 1 };
        longest = longest.max(run);
        last = Some(day);
    }
    let alive = last
        .zip(day_number(today))
        .is_some_and(|(last, today)| today - last <= STREAK_GRACE);
    Streaks {
        current: if alive { run } else { 0 },
        longest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(days: &[&str], today: &str) -> (usize, usize) {
        let streaks = streaks(days.iter().copied(), today);
        (streaks.current, streaks.longest)
    }

    #[test]
    fn a_streak_forgives_two_idle_days_and_crosses_months() {
        assert_eq!(run(&[], "2026-08-23"), (0, 0));
        for (days, today, length) in [
            (
                vec!["2026-08-21", "2026-08-22", "2026-08-23"],
                "2026-08-23",
                3,
            ),
            (
                vec!["2026-08-19", "2026-08-22", "2026-08-23"],
                "2026-08-23",
                3,
            ),
            (vec!["2025-12-31", "2026-01-01"], "2026-01-01", 2),
            (
                vec!["2024-02-28", "2024-02-29", "2024-03-01"],
                "2024-03-01",
                3,
            ),
        ] {
            assert_eq!(run(&days, today), (length, length), "{days:?}");
        }
        assert_eq!(run(&["2026-08-19", "2026-08-23"], "2026-08-23"), (1, 1));
    }

    #[test]
    fn a_streak_is_over_once_the_last_active_day_is_more_than_two_days_ago() {
        let days = ["2026-08-21", "2026-08-22", "2026-08-23"];
        assert_eq!(run(&days, "2026-08-25"), (3, 3));
        assert_eq!(run(&days, "2026-08-26"), (0, 3));
        assert_eq!(run(&days, "2026-09-23"), (0, 3));
        // A device whose clock runs ahead.
        assert_eq!(run(&days, "2026-08-22"), (3, 3));
    }

    #[test]
    fn the_longest_run_need_not_be_the_last() {
        let days = [
            "2024-03-10",
            "2024-03-11",
            "2024-03-14",
            "2024-03-20",
            "2024-03-21",
        ];
        assert_eq!(run(&days, "2024-03-21"), (2, 3));
    }

    #[test]
    fn a_day_and_its_number_are_inverses() {
        for day in ["1969-12-31", "1970-01-01", "2000-02-29", "2024-12-31"] {
            assert_eq!(day_name(day_number(day).unwrap()), day);
        }
        assert_eq!(day_number("yesterday"), None);
    }

    #[test]
    fn buckets_by_utc_day() {
        assert_eq!(Utc.local_day(0.0), "1970-01-01");
        assert_eq!(Utc.local_day(1710061260000.0), "2024-03-10");
        // 23:59:59.999 and the next millisecond are different days.
        assert_eq!(Utc.local_day(1710115199999.0), "2024-03-10");
        assert_eq!(Utc.local_day(1710115200000.0), "2024-03-11");
        assert_eq!(Utc.local_day(951782400000.0), "2000-02-29");
    }

    #[test]
    fn hours_start_on_the_utc_hour() {
        assert_eq!(Utc.local_hour(1710061260000.0), 1710061200000.0);
        assert_eq!(Utc.local_hour(1710061200000.0), 1710061200000.0);
        assert_eq!(Utc.local_hour(1710064799999.0), 1710061200000.0);
        assert_eq!(Utc.local_hour(-1.0), -3_600_000.0);
    }
}
