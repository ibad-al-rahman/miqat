pub mod fasting;

use chrono::DateTime;
use miqat::HijriDate as CoreHijriDate;

pub type IslamicEvent = miqat::IslamicEvent;

#[uniffi::remote(Enum)]
pub enum IslamicEvent {
    IslamicNewYear,
    Ashura,
    MawlidAlNabi,
    BattleOfHattin,
    BattleOfMutah,
    BattleOfTabuk,
    IsraAndMiraj,
    NisfShaban,
    FirstOfRamadan,
    BattleOfBadr,
    ConquestOfMecca,
    LaylatAlQadr,
    EidAlFitr,
    BattleOfUhud,
    DayOfArafah,
    EidAlAdha,
}

pub type HijriDate = miqat::HijriDate;

#[uniffi::remote(Record)]
pub struct HijriDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

/// An occurrence of an Islamic event with its associated Hijri date and Gregorian timestamp.
#[derive(uniffi::Record)]
pub struct IslamicEventOccurrence {
    pub event: IslamicEvent,
    pub hijri_date: HijriDate,
    pub gregorian_timestamp_secs: i64,
}

/// Returns all recurring Islamic event occurrences that fall within the given Gregorian year,
/// sorted chronologically by Gregorian date.
#[uniffi::export]
pub fn events_for_gregorian_year(gregorian_year: i32) -> Vec<IslamicEventOccurrence> {
    miqat::hijri::events::events_for_gregorian_year(gregorian_year)
        .into_iter()
        .map(IslamicEventOccurrence::from)
        .collect()
}

/// Returns the first Islamic event on or after the UTC date of `from_timestamp_secs`.
/// An event on that day itself counts as upcoming.
///
/// Returns `None` if the timestamp is out of range.
#[uniffi::export]
pub fn upcoming_event(from_timestamp_secs: i64) -> Option<IslamicEventOccurrence> {
    let from = DateTime::from_timestamp_secs(from_timestamp_secs)?.date_naive();
    miqat::hijri::events::upcoming_event(from).map(IslamicEventOccurrence::from)
}

/// Returns every Islamic event from the UTC date of `from_timestamp_secs` through
/// `within_days` days later (both ends included), sorted chronologically.
///
/// Returns an empty list if the timestamp is out of range.
#[uniffi::export(default(within_days = 7))]
pub fn upcoming_events(from_timestamp_secs: i64, within_days: u32) -> Vec<IslamicEventOccurrence> {
    let Some(from) = DateTime::from_timestamp_secs(from_timestamp_secs) else {
        return Vec::new();
    };
    miqat::hijri::events::upcoming_events(from.date_naive(), within_days)
        .into_iter()
        .map(IslamicEventOccurrence::from)
        .collect()
}

impl From<miqat::hijri::events::IslamicEventOccurrence> for IslamicEventOccurrence {
    fn from(o: miqat::hijri::events::IslamicEventOccurrence) -> Self {
        Self {
            event: o.event,
            hijri_date: o.hijri_date,
            gregorian_timestamp_secs: o.gregorian_date.timestamp(),
        }
    }
}

#[derive(uniffi::Object)]
pub struct HijriDateInfo {
    date: CoreHijriDate,
}

#[uniffi::export]
impl HijriDateInfo {
    #[uniffi::constructor]
    pub fn from_timestamp(timestamp_secs: i64) -> Self {
        let date = DateTime::from_timestamp_secs(timestamp_secs)
            .unwrap()
            .date_naive();
        Self {
            date: CoreHijriDate::from_gregorian(date),
        }
    }

    pub fn date(&self) -> HijriDate {
        self.date
    }

    pub fn events(&self) -> Vec<IslamicEvent> {
        self.date.events()
    }

    /// Converts this Hijri date back to a Unix timestamp (seconds) at midnight UTC,
    /// or `None` if the date cannot be represented.
    pub fn to_gregorian(&self) -> Option<i64> {
        self.date.to_gregorian().map(|dt| dt.timestamp())
    }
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
    fn upcoming_event_uses_the_utc_date_of_the_timestamp() {
        let next = upcoming_event(utc_secs(2026, 5, 26, 15)).expect("an event must follow");

        assert!(next.event == IslamicEvent::DayOfArafah);
        assert_eq!(next.gregorian_timestamp_secs, utc_secs(2026, 5, 26, 0));
    }

    #[test]
    fn upcoming_events_returns_the_window_in_order() {
        let events: Vec<_> = upcoming_events(utc_secs(2026, 5, 24, 15), 7)
            .into_iter()
            .map(|o| o.event)
            .collect();

        assert!(events == [IslamicEvent::DayOfArafah, IslamicEvent::EidAlAdha]);
    }

    #[test]
    fn out_of_range_timestamps_return_nothing() {
        assert!(upcoming_event(i64::MAX).is_none());
        assert!(upcoming_events(i64::MAX, 7).is_empty());
    }
}
