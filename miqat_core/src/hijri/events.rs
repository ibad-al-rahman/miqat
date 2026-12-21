use super::HijriDate;
use chrono::Days;
use chrono::NaiveDate;

/// A well-known Islamic holiday or observance tied to a fixed Hijri date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslamicEvent {
    /// 1 Muharram — Islamic New Year
    IslamicNewYear,
    /// 10 Muharram — Day of Ashura
    Ashura,
    /// 12 Rabi' I — Prophet's Birthday (Mawlid al-Nabi)
    MawlidAlNabi,
    /// 23 Rabi' II (583 AH)
    BattleOfHattin,
    /// 15 Jumada I (8 AH)
    BattleOfMutah,
    /// 10 Rajab (9 AH)
    BattleOfTabuk,
    /// 27 Rajab — Night Journey and Ascension (Isra and Mi'raj)
    IsraAndMiraj,
    /// 15 Sha'ban — Middle of Sha'ban (Nisf Sha'ban / Laylat al-Bara'at)
    NisfShaban,
    /// 1 Ramadan — First day of Ramadan
    FirstOfRamadan,
    /// 17 Ramadan (2 AH)
    BattleOfBadr,
    /// 20 Ramadan (8 AH)
    ConquestOfMecca,
    /// 27 Ramadan — Night of Power (Laylat al-Qadr)
    LaylatAlQadr,
    /// 1 Shawwal — Eid al-Fitr
    EidAlFitr,
    /// 4 Shawwal (3 AH)
    BattleOfUhud,
    /// 9 Dhul Hijja — Day of Arafah (Waqfat Arafat)
    DayOfArafah,
    /// 10 Dhul Hijja — Eid al-Adha
    EidAlAdha,
}

impl IslamicEvent {
    pub fn for_date(month: u8, day: u8) -> Vec<IslamicEvent> {
        EVENTS
            .iter()
            .filter(|(m, d, _)| *m == month && *d == day)
            .map(|(_, _, e)| *e)
            .collect()
    }
}

/// An occurrence of an Islamic event with its associated Hijri and Gregorian dates.
#[derive(Debug, Clone)]
pub struct IslamicEventOccurrence {
    pub event: IslamicEvent,
    pub hijri_date: HijriDate,
    pub gregorian_date: chrono::DateTime<chrono::Utc>,
}

/// Returns all recurring Islamic event occurrences that fall within the given Gregorian year,
/// sorted chronologically by Gregorian date.
pub fn events_for_gregorian_year(gregorian_year: i32) -> Vec<IslamicEventOccurrence> {
    let jan1 = NaiveDate::from_ymd_opt(gregorian_year, 1, 1).unwrap();
    let dec31 = NaiveDate::from_ymd_opt(gregorian_year, 12, 31).unwrap();
    occurrences_between(jan1, dec31)
}

/// Returns the first Islamic event occurring on or after `from`.
///
/// An event on `from` itself counts as upcoming. Returns `None` only when the
/// date is too close to the limits of [`NaiveDate`] to look a year ahead.
pub fn upcoming_event(from: NaiveDate) -> Option<IslamicEventOccurrence> {
    // Every event recurs within one Hijri year, which is at most 355 days long.
    let to = from.checked_add_days(Days::new(355))?;
    occurrences_between(from, to).into_iter().next()
}

/// Returns every Islamic event from `from` through `within_days` days later,
/// both ends included, sorted chronologically. `within_days = 0` returns only
/// the events on `from`.
pub fn upcoming_events(from: NaiveDate, within_days: u32) -> Vec<IslamicEventOccurrence> {
    from.checked_add_days(Days::new(within_days.into()))
        .map(|to| occurrences_between(from, to))
        .unwrap_or_default()
}

/// Event occurrences whose Gregorian date is in `from..=to`, sorted chronologically.
fn occurrences_between(from: NaiveDate, to: NaiveDate) -> Vec<IslamicEventOccurrence> {
    let hijri_start = HijriDate::from_gregorian(from).year;
    let hijri_end = HijriDate::from_gregorian(to).year;

    let mut occurrences = Vec::new();

    for hijri_year in hijri_start..=hijri_end {
        for &(month, day, event) in EVENTS {
            let hijri_date = HijriDate {
                year: hijri_year,
                month,
                day,
            };
            if let Some(gregorian_date) = hijri_date.to_gregorian()
                && (from..=to).contains(&gregorian_date.date_naive())
            {
                occurrences.push(IslamicEventOccurrence {
                    event,
                    hijri_date,
                    gregorian_date,
                });
            }
        }
    }

    occurrences.sort_by_key(|o| o.gregorian_date);
    occurrences
}

/// (month, day, event)
const EVENTS: &[(u8, u8, IslamicEvent)] = &[
    (1, 1, IslamicEvent::IslamicNewYear),
    (1, 10, IslamicEvent::Ashura),
    (3, 12, IslamicEvent::MawlidAlNabi),
    (7, 27, IslamicEvent::IsraAndMiraj),
    (8, 14, IslamicEvent::NisfShaban),
    (9, 1, IslamicEvent::FirstOfRamadan),
    (9, 26, IslamicEvent::LaylatAlQadr), /* 26 instead of 27 to accout for gregorian calendar users */
    (10, 1, IslamicEvent::EidAlFitr),
    (12, 9, IslamicEvent::DayOfArafah),
    (12, 10, IslamicEvent::EidAlAdha),
];

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;
    use spectral::prelude::*;

    #[test]
    fn returns_ten_events_for_a_typical_year() {
        let occurrences = events_for_gregorian_year(2025);
        assert_that!(occurrences).has_length(10);
    }

    #[test]
    fn all_gregorian_dates_are_within_the_requested_year() {
        for year in [2023, 2024, 2025, 2026] {
            let occurrences = events_for_gregorian_year(year);
            for o in &occurrences {
                assert_that!(o.gregorian_date.year()).is_equal_to(year);
            }
        }
    }

    #[test]
    fn occurrences_are_sorted_chronologically() {
        let occurrences = events_for_gregorian_year(2025);
        let dates: Vec<_> = occurrences.iter().map(|o| o.gregorian_date).collect();
        let mut sorted = dates.clone();
        sorted.sort();
        assert_that!(dates).is_equal_to(sorted);
    }

    #[test]
    fn hijri_dates_round_trip_to_their_gregorian_dates() {
        let occurrences = events_for_gregorian_year(2025);
        for o in &occurrences {
            let converted = o
                .hijri_date
                .to_gregorian()
                .expect("round-trip should succeed");
            assert_that!(converted).is_equal_to(o.gregorian_date);
        }
    }

    #[test]
    fn each_occurrence_hijri_month_and_day_match_the_event() {
        let occurrences = events_for_gregorian_year(2025);
        for o in &occurrences {
            let (expected_month, expected_day) = match o.event {
                IslamicEvent::IslamicNewYear => (1, 1),
                IslamicEvent::Ashura => (1, 10),
                IslamicEvent::MawlidAlNabi => (3, 12),
                IslamicEvent::IsraAndMiraj => (7, 27),
                IslamicEvent::NisfShaban => (8, 14),
                IslamicEvent::FirstOfRamadan => (9, 1),
                IslamicEvent::LaylatAlQadr => (9, 26),
                IslamicEvent::EidAlFitr => (10, 1),
                IslamicEvent::DayOfArafah => (12, 9),
                IslamicEvent::EidAlAdha => (12, 10),
                _ => continue,
            };
            assert_that!(o.hijri_date.month).is_equal_to(expected_month);
            assert_that!(o.hijri_date.day).is_equal_to(expected_day);
        }
    }

    #[test]
    fn eid_al_fitr_2025_falls_in_march() {
        let occurrences = events_for_gregorian_year(2025);
        let eid = occurrences
            .iter()
            .find(|o| o.event == IslamicEvent::EidAlFitr)
            .expect("Eid al-Fitr must be present");

        assert_that!(eid.gregorian_date.month()).is_equal_to(3);
        assert_that!(eid.gregorian_date.day()).is_equal_to(30);
        assert_that!(eid.hijri_date.month).is_equal_to(10);
        assert_that!(eid.hijri_date.day).is_equal_to(1);
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    fn upcoming(from: NaiveDate, within_days: u32) -> Vec<IslamicEvent> {
        upcoming_events(from, within_days)
            .into_iter()
            .map(|o| o.event)
            .collect()
    }

    #[test]
    fn upcoming_event_includes_an_event_on_the_given_day() {
        let next = upcoming_event(date(2026, 5, 26)).expect("an event must follow");
        assert_that!(next.event).is_equal_to(IslamicEvent::DayOfArafah);
        assert_that!(next.gregorian_date.date_naive()).is_equal_to(date(2026, 5, 26));
    }

    #[test]
    fn upcoming_event_skips_to_the_next_event_after_a_gap() {
        let next = upcoming_event(date(2026, 3, 21)).expect("an event must follow");
        assert_that!(next.event).is_equal_to(IslamicEvent::DayOfArafah);
        assert_that!(next.gregorian_date.date_naive()).is_equal_to(date(2026, 5, 26));
    }

    #[test]
    fn upcoming_event_crosses_into_the_next_gregorian_year() {
        let next = upcoming_event(date(2026, 12, 21)).expect("an event must follow");
        assert_that!(next.event).is_equal_to(IslamicEvent::IsraAndMiraj);
        assert_that!(next.gregorian_date.year()).is_equal_to(2027);
    }

    #[test]
    fn upcoming_events_lists_every_event_in_the_window_in_order() {
        let events = upcoming(date(2026, 5, 24), 7);
        assert_that!(events).is_equal_to(vec![IslamicEvent::DayOfArafah, IslamicEvent::EidAlAdha]);
    }

    #[test]
    fn upcoming_events_includes_the_last_day_of_the_window() {
        let seven = upcoming(date(2026, 5, 20), 7);
        let six = upcoming(date(2026, 5, 20), 6);
        assert_that!(seven).is_equal_to(vec![IslamicEvent::DayOfArafah, IslamicEvent::EidAlAdha]);
        assert_that!(six).is_equal_to(vec![IslamicEvent::DayOfArafah]);
    }

    #[test]
    fn upcoming_events_with_zero_days_returns_only_the_given_day() {
        let events = upcoming(date(2026, 5, 27), 0);
        assert_that!(events).is_equal_to(vec![IslamicEvent::EidAlAdha]);
    }

    #[test]
    fn upcoming_events_is_empty_when_nothing_falls_in_the_window() {
        assert_that!(upcoming_events(date(2026, 4, 1), 7)).is_empty();
    }

    #[test]
    fn eid_al_adha_2025_falls_in_june() {
        let occurrences = events_for_gregorian_year(2025);
        let eid = occurrences
            .iter()
            .find(|o| o.event == IslamicEvent::EidAlAdha)
            .expect("Eid al-Adha must be present");

        assert_that!(eid.gregorian_date.month()).is_equal_to(6);
        assert_that!(eid.gregorian_date.day()).is_equal_to(6);
        assert_that!(eid.hijri_date.month).is_equal_to(12);
        assert_that!(eid.hijri_date.day).is_equal_to(10);
    }
}
