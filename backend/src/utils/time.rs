//! Shop time is always India Standard Time, wherever the server runs.
//! Days are "YYYY-MM-DD", timestamps "YYYY-MM-DD HH:MM:SS" (both IST, sortable as strings).
use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

fn ist() -> FixedOffset {
    FixedOffset::east_opt(5 * 3600 + 30 * 60).expect("valid IST offset")
}

pub fn now_ist() -> DateTime<FixedOffset> {
    Utc::now().with_timezone(&ist())
}

/// Current IST timestamp, shifted by `offset`.
pub fn ist_timestamp_at(offset: Duration) -> String {
    (now_ist() + offset).format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn ist_timestamp() -> String {
    ist_timestamp_at(Duration::zero())
}

/// Today in IST, shifted by whole days.
pub fn ist_day(offset_days: i64) -> String {
    (now_ist() + Duration::days(offset_days)).format("%Y-%m-%d").to_string()
}

fn parse_day(day: &str) -> NaiveDate {
    NaiveDate::parse_from_str(day, "%Y-%m-%d").unwrap_or_else(|_| now_ist().date_naive())
}

pub fn add_days(day: &str, n: i64) -> String {
    (parse_day(day) + Duration::days(n)).format("%Y-%m-%d").to_string()
}

/// 0 = Sunday … 6 = Saturday.
pub fn weekday_of(day: &str) -> u32 {
    parse_day(day).weekday().num_days_from_sunday()
}

/// Day-of-month date in this month, or next month if it has passed ("15 tarikh").
pub fn next_day_of_month(today: &str, dom: u32) -> Option<String> {
    let t = parse_day(today);
    let this_month = NaiveDate::from_ymd_opt(t.year(), t.month(), dom);
    let target = match this_month {
        Some(d) if d >= t => Some(d),
        _ => {
            let (y, m) = if t.month() == 12 { (t.year() + 1, 1) } else { (t.year(), t.month() + 1) };
            NaiveDate::from_ymd_opt(y, m, dom)
        }
    };
    target.map(|d| d.format("%Y-%m-%d").to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Period {
    Today,
    Week,
    Month,
}

/// First day of the period containing `today`. Weeks start on Monday.
pub fn period_start(period: Period, today: &str) -> String {
    match period {
        Period::Today => today.to_string(),
        Period::Month => format!("{}01", &today[..8]),
        Period::Week => add_days(today, -(((weekday_of(today) + 6) % 7) as i64)),
    }
}

/// [from, to) timestamps for the period, up to the end of today.
pub fn period_range(period: Period, today: &str) -> (String, String) {
    (format!("{} 00:00:00", period_start(period, today)), format!("{} 00:00:00", add_days(today, 1)))
}
