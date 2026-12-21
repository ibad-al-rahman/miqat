use super::HijriDate;
use chrono::DateTime;

pub type FastingReason = miqat::hijri::fasting::FastingReason;

#[uniffi::remote(Enum)]
pub enum FastingReason {
    Monday,
    Thursday,
    WhiteDay,
    Tasua,
    Ashura,
    Shaban,
    SixOfShawwal,
    DayOfArafah,
}

pub type ForbiddenFastingReason = miqat::hijri::fasting::ForbiddenFastingReason;

#[uniffi::remote(Enum)]
pub enum ForbiddenFastingReason {
    EidAlFitr,
    EidAlAdha,
    DayOfTashreeq,
}

pub type FastingStatus = miqat::hijri::fasting::FastingStatus;

#[uniffi::remote(Enum)]
pub enum FastingStatus {
    Forbidden { reason: ForbiddenFastingReason },
    Obligatory,
    Recommended { reasons: Vec<FastingReason> },
    Permissible,
}

/// A day in a fasting schedule.
#[derive(uniffi::Record)]
pub struct FastingDay {
    /// Midnight UTC of the day, as a Unix timestamp in seconds.
    pub gregorian_timestamp_secs: i64,
    pub hijri_date: HijriDate,
    pub status: FastingStatus,
}

/// Returns the ruling on fasting the UTC date of `timestamp_secs`.
///
/// Forbidden days take precedence over Ramadan, and Ramadan over recommended
/// days. Returns `None` if the timestamp is out of range.
#[uniffi::export]
pub fn fasting_status(timestamp_secs: i64) -> Option<FastingStatus> {
    let date = DateTime::from_timestamp_secs(timestamp_secs)?.date_naive();
    Some(miqat::hijri::fasting::fasting_status(date))
}

/// Returns every day from the UTC date of `from_timestamp_secs` through `within_days`
/// days later, both ends included, whose status is not `Permissible`, in date order.
///
/// Returns an empty list if the timestamp is out of range.
#[uniffi::export(default(within_days = 30))]
pub fn fasting_schedule(from_timestamp_secs: i64, within_days: u32) -> Vec<FastingDay> {
    let Some(from) = DateTime::from_timestamp_secs(from_timestamp_secs) else {
        return Vec::new();
    };
    miqat::hijri::fasting::fasting_schedule(from.date_naive(), within_days)
        .into_iter()
        .map(|day| FastingDay {
            gregorian_timestamp_secs: day.gregorian_date.timestamp(),
            hijri_date: day.hijri_date,
            status: day.status,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn utc_secs(y: i32, m: u32, d: u32, hour: u32) -> i64 {
        NaiveDate::from_ymd_opt(y, m, d)
            .and_then(|date| date.and_hms_opt(hour, 0, 0))
            .expect("valid date and time")
            .and_utc()
            .timestamp()
    }

    #[test]
    fn fasting_status_uses_the_utc_date_of_the_timestamp() {
        // Eid al-Fitr 1451 falls on Monday 4 February 2030.
        let status = fasting_status(utc_secs(2030, 2, 4, 15));

        assert!(
            status
                == Some(FastingStatus::Forbidden {
                    reason: ForbiddenFastingReason::EidAlFitr
                })
        );
    }

    #[test]
    fn fasting_schedule_reports_days_at_midnight_utc() {
        // 9 Dhul Hijja 1447 (Arafah) through the 10th (Eid al-Adha).
        let days = fasting_schedule(utc_secs(2026, 5, 26, 15), 1);
        let stamps: Vec<_> = days.iter().map(|d| d.gregorian_timestamp_secs).collect();

        assert_eq!(stamps, [utc_secs(2026, 5, 26, 0), utc_secs(2026, 5, 27, 0)]);
    }

    #[test]
    fn out_of_range_timestamps_return_nothing() {
        assert!(fasting_status(i64::MAX).is_none());
        assert!(fasting_schedule(i64::MAX, 7).is_empty());
    }
}
