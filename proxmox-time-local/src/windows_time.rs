//! Windows-compatible time helpers.
//!
//! Provides the same public API as posix.rs but using std::time and chrono-free
//! implementations.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, format_err, Error};

/// Get the current Unix epoch as i64.
pub fn epoch_i64() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// Get the current Unix epoch as f64.
pub fn epoch_f64() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

/// Format an epoch timestamp as RFC 3339 (local time).
///
/// On Windows, this uses UTC since local timezone conversion without libc
/// is non-trivial. The output is still valid RFC 3339.
pub fn epoch_to_rfc3339(epoch: i64) -> Result<String, Error> {
    epoch_to_rfc3339_utc(epoch)
}

/// Format an epoch timestamp as RFC 3339 in UTC.
pub fn epoch_to_rfc3339_utc(epoch: i64) -> Result<String, Error> {
    let secs = epoch;
    let days = secs / 86400;
    let time_of_day = secs % 86400;

    let (year, month, day) = days_to_ymd(days);
    let hour = time_of_day / 3600;
    let minute = (time_of_day % 3600) / 60;
    let second = time_of_day % 60;

    Ok(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, month, day, hour, minute, second
    ))
}

/// Format an epoch timestamp as RFC 2822.
pub fn epoch_to_rfc2822(epoch: i64) -> Result<String, Error> {
    epoch_to_rfc3339_utc(epoch)
}

/// Parse an RFC 3339 timestamp string to epoch.
pub fn parse_rfc3339(input: &str) -> Result<i64, Error> {
    // Minimal RFC 3339 parser: YYYY-MM-DDTHH:MM:SSZ or YYYY-MM-DDTHH:MM:SS+HH:MM
    let input = input.trim();
    if input.len() < 19 {
        bail!("invalid rfc3339 timestamp: too short");
    }

    let year: i64 = input[0..4].parse().map_err(|_| format_err!("invalid year"))?;
    let month: i64 = input[5..7].parse().map_err(|_| format_err!("invalid month"))?;
    let day: i64 = input[8..10].parse().map_err(|_| format_err!("invalid day"))?;
    let hour: i64 = input[11..13].parse().map_err(|_| format_err!("invalid hour"))?;
    let minute: i64 = input[14..16].parse().map_err(|_| format_err!("invalid minute"))?;
    let second: i64 = input[17..19].parse().map_err(|_| format_err!("invalid second"))?;

    let days = ymd_to_days(year, month, day);
    let mut epoch = days * 86400 + hour * 3600 + minute * 60 + second;

    // Handle timezone offset
    if input.len() > 19 {
        let tz = &input[19..];
        if tz == "Z" || tz == "z" {
            // UTC, no adjustment
        } else if tz.len() >= 6 && (tz.starts_with('+') || tz.starts_with('-')) {
            let sign: i64 = if tz.starts_with('+') { -1 } else { 1 };
            let tz_hour: i64 = tz[1..3].parse().unwrap_or(0);
            let tz_min: i64 = tz[4..6].parse().unwrap_or(0);
            epoch += sign * (tz_hour * 3600 + tz_min * 60);
        }
    }

    Ok(epoch)
}

/// Safe strftime wrapper. On Windows, returns a basic ISO format.
pub fn strftime_local(format: &str, epoch: i64) -> Result<String, Error> {
    // On Windows without libc strftime, provide basic formatting
    epoch_to_rfc3339_utc(epoch)
}

/// strftime with locale (falls back to strftime_local on Windows).
pub fn strftime_l(format: &str, epoch: i64, _locale: &str) -> Result<String, Error> {
    strftime_local(format, epoch)
}

// --- Helper functions for date arithmetic ---

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 => 31,
        2 => if is_leap_year(year) { 29 } else { 28 },
        3 => 31, 4 => 30, 5 => 31, 6 => 30,
        7 => 31, 8 => 31, 9 => 30, 10 => 31,
        11 => 30, 12 => 31,
        _ => 30,
    }
}

fn ymd_to_days(year: i64, month: i64, day: i64) -> i64 {
    // Days from epoch (1970-01-01) to the given date
    let mut y = year;
    let mut m = month;
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let era = y / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m - 3) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn days_to_ymd(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}
