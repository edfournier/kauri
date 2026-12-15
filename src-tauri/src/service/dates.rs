use chrono::{Days, Local, NaiveDate, SecondsFormat, Utc};

use crate::error::{AppError, AppResult};

const DATE_FORMAT: &str = "%Y-%m-%d";

fn digits(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn parse_month(month: &str) -> Option<(u32, u32)> {
    let (year, month) = month.split_once('-')?;
    if year.len() != 4 || month.len() != 2 {
        return None;
    }

    let (year, month) = (digits(year)?, digits(month)?);
    (1..=12).contains(&month).then_some((year, month))
}

fn is_date(date: &str) -> Option<()> {
    let parsed = NaiveDate::parse_from_str(date, DATE_FORMAT).ok()?;
    (parsed.format(DATE_FORMAT).to_string() == date).then_some(())
}

pub(super) fn validated_month(month: &str) -> AppResult<&str> {
    parse_month(month)
        .map(|_| month)
        .ok_or_else(|| AppError::new("Enter a valid month."))
}

pub(super) fn validated_date(date: &str) -> AppResult<&str> {
    is_date(date)
        .map(|_| date)
        .ok_or_else(|| AppError::new("Enter a valid date."))
}

pub(super) fn now_timestamp() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub(super) fn today() -> String {
    Local::now().date_naive().format(DATE_FORMAT).to_string()
}

fn parse_date(date: &str) -> AppResult<NaiveDate> {
    NaiveDate::parse_from_str(date, DATE_FORMAT).map_err(|_| AppError::internal(format!("invalid date {date:?}")))
}

fn format_date(date: Option<NaiveDate>) -> AppResult<String> {
    date.map(|date| date.format(DATE_FORMAT).to_string())
        .ok_or_else(|| AppError::internal("date out of range"))
}

pub(super) fn days_before(date: &str, days: u64) -> AppResult<String> {
    format_date(parse_date(date)?.checked_sub_days(Days::new(days)))
}

#[cfg(test)]
pub(super) fn days_after(date: &str, days: u64) -> AppResult<String> {
    format_date(parse_date(date)?.checked_add_days(Days::new(days)))
}

pub(super) fn days_apart(first: &str, second: &str) -> AppResult<u64> {
    let days = (parse_date(first)? - parse_date(second)?).num_days();
    Ok(days.unsigned_abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_well_formed_months() {
        for month in ["2026-01", "2026-12", "1999-06"] {
            assert!(validated_month(month).is_ok(), "{month}");
        }
    }

    #[test]
    fn rejects_malformed_months() {
        for month in [
            "",
            "2026",
            "2026-1",
            "2026-13",
            "2026-00",
            "26-12",
            "2026/12",
            "2026-1a",
            "2026-12-01",
        ] {
            assert!(validated_month(month).is_err(), "{month}");
        }
    }

    #[test]
    fn accepts_real_dates_including_leap_days() {
        for date in ["2026-12-31", "2026-01-01", "2024-02-29", "2000-02-29"] {
            assert!(validated_date(date).is_ok(), "{date}");
        }
    }

    #[test]
    fn rejects_impossible_or_malformed_dates() {
        for date in [
            "",
            "2026-12-5",
            "2026-12-32",
            "2026-00-10",
            "2026-04-31",
            "2025-02-29",
            "1900-02-29",
            "2026-12",
            "2026-12-0x",
            "２０２６-12-01",
            "02026-1-15",
            "20261-1-1",
            "+2026-1-01",
            " 2026-1-01",
        ] {
            assert!(validated_date(date).is_err(), "{date}");
        }
    }

    #[test]
    fn counts_days_back_across_months_and_years() {
        assert_eq!(days_before("2026-12-13", 30).unwrap(), "2026-11-13");
        assert_eq!(days_before("2026-01-10", 30).unwrap(), "2025-12-11");
        assert_eq!(days_before("2024-03-01", 1).unwrap(), "2024-02-29");
        assert!(days_before("2026-13-01", 1).is_err());
    }

    #[test]
    fn counts_days_forward_and_between_dates() {
        assert_eq!(days_after("2026-12-30", 3).unwrap(), "2027-01-02");
        assert_eq!(days_apart("2026-12-30", "2027-01-02").unwrap(), 3);
        assert_eq!(days_apart("2027-01-02", "2026-12-30").unwrap(), 3);
        assert!(days_apart("2026-12-30", "bad").is_err());
    }

    #[test]
    fn today_is_a_valid_date() {
        assert!(validated_date(&today()).is_ok());
    }
}
