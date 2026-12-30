// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use time::OffsetDateTime;

#[must_use]
pub fn now() -> u64 {
    before(Duration::ZERO)
}

#[must_use]
pub fn before(elapsed: Duration) -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.saturating_sub(elapsed).as_secs())
}

#[must_use]
pub fn hour_now() -> u64 {
    now() / 3600
}

fn at(unix: u64) -> OffsetDateTime {
    i64::try_from(unix)
        .ok()
        .and_then(|unix| OffsetDateTime::from_unix_timestamp(unix).ok())
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

#[must_use]
pub fn day(unix: u64) -> String {
    let day = at(unix).date();
    format!(
        "{:04}-{:02}-{:02}",
        day.year(),
        u8::from(day.month()),
        day.day()
    )
}

#[must_use]
pub fn clock(unix: u64) -> String {
    let time = at(unix).time();
    format!("{:02}:{:02}", time.hour(), time.minute())
}

#[must_use]
pub fn stamp(unix: u64) -> String {
    format!("{} {} UTC", day(unix), clock(unix))
}

#[must_use]
pub fn iso(unix: u64) -> String {
    let second = at(unix).time().second();
    format!("{}T{}:{second:02}Z", day(unix), clock(unix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_written_in_utc() {
        assert_eq!(stamp(1_798_370_233), "2026-12-27 11:17 UTC");
        assert_eq!(iso(1_798_370_233), "2026-12-27T11:17:13Z");
        assert_eq!(day(0), "1970-01-01");
    }
}
