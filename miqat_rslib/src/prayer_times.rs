use crate::hijri::HijriDate;
use crate::models::adjustments::TimeAdjustment;
use crate::models::parameters::CalculationParameters;
use chrono::DateTime;
use miqat::Coordinates;
use miqat::Method;
use miqat::Prayer;
use miqat::Provider;

#[derive(uniffi::Object)]
pub struct PrayerTimes {
    fajr: i64,
    sunrise: i64,
    dhuhr: i64,
    asr: i64,
    maghrib: i64,
    ishaa: i64,
    fajr_tomorrow: i64,
    midnight: i64,
    last_third_of_night: i64,
    hijri_date: HijriDate,
}

#[uniffi::export]
impl PrayerTimes {
    /// `adjustments` shifts each prayer by whole minutes after calculation.
    #[uniffi::constructor(default(adjustments = None))]
    pub fn from_method(
        date_utc_timestamp_secs: i64,
        coordinates: Coordinates,
        method: Method,
        adjustments: Option<TimeAdjustment>,
    ) -> Self {
        let date = DateTime::from_timestamp_secs(date_utc_timestamp_secs)
            .unwrap()
            .date_naive();
        let inner = miqat::PrayerTimes::computed(date, coordinates, method.parameters())
            .adjusted(adjustments.unwrap_or_default());
        Self::from_inner(inner, date)
    }

    #[uniffi::constructor]
    pub fn from_parameters(
        date_utc_timestamp_secs: i64,
        coordinates: Coordinates,
        parameters: CalculationParameters,
    ) -> Self {
        let date = DateTime::from_timestamp_secs(date_utc_timestamp_secs)
            .unwrap()
            .date_naive();
        let inner = miqat::PrayerTimes::computed(date, coordinates, (&parameters).into());
        Self::from_inner(inner, date)
    }

    /// `adjustments` shifts each prayer by whole minutes from the published table.
    #[uniffi::constructor(default(adjustments = None))]
    pub fn from_precomputed(
        date_utc_timestamp_secs: i64,
        provider: Provider,
        adjustments: Option<TimeAdjustment>,
    ) -> Self {
        let date = DateTime::from_timestamp_secs(date_utc_timestamp_secs)
            .unwrap()
            .date_naive();
        let inner = miqat::PrayerTimes::precomputed(date, provider)
            .adjusted(adjustments.unwrap_or_default());
        Self::from_inner(inner, date)
    }

    pub fn fajr(&self) -> i64 {
        self.fajr
    }

    pub fn sunrise(&self) -> i64 {
        self.sunrise
    }

    pub fn dhuhr(&self) -> i64 {
        self.dhuhr
    }

    pub fn asr(&self) -> i64 {
        self.asr
    }

    pub fn maghrib(&self) -> i64 {
        self.maghrib
    }

    pub fn ishaa(&self) -> i64 {
        self.ishaa
    }

    pub fn fajr_tomorrow(&self) -> i64 {
        self.fajr_tomorrow
    }

    pub fn midnight(&self) -> i64 {
        self.midnight
    }

    pub fn last_third_of_night(&self) -> i64 {
        self.last_third_of_night
    }

    pub fn hijri_date(&self) -> HijriDate {
        self.hijri_date
    }
}

impl PrayerTimes {
    fn from_inner(inner: miqat::PrayerTimes, date: chrono::NaiveDate) -> Self {
        PrayerTimes {
            fajr: inner.time(Prayer::Fajr).timestamp(),
            sunrise: inner.time(Prayer::Sunrise).timestamp(),
            dhuhr: inner.time(Prayer::Dhuhr).timestamp(),
            asr: inner.time(Prayer::Asr).timestamp(),
            maghrib: inner.time(Prayer::Maghrib).timestamp(),
            ishaa: inner.time(Prayer::Ishaa).timestamp(),
            fajr_tomorrow: inner.time(Prayer::FajrTomorrow).timestamp(),
            midnight: inner.midnight().timestamp(),
            last_third_of_night: inner.last_third_of_night().timestamp(),
            hijri_date: miqat::HijriDate::from_gregorian(date),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::parameters::parameters_for_method;

    #[test]
    fn from_parameters_matches_from_method() {
        // 2024-01-01T00:00:00Z
        let timestamp = 1_704_067_200;
        let beirut = Coordinates {
            latitude: 33.8938,
            longitude: 35.5018,
            elevation: 0.0,
        };

        let via_method =
            PrayerTimes::from_method(timestamp, beirut, Method::MuslimWorldLeague, None);
        let params = parameters_for_method(Method::MuslimWorldLeague);
        let via_params = PrayerTimes::from_parameters(timestamp, beirut, params);

        assert_eq!(via_params.fajr(), via_method.fajr());
        assert_eq!(via_params.dhuhr(), via_method.dhuhr());
        assert_eq!(via_params.asr(), via_method.asr());
        assert_eq!(via_params.maghrib(), via_method.maghrib());
        assert_eq!(via_params.ishaa(), via_method.ishaa());
    }

    #[test]
    fn night_times_are_exposed_as_timestamps() {
        // 2026-01-01T00:00:00Z; Beirut maghrib 14:45 UTC, next fajr 03:07 UTC
        let timestamp = 1_767_225_600;
        let provider = Provider::DarElFatwa(miqat::ProviderCity::Beirut);
        let times = PrayerTimes::from_precomputed(timestamp, provider, None);

        // 20:56:00 UTC
        assert_eq!(times.midnight(), 1_767_300_960);
        // 22:59:40 UTC
        assert_eq!(times.last_third_of_night(), 1_767_308_380);
    }

    #[test]
    fn from_precomputed_applies_adjustments_to_prayers_and_night_times() {
        // 2026-01-01T00:00:00Z; Beirut maghrib 14:45 UTC, next fajr 03:07 UTC
        let timestamp = 1_767_225_600;
        let provider = Provider::DarElFatwa(miqat::ProviderCity::Beirut);
        let adjustments = TimeAdjustment {
            fajr: -2,
            maghrib: 5,
            ..Default::default()
        };
        let times = PrayerTimes::from_precomputed(timestamp, provider, Some(adjustments));

        // 14:50:00 UTC
        assert_eq!(times.maghrib(), 1_767_279_000);
        // 03:05:00 UTC on Jan 2
        assert_eq!(times.fajr_tomorrow(), 1_767_323_100);
        // Night is now 12h15m, so midnight is 14:50 + 6h07m30s = 20:57:30 UTC
        assert_eq!(times.midnight(), 1_767_301_050);
    }

    #[test]
    fn from_method_applies_adjustments_to_interval_and_moonsighting_methods() {
        // 2026-01-01T00:00:00Z
        let timestamp = 1_767_225_600;
        let london = Coordinates {
            latitude: 51.5072,
            longitude: -0.1276,
            elevation: 0.0,
        };
        let adjustments = TimeAdjustment {
            fajr: -2,
            ishaa: 10,
            ..Default::default()
        };

        for method in [Method::UmmAlQura, Method::MoonsightingCommittee] {
            let base = PrayerTimes::from_method(timestamp, london, method, None);
            let adjusted = PrayerTimes::from_method(timestamp, london, method, Some(adjustments));

            assert_eq!(adjusted.fajr() - base.fajr(), -120, "{method:?}");
            assert_eq!(adjusted.ishaa() - base.ishaa(), 600, "{method:?}");
            assert_eq!(adjusted.dhuhr(), base.dhuhr(), "{method:?}");
        }
    }
}
