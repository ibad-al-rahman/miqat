use super::HijriDate;
use chrono::DateTime;
use chrono::Datelike;
use chrono::NaiveDate;
use chrono::NaiveTime;
use chrono::Utc;
use chrono::Weekday;

/// Why fasting on a day is recommended (sunnah).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FastingReason {
    /// Every Monday
    Monday,
    /// Every Thursday
    Thursday,
    /// 13, 14 and 15 of every Hijri month (Ayyam al-Bid)
    WhiteDay,
    /// 9 Muharram
    Tasua,
    /// 10 Muharram
    Ashura,
    /// Any day of Sha'ban
    Shaban,
    /// 4–30 Shawwal, the window for the six days of Shawwal
    SixOfShawwal,
    /// 9 Dhul Hijja
    DayOfArafah,
}

/// Why fasting on a day is forbidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForbiddenFastingReason {
    /// 1 Shawwal
    EidAlFitr,
    /// 10 Dhul Hijja
    EidAlAdha,
    /// 11, 12 and 13 Dhul Hijja
    DayOfTashreeq,
}

/// The ruling on fasting a given day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FastingStatus {
    /// Fasting is forbidden. Takes precedence over every other status.
    Forbidden { reason: ForbiddenFastingReason },
    /// Ramadan.
    Obligatory,
    /// Fasting is recommended, for every reason that applies to the day.
    Recommended { reasons: Vec<FastingReason> },
    /// Nothing special about the day.
    Permissible,
}

/// Returns the ruling on fasting `date`.
///
/// Forbidden days take precedence over Ramadan, and Ramadan over recommended
/// days: a Monday that falls on Eid is forbidden, not recommended.
pub fn fasting_status(date: NaiveDate) -> FastingStatus {
    status_on(date, HijriDate::from_gregorian(date))
}

/// A day in a fasting schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FastingDay {
    /// Midnight UTC of the day.
    pub gregorian_date: DateTime<Utc>,
    pub hijri_date: HijriDate,
    pub status: FastingStatus,
}

/// Returns every day from `from` through `within_days` days later, both ends
/// included, whose status is not [`FastingStatus::Permissible`], in date order.
pub fn fasting_schedule(from: NaiveDate, within_days: u32) -> Vec<FastingDay> {
    from.iter_days()
        .take(within_days as usize + 1)
        .filter_map(|date| {
            let hijri_date = HijriDate::from_gregorian(date);
            let status = status_on(date, hijri_date);
            (status != FastingStatus::Permissible).then(|| FastingDay {
                gregorian_date: date.and_time(NaiveTime::MIN).and_utc(),
                hijri_date,
                status,
            })
        })
        .collect()
}

fn status_on(date: NaiveDate, hijri: HijriDate) -> FastingStatus {
    if let Some(reason) = forbidden_reason(hijri) {
        return FastingStatus::Forbidden { reason };
    }
    if hijri.month == RAMADAN {
        return FastingStatus::Obligatory;
    }

    let reasons = recommended_reasons(date, hijri);
    if reasons.is_empty() {
        FastingStatus::Permissible
    } else {
        FastingStatus::Recommended { reasons }
    }
}

const MUHARRAM: u8 = 1;
const SHABAN: u8 = 8;
const RAMADAN: u8 = 9;
const SHAWWAL: u8 = 10;
const DHUL_HIJJA: u8 = 12;

fn forbidden_reason(hijri: HijriDate) -> Option<ForbiddenFastingReason> {
    match (hijri.month, hijri.day) {
        (SHAWWAL, 1) => Some(ForbiddenFastingReason::EidAlFitr),
        (DHUL_HIJJA, 10) => Some(ForbiddenFastingReason::EidAlAdha),
        (DHUL_HIJJA, 11..=13) => Some(ForbiddenFastingReason::DayOfTashreeq),
        _ => None,
    }
}

fn recommended_reasons(date: NaiveDate, hijri: HijriDate) -> Vec<FastingReason> {
    let (month, day) = (hijri.month, hijri.day);
    [
        (date.weekday() == Weekday::Mon, FastingReason::Monday),
        (date.weekday() == Weekday::Thu, FastingReason::Thursday),
        ((13..=15).contains(&day), FastingReason::WhiteDay),
        ((month, day) == (MUHARRAM, 9), FastingReason::Tasua),
        ((month, day) == (MUHARRAM, 10), FastingReason::Ashura),
        (month == SHABAN, FastingReason::Shaban),
        (month == SHAWWAL && day >= 4, FastingReason::SixOfShawwal),
        ((month, day) == (DHUL_HIJJA, 9), FastingReason::DayOfArafah),
    ]
    .into_iter()
    .filter_map(|(applies, reason)| applies.then_some(reason))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectral::prelude::*;

    fn status(y: i32, m: u32, d: u32) -> FastingStatus {
        fasting_status(NaiveDate::from_ymd_opt(y, m, d).expect("valid date"))
    }

    fn recommended(reasons: &[FastingReason]) -> FastingStatus {
        FastingStatus::Recommended {
            reasons: reasons.to_vec(),
        }
    }

    fn forbidden(reason: ForbiddenFastingReason) -> FastingStatus {
        FastingStatus::Forbidden { reason }
    }

    #[test]
    fn a_monday_on_eid_al_fitr_is_forbidden() {
        // 1 Shawwal 1451
        assert_that!(status(2030, 2, 4)).is_equal_to(forbidden(ForbiddenFastingReason::EidAlFitr));
    }

    #[test]
    fn a_monday_on_eid_al_adha_is_forbidden() {
        // 10 Dhul Hijja 1453
        assert_that!(status(2032, 3, 22)).is_equal_to(forbidden(ForbiddenFastingReason::EidAlAdha));
    }

    #[test]
    fn a_thursday_in_the_days_of_tashreeq_is_forbidden() {
        // 11 Dhul Hijja 1447
        assert_that!(status(2026, 5, 28))
            .is_equal_to(forbidden(ForbiddenFastingReason::DayOfTashreeq));
    }

    #[test]
    fn the_thirteenth_of_dhul_hijja_is_tashreeq_not_a_white_day() {
        assert_that!(status(2026, 5, 30))
            .is_equal_to(forbidden(ForbiddenFastingReason::DayOfTashreeq));
    }

    #[test]
    fn a_monday_in_ramadan_is_obligatory() {
        // 6 Ramadan 1447
        assert_that!(status(2026, 2, 23)).is_equal_to(FastingStatus::Obligatory);
    }

    #[test]
    fn the_day_of_arafah_is_recommended() {
        assert_that!(status(2026, 5, 26)).is_equal_to(recommended(&[FastingReason::DayOfArafah]));
    }

    #[test]
    fn tasua_is_recommended() {
        assert_that!(status(2026, 6, 24)).is_equal_to(recommended(&[FastingReason::Tasua]));
    }

    #[test]
    fn ashura_on_a_thursday_has_both_reasons() {
        assert_that!(status(2026, 6, 25)).is_equal_to(recommended(&[
            FastingReason::Thursday,
            FastingReason::Ashura,
        ]));
    }

    #[test]
    fn the_thirteenth_of_a_month_is_a_white_day() {
        // 13 Muharram 1448, a Sunday
        assert_that!(status(2026, 6, 28)).is_equal_to(recommended(&[FastingReason::WhiteDay]));
    }

    #[test]
    fn shaban_is_recommended_from_its_first_day() {
        // 1 Sha'ban 1447, a Tuesday
        assert_that!(status(2026, 1, 20)).is_equal_to(recommended(&[FastingReason::Shaban]));
    }

    #[test]
    fn a_monday_white_day_in_shaban_lists_every_reason() {
        // 14 Sha'ban 1447
        assert_that!(status(2026, 2, 2)).is_equal_to(recommended(&[
            FastingReason::Monday,
            FastingReason::WhiteDay,
            FastingReason::Shaban,
        ]));
    }

    #[test]
    fn six_of_shawwal_starts_on_the_fourth() {
        // 3 Shawwal 1447 is a Sunday, 4 Shawwal a Monday
        assert_that!(status(2026, 3, 22)).is_equal_to(FastingStatus::Permissible);
        assert_that!(status(2026, 3, 23)).is_equal_to(recommended(&[
            FastingReason::Monday,
            FastingReason::SixOfShawwal,
        ]));
    }

    #[test]
    fn the_schedule_lists_every_non_permissible_day_in_the_window() {
        // 7–14 Dhul Hijja 1447. The 7th is an ordinary Sunday, so it is left out.
        let from = NaiveDate::from_ymd_opt(2026, 5, 24).expect("valid date");
        let schedule: Vec<_> = fasting_schedule(from, 7)
            .into_iter()
            .map(|d| {
                (
                    d.gregorian_date.date_naive().day(),
                    d.hijri_date.day,
                    d.status,
                )
            })
            .collect();

        assert_that!(schedule).is_equal_to(vec![
            (25, 8, recommended(&[FastingReason::Monday])),
            (26, 9, recommended(&[FastingReason::DayOfArafah])),
            (27, 10, forbidden(ForbiddenFastingReason::EidAlAdha)),
            (28, 11, forbidden(ForbiddenFastingReason::DayOfTashreeq)),
            (29, 12, forbidden(ForbiddenFastingReason::DayOfTashreeq)),
            (30, 13, forbidden(ForbiddenFastingReason::DayOfTashreeq)),
            (31, 14, recommended(&[FastingReason::WhiteDay])),
        ]);
    }

    #[test]
    fn the_schedule_is_empty_for_a_single_ordinary_day() {
        let from = NaiveDate::from_ymd_opt(2026, 4, 22).expect("valid date");
        assert_that!(fasting_schedule(from, 0)).is_empty();
    }

    #[test]
    fn the_schedule_stops_at_the_last_representable_date() {
        assert_that!(fasting_schedule(NaiveDate::MAX, 7).len()).is_less_than_or_equal_to(1);
    }

    #[test]
    fn an_ordinary_wednesday_is_permissible() {
        // 5 Dhul Qa'da 1447
        assert_that!(status(2026, 4, 22)).is_equal_to(FastingStatus::Permissible);
    }
}
