//! The time at the start of a log line, as Go's `log` package writes it.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The seconds of a day.
const DAY: u64 = 86_400;

/// `at` as `2006/01/02 15:04:05 `, in UTC. A time before 1970 is 1970.
#[must_use]
pub fn stamp(at: SystemTime) -> String {
    let ([year, month, day, hour, minute, second], _) = parts(at);
    format!("{year:04}/{month:02}/{day:02} {hour:02}:{minute:02}:{second:02} ")
}

/// `at` as Go's `Time.String` writes a time in UTC without a monotonic
/// reading: `2006-01-02 15:04:05.999999999 +0000 UTC`, where the
/// fraction loses its trailing zeros, and the dot with it.
#[must_use]
pub fn go_time(at: SystemTime) -> String {
    let ([year, month, day, hour, minute, second], nanos) = parts(at);
    let mut fraction = format!(".{nanos:09}");
    while fraction.ends_with('0') {
        fraction.pop();
    }
    if fraction == "." {
        fraction.clear();
    }
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}{fraction} +0000 UTC")
}

/// `at` as the header `Date` of HTTP has it, as Go's `net/http` writes
/// it: `Mon, 02 Jan 2006 15:04:05 GMT`.
#[must_use]
pub fn http_date(at: SystemTime) -> String {
    const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let ([year, month, day, hour, minute, second], _) = parts(at);
    let days = at
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
        / DAY;
    // 1 January 1970 was a Thursday.
    let weekday = usize::try_from((days + 4) % 7)
        .ok()
        .and_then(|at| WEEKDAYS.get(at));
    let name = usize::try_from(month.saturating_sub(1))
        .ok()
        .and_then(|at| MONTHS.get(at));
    let (weekday, name) = (weekday.unwrap_or(&"Thu"), name.unwrap_or(&"Jan"));
    format!("{weekday}, {day:02} {name} {year:04} {hour:02}:{minute:02}:{second:02} GMT")
}

/// The year, month, day, hour, minute and second of `at` in UTC, and
/// its nanoseconds. A time before 1970 is 1970.
fn parts(at: SystemTime) -> ([u64; 6], u32) {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    let (days, second) = (since.as_secs() / DAY, since.as_secs() % DAY);
    let (year, month, day) = civil(days);
    let clock = [second / 3600, second / 60 % 60, second % 60];
    let [hour, minute, second] = clock;
    (
        [year, month, day, hour, minute, second],
        since.subsec_nanos(),
    )
}

/// The year, month and day that is `days` days after 1 January 1970, by
/// Howard Hinnant's `civil_from_days`: it counts in years that start on
/// 1 March, so that the leap day is the last day of one.
const fn civil(days: u64) -> (u64, u64, u64) {
    // Days since 1 March of the year 0, in eras of 400 years.
    let since = days + 719_468;
    let (era, day_of_era) = (since / 146_097, since % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::{go_time, http_date, stamp};

    /// The times are from `date -u -d @N`.
    const CASES: [(u64, &str); 9] = [
        (0, "1970/01/01 00:00:00 "),
        (59, "1970/01/01 00:00:59 "),
        (86_399, "1970/01/01 23:59:59 "),
        (951_782_400, "2000/02/29 00:00:00 "),
        (951_868_800, "2000/03/01 00:00:00 "),
        (1_136_214_245, "2006/01/02 15:04:05 "),
        (1_709_251_199, "2024/02/29 23:59:59 "),
        (1_796_727_023, "2026/12/08 10:50:23 "),
        (4_107_542_400, "2100/03/01 00:00:00 "),
    ];

    #[test]
    fn a_time_is_written_as_go_writes_it() {
        for (seconds, want) in CASES {
            let at = UNIX_EPOCH + Duration::from_secs(seconds);
            assert_eq!(stamp(at), want, "{seconds}");
        }
        let at = UNIX_EPOCH + Duration::new(1_136_214_245, 120_000_000);
        assert_eq!(go_time(at), "2006-01-02 15:04:05.12 +0000 UTC");
        let whole = UNIX_EPOCH + Duration::from_secs(1_136_214_245);
        assert_eq!(go_time(whole), "2006-01-02 15:04:05 +0000 UTC");
        let before = UNIX_EPOCH - Duration::from_secs(1);
        assert_eq!(stamp(before), "1970/01/01 00:00:00 ");
    }

    #[test]
    fn dates_of_answers_are_written_as_go_writes_them() {
        let at = |secs| UNIX_EPOCH + Duration::from_secs(secs);
        assert_eq!(http_date(at(0)), "Thu, 01 Jan 1970 00:00:00 GMT");
        // From gopls's answer of 2026-12-19.
        assert_eq!(
            http_date(at(1_797_685_112)),
            "Sat, 19 Dec 2026 12:58:32 GMT"
        );
        assert_eq!(http_date(at(951_782_400)), "Tue, 29 Feb 2000 00:00:00 GMT");
    }
}
