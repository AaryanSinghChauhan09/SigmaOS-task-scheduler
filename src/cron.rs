//! Cron expression parsing and next-run computation.
//!
//! Supports the standard 5-field cron format:
//! `minute hour day-of-month month day-of-week`
//! with `*`, `*/n`, `a`, `a-b`, `a-b/n`, and comma lists; month/day names.

use std::fmt;

/// A parsed cron schedule (5 fields).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronExpr {
    /// Minutes 0-59.
    pub minutes: Vec<u32>,
    /// Hours 0-23.
    pub hours: Vec<u32>,
    /// Days of month 1-31.
    pub dom: Vec<u32>,
    /// Months 1-12.
    pub months: Vec<u32>,
    /// Days of week 0-7 (0 and 7 = Sunday).
    pub dow: Vec<u32>,
}

/// Cron parse errors.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CronError {
    /// Wrong field count.
    #[error("cron needs 5 fields, got {0}")]
    Fields(usize),
    /// Bad field value.
    #[error("bad field {field}: {value}")]
    Field {
        /// Field name.
        field: &'static str,
        /// Offending text.
        value: String,
    },
    /// Empty allowed set.
    #[error("field {0} matches nothing")]
    Empty(&'static str),
}

const MONTHS: &[&str] = &[
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const DOWS: &[&str] = &["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/// Parse a 5-field cron expression.
pub fn parse(expr: &str) -> Result<CronExpr, CronError> {
    let fields: Vec<&str> = expr.split_whitespace().collect();
    if fields.len() != 5 {
        return Err(CronError::Fields(fields.len()));
    }
    let minutes = parse_field(fields[0], "minute", 0, 59, None)?;
    let hours = parse_field(fields[1], "hour", 0, 23, None)?;
    let dom = parse_field(fields[2], "day-of-month", 1, 31, None)?;
    let months = parse_field(fields[3], "month", 1, 12, Some(MONTHS))?;
    let mut dow = parse_field(fields[4], "day-of-week", 0, 7, Some(DOWS))?;
    // Normalize 7 → 0 (Sunday)
    dow.retain(|&d| d != 7);
    if dow.is_empty() && fields[4].contains('7') {
        dow.push(0);
    }
    if minutes.is_empty() {
        return Err(CronError::Empty("minute"));
    }
    if hours.is_empty() {
        return Err(CronError::Empty("hour"));
    }
    if dom.is_empty() {
        return Err(CronError::Empty("day-of-month"));
    }
    if months.is_empty() {
        return Err(CronError::Empty("month"));
    }
    if dow.is_empty() {
        return Err(CronError::Empty("day-of-week"));
    }
    Ok(CronExpr {
        minutes,
        hours,
        dom,
        months,
        dow,
    })
}

/// Validate a cron expression without full parse details.
pub fn validate(expr: &str) -> Result<(), CronError> {
    parse(expr).map(|_| ())
}

/// Expand a cron field to sorted unique values in [lo, hi].
fn parse_field(
    text: &str,
    name: &'static str,
    lo: u32,
    hi: u32,
    names: Option<&[&str]>,
) -> Result<Vec<u32>, CronError> {
    let mut out = std::collections::BTreeSet::new();
    for part in text.split(',') {
        expand_part(part, name, lo, hi, names, &mut out)?;
    }
    Ok(out.into_iter().collect())
}

fn val(s: &str, name: &'static str, names: Option<&[&str]>, base: u32) -> Result<u32, CronError> {
    let t = s.trim().to_lowercase();
    if let Some(list) = names {
        if let Some(i) = list.iter().position(|n| *n == t) {
            return Ok(base + i as u32);
        }
    }
    t.parse::<u32>().map_err(|_| CronError::Field {
        field: name,
        value: s.to_string(),
    })
}

fn expand_part(
    part: &str,
    name: &'static str,
    lo: u32,
    hi: u32,
    names: Option<&[&str]>,
    out: &mut std::collections::BTreeSet<u32>,
) -> Result<(), CronError> {
    let part = part.trim();
    if part == "*" {
        for v in lo..=hi {
            out.insert(v);
        }
        return Ok(());
    }
    // */n or a-b/n
    if let Some((range, step)) = part.split_once('/') {
        let step: u32 = step.parse().map_err(|_| CronError::Field {
            field: name,
            value: part.to_string(),
        })?;
        if step == 0 {
            return Err(CronError::Field {
                field: name,
                value: part.to_string(),
            });
        }
        let (a, b) = if range == "*" || range.is_empty() {
            (lo, hi)
        } else if let Some((x, y)) = range.split_once('-') {
            let a = val(
                x,
                name,
                names,
                if names.is_some() && matches!(name, "month") {
                    1
                } else {
                    0
                },
            )?;
            let b = val(
                y,
                name,
                names,
                if names.is_some() && matches!(name, "month") {
                    1
                } else {
                    0
                },
            )?;
            (a, b)
        } else {
            let a = val(
                range,
                name,
                names,
                if names.is_some() && matches!(name, "month") {
                    1
                } else {
                    0
                },
            )?;
            (a, hi)
        };
        let mut v = a;
        while v <= b && v <= hi {
            if v >= lo {
                out.insert(v);
            }
            v += step;
        }
        return Ok(());
    }
    if let Some((x, y)) = part.split_once('-') {
        let base = if names.is_some() && matches!(name, "month") {
            1
        } else {
            0
        };
        let a = val(x, name, names, base)?;
        let b = val(y, name, names, base)?;
        if a > b {
            return Err(CronError::Field {
                field: name,
                value: part.to_string(),
            });
        }
        for v in a..=b.min(hi) {
            if v >= lo {
                out.insert(v);
            }
        }
        return Ok(());
    }
    let base = if names.is_some() && matches!(name, "month") {
        1
    } else {
        0
    };
    let v = val(part, name, names, base)?;
    if v < lo || v > hi {
        return Err(CronError::Field {
            field: name,
            value: part.to_string(),
        });
    }
    out.insert(v);
    Ok(())
}

/// Compute the next unix time strictly after `after` matching the expr.
/// Iterates minute-by-minute with early termination (max ~4 years).
/// Uses a civil-from-days algorithm (Howard Hinnant) — no chrono dep.
pub fn next_after(expr: &CronExpr, after: u64) -> Option<u64> {
    let mut t = (after / 60) * 60 + 60; // next minute boundary
    let limit = t + 366 * 24 * 3600 * 4;
    while t <= limit {
        let (_y, mo, d, h, mi, wd) = civil(t);
        if expr.months.contains(&mo)
            && expr.dom.contains(&d)
            && expr.dow.contains(&wd)
            && expr.hours.contains(&h)
            && expr.minutes.contains(&mi)
        {
            return Some(t);
        }
        t += 60;
    }
    None
}

/// Days since epoch → (year, month, day, hour, min, weekday 0=Sun).
fn civil(ts: u64) -> (u32, u32, u32, u32, u32, u32) {
    let days = (ts / 86400) as i64;
    let secs = ts % 86400;
    let h = (secs / 3600) as u32;
    let mi = ((secs % 3600) / 60) as u32;
    // civil_from_days (Hinnant)
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if m <= 2 { y + 1 } else { y } as u32;
    // weekday: 1970-01-01 was Thursday (4)
    let wd = ((days + 4).rem_euclid(7)) as u32;
    (year, m, d, h, mi, wd)
}

/// Format unix time as UTC `YYYY-MM-DD HH:MM`.
pub fn fmt_time(ts: u64) -> String {
    let (y, mo, d, h, mi, _) = civil(ts);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}")
}

/// Parse `YYYY-MM-DD HH:MM` (UTC) to unix time.
pub fn parse_time(s: &str) -> Result<u64, String> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 2 {
        return Err("need 'YYYY-MM-DD HH:MM'".into());
    }
    let d: Vec<&str> = parts[0].split('-').collect();
    if d.len() != 3 {
        return Err("bad date".into());
    }
    let (y, mo, da): (i64, i64, i64) = (
        d[0].parse().map_err(|_| "bad year")?,
        d[1].parse().map_err(|_| "bad month")?,
        d[2].parse().map_err(|_| "bad day")?,
    );
    let t: Vec<&str> = parts[1].split(':').collect();
    if t.len() != 2 {
        return Err("bad time".into());
    }
    let (h, mi): (i64, i64) = (
        t[0].parse().map_err(|_| "bad hour")?,
        t[1].parse().map_err(|_| "bad minute")?,
    );
    if !(1..=12).contains(&mo) || !(1..=31).contains(&da) || h > 23 || mi > 59 {
        return Err("out of range".into());
    }
    // days_from_civil (Hinnant)
    let y = if mo <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if mo > 2 { mo - 3 } else { mo + 9 };
    let doy = (153 * mp + 2) / 5 + da - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Ok((days * 86400 + h * 3600 + mi * 60) as u64)
}

impl fmt::Display for CronExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} {} {} {}",
            field_str(&self.minutes, 0, 59),
            field_str(&self.hours, 0, 23),
            field_str(&self.dom, 1, 31),
            field_str(&self.months, 1, 12),
            field_str(&self.dow, 0, 7)
        )
    }
}

fn field_str(v: &[u32], lo: u32, hi: u32) -> String {
    // Compact: full range → "*", contiguous → "a-b", list → "a,b,c"
    if v.len() as u32 == hi - lo + 1 && v.first() == Some(&lo) {
        return "*".into();
    }
    // contiguous?
    let contiguous = v.windows(2).all(|w| w[1] == w[0] + 1);
    if contiguous && v.len() > 2 {
        return format!("{}-{}", v[0], v[v.len() - 1]);
    }
    v.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_star_fields() {
        // Arrange + Act
        let e = parse("* * * * *").unwrap();
        // Assert
        assert_eq!(e.minutes.len(), 60);
        assert_eq!(e.hours.len(), 24);
        assert_eq!(e.dom.len(), 31);
        assert_eq!(e.months.len(), 12);
        assert_eq!(e.dow.len(), 7);
    }

    #[test]
    fn parses_steps_and_lists() {
        // Arrange + Act
        let e = parse("*/15 9-17 1,15 jan,mar mon-fri").unwrap();
        // Assert
        assert_eq!(e.minutes, vec![0, 15, 30, 45]);
        assert_eq!(e.hours.len(), 9);
        assert_eq!(e.dom, vec![1, 15]);
        assert_eq!(e.months, vec![1, 3]);
        assert_eq!(e.dow, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn rejects_bad_field_count() {
        // Arrange + Act + Assert
        assert_eq!(parse("* * *"), Err(CronError::Fields(3)));
    }

    #[test]
    fn rejects_out_of_range() {
        // Arrange + Act + Assert
        assert!(parse("61 * * * *").is_err());
        assert!(parse("* 25 * * *").is_err());
        assert!(parse("* * 0 * *").is_err());
    }

    #[test]
    fn next_run_minute_cron() {
        // Arrange — 2024-01-01 00:00 UTC = 1704067200 (Monday)
        let e = parse("30 14 * * *").unwrap();
        // Act
        let next = next_after(&e, 1704067200).unwrap();
        // Assert — same day 14:30
        assert_eq!(fmt_time(next), "2024-01-01 14:30");
    }

    #[test]
    fn next_run_weekday_only() {
        // Arrange — Monday 2024-01-01; cron Mon-Fri 09:00
        let e = parse("0 9 * * mon-fri").unwrap();
        // Act — after Friday 2024-01-05 10:00 → Monday 2024-01-08 09:00
        let fri = parse_time("2024-01-05 10:00").unwrap();
        let next = next_after(&e, fri).unwrap();
        // Assert
        assert_eq!(fmt_time(next), "2024-01-08 09:00");
    }

    #[test]
    fn next_run_dom_month() {
        // Arrange — 1st of month at 00:00
        let e = parse("0 0 1 * *").unwrap();
        // Act — after 2024-01-15 → 2024-02-01
        let t = parse_time("2024-01-15 12:00").unwrap();
        let next = next_after(&e, t).unwrap();
        // Assert
        assert_eq!(fmt_time(next), "2024-02-01 00:00");
    }

    #[test]
    fn parse_and_fmt_time_roundtrip() {
        // Arrange + Act + Assert
        let ts = parse_time("2024-06-15 13:45").unwrap();
        assert_eq!(fmt_time(ts), "2024-06-15 13:45");
    }

    #[test]
    fn display_compacts() {
        // Arrange + Act + Assert
        let e = parse("*/5 * * * *").unwrap();
        let s = e.to_string();
        assert!(s.starts_with("0,5,10"));
    }
}
