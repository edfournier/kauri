use crate::error::{AppError, AppResult};

fn digits(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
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
    if date.len() != 10 || date.as_bytes()[7] != b'-' {
        return None;
    }

    let (year, month) = parse_month(date.get(..7)?)?;
    let day = digits(date.get(8..)?)?;
    (1..=days_in_month(year, month))
        .contains(&day)
        .then_some(())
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
        ] {
            assert!(validated_date(date).is_err(), "{date}");
        }
    }
}
