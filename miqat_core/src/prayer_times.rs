//! # Prayer Schedule
//!
//! This module provides the main objects that are used for calculating
//! the prayer times.

use crate::astronomy::ops;
use crate::astronomy::solar::SolarTime;
use crate::astronomy::unit::Angle;
use crate::astronomy::unit::Coordinates;
use crate::astronomy::unit::Stride;
use crate::models::adjustments::TimeAdjustment;
use crate::models::ishaa_parameter::IshaaParameter;
use crate::models::parameters::Parameters;
use crate::models::prayer::Prayer;
use crate::precomputed::data::dar_el_fatwa_beirut;
use crate::precomputed::provider::Provider;
use chrono::DateTime;
use chrono::Datelike;
use chrono::Days;
use chrono::Duration;
use chrono::NaiveDate;
use chrono::Utc;

#[derive(PartialEq, Debug, Copy, Clone)]
pub struct PrayerTimes {
    fajr: DateTime<Utc>,
    sunrise: DateTime<Utc>,
    dhuhr: DateTime<Utc>,
    asr: DateTime<Utc>,
    maghrib: DateTime<Utc>,
    ishaa: DateTime<Utc>,
    fajr_tomorrow: DateTime<Utc>,
}

impl PrayerTimes {
    pub fn computed(
        date: NaiveDate,
        coordinates: Coordinates,
        parameters: Parameters,
    ) -> PrayerTimes {
        let prayer_date = date
            .and_hms_opt(0, 0, 0)
            .expect("Invalid date provided")
            .and_utc();
        let tomorrow = prayer_date.tomorrow();
        let solar_time = SolarTime::new(prayer_date, coordinates);
        let solar_time_tomorrow = SolarTime::new(tomorrow, coordinates);

        let asr = solar_time.afternoon(parameters.mazhab.shadow().into());
        let night = solar_time_tomorrow
            .sunrise
            .signed_duration_since(solar_time.sunset);

        let final_fajr =
            PrayerTimes::calculate_fajr(parameters, solar_time, night, coordinates, prayer_date)
                .rounded_minute(parameters.rounding);
        let final_sunrise = solar_time
            .sunrise
            .adjust_time(parameters.time_adjustments(Prayer::Sunrise))
            .rounded_minute(parameters.rounding);
        let final_dhuhr = solar_time
            .transit
            .adjust_time(parameters.time_adjustments(Prayer::Dhuhr))
            .rounded_minute(parameters.rounding);
        let final_asr = asr
            .adjust_time(parameters.time_adjustments(Prayer::Asr))
            .rounded_minute(parameters.rounding);
        let final_maghrib = ops::adjust_time(
            &solar_time.sunset,
            parameters.time_adjustments(Prayer::Maghrib),
        )
        .rounded_minute(parameters.rounding);
        let final_isha =
            PrayerTimes::calculate_isha(parameters, solar_time, night, coordinates, prayer_date)
                .rounded_minute(parameters.rounding);

        let day_after_tomorrow = tomorrow.tomorrow();
        let solar_time_day_after = SolarTime::new(day_after_tomorrow, coordinates);
        let tomorrow_night = solar_time_day_after
            .sunrise
            .signed_duration_since(solar_time_tomorrow.sunset);
        let final_fajr_tomorrow = PrayerTimes::calculate_fajr(
            parameters,
            solar_time_tomorrow,
            tomorrow_night,
            coordinates,
            tomorrow,
        )
        .rounded_minute(parameters.rounding);

        PrayerTimes {
            fajr: final_fajr,
            sunrise: final_sunrise,
            dhuhr: final_dhuhr,
            asr: final_asr,
            maghrib: final_maghrib,
            ishaa: final_isha,
            fajr_tomorrow: final_fajr_tomorrow,
        }
    }

    pub fn precomputed(date: NaiveDate, provider: Provider) -> PrayerTimes {
        let data = match provider {
            Provider::DarElFatwa(_) => &dar_el_fatwa_beirut::DATA,
        };

        let month = date.month0() as usize;
        let day = date.day0() as usize;
        let times = data[month][day];

        let tomorrow_date = date
            .checked_add_days(Days::new(1))
            .expect("failed to get tomorrow's date");
        let tomorrow_day = tomorrow_date.day0() as usize;
        let tomorrow_month = tomorrow_date.month0() as usize;
        let tomorrow_times = data[tomorrow_month][tomorrow_day];

        let make_time = |d: NaiveDate, h: u8, m: u8| -> DateTime<Utc> {
            d.and_hms_opt(h.into(), m.into(), 0)
                .expect("invalid prayer time")
                .and_utc()
        };

        PrayerTimes {
            fajr: make_time(date, times[0].0, times[0].1),
            sunrise: make_time(date, times[1].0, times[1].1),
            dhuhr: make_time(date, times[2].0, times[2].1),
            asr: make_time(date, times[3].0, times[3].1),
            maghrib: make_time(date, times[4].0, times[4].1),
            ishaa: make_time(date, times[5].0, times[5].1),
            fajr_tomorrow: make_time(tomorrow_date, tomorrow_times[0].0, tomorrow_times[0].1),
        }
    }

    pub fn time(&self, prayer: Prayer) -> DateTime<Utc> {
        match prayer {
            Prayer::Fajr => self.fajr,
            Prayer::Sunrise => self.sunrise,
            Prayer::Dhuhr => self.dhuhr,
            Prayer::Asr => self.asr,
            Prayer::Maghrib => self.maghrib,
            Prayer::Ishaa => self.ishaa,
            Prayer::FajrTomorrow => self.fajr_tomorrow,
        }
    }

    /// Shifts each prayer by its offset in minutes; tomorrow's fajr uses the
    /// fajr offset. Works the same for computed and precomputed times.
    pub fn adjusted(self, adjustments: TimeAdjustment) -> PrayerTimes {
        PrayerTimes {
            fajr: self.fajr.adjust_time(adjustments.fajr),
            sunrise: self.sunrise.adjust_time(adjustments.sunrise),
            dhuhr: self.dhuhr.adjust_time(adjustments.dhuhr),
            asr: self.asr.adjust_time(adjustments.asr),
            maghrib: self.maghrib.adjust_time(adjustments.maghrib),
            ishaa: self.ishaa.adjust_time(adjustments.ishaa),
            fajr_tomorrow: self.fajr_tomorrow.adjust_time(adjustments.fajr),
        }
    }

    /// Islamic midnight: halfway through the night, measured from maghrib to
    /// the next day's fajr.
    pub fn midnight(&self) -> DateTime<Utc> {
        self.maghrib + self.night() / 2
    }

    /// Start of the last third of the night, measured from maghrib to the
    /// next day's fajr.
    pub fn last_third_of_night(&self) -> DateTime<Utc> {
        self.maghrib + self.night() * 2 / 3
    }

    fn night(&self) -> Duration {
        self.fajr_tomorrow.signed_duration_since(self.maghrib)
    }

    fn calculate_fajr(
        parameters: Parameters,
        solar_time: SolarTime,
        night: Duration,
        coordinates: Coordinates,
        prayer_date: DateTime<Utc>,
    ) -> DateTime<Utc> {
        let mut fajr = solar_time.time_for_solar_angle(Angle::new(-parameters.fajr_angle), false);

        // special case for moonsighting committee above latitude 55
        if parameters.is_moonsighting_committee && coordinates.latitude >= 55.0 {
            let night_fraction = night.num_seconds() / 7;
            fajr = solar_time
                .sunrise
                .checked_add_signed(Duration::seconds(-night_fraction));
        } else {
            // Nothing to do.
        }

        let safe_fajr = if parameters.is_moonsighting_committee {
            let day_of_year = prayer_date.ordinal();
            ops::season_adjusted_morning_twilight(
                coordinates.latitude,
                day_of_year,
                prayer_date.year() as u32,
                solar_time.sunrise,
            )
        } else {
            let portion = parameters.night_portions().0;
            let night_fraction = portion * (night.num_seconds() as f64);

            solar_time
                .sunrise
                .checked_add_signed(Duration::seconds(-night_fraction as i64))
                .unwrap()
        };

        // No angle time means the sun never gets that low (high-latitude
        // summer), so the safe time is the answer.
        let fajr = match fajr {
            Some(fajr) if fajr >= safe_fajr => fajr,
            _ => safe_fajr,
        };

        fajr.adjust_time(parameters.time_adjustments(Prayer::Fajr))
    }

    fn calculate_isha(
        parameters: Parameters,
        solar_time: SolarTime,
        night: Duration,
        coordinates: Coordinates,
        prayer_date: DateTime<Utc>,
    ) -> DateTime<Utc> {
        let ishaa = match parameters.ishaa_parameter {
            IshaaParameter::Interval(interval) => solar_time
                .sunset
                .checked_add_signed(Duration::seconds((interval * 60) as i64))
                .unwrap(),
            IshaaParameter::Angle(angle) => {
                let mut angle_ishaa = solar_time.time_for_solar_angle(Angle::new(-angle), true);

                // special case for moonsighting committee above latitude 55
                if parameters.is_moonsighting_committee && coordinates.latitude >= 55.0 {
                    let night_fraction = night.num_seconds() / 7;
                    angle_ishaa = solar_time
                        .sunset
                        .checked_add_signed(Duration::seconds(night_fraction));
                } else {
                    // Nothing to do.
                }

                let safe_isha = if parameters.is_moonsighting_committee {
                    let day_of_year = prayer_date.ordinal();

                    ops::season_adjusted_evening_twilight(
                        coordinates.latitude,
                        day_of_year,
                        prayer_date.year() as u32,
                        solar_time.sunset,
                        parameters.twilight,
                    )
                } else {
                    let portion = parameters.night_portions().1;
                    let night_fraction = portion * (night.num_seconds() as f64);

                    solar_time
                        .sunset
                        .checked_add_signed(Duration::seconds(night_fraction as i64))
                        .unwrap()
                };

                // No angle time means the sun never gets that low (high-latitude
                // summer), so the safe time is the answer.
                match angle_ishaa {
                    Some(angle_ishaa) if angle_ishaa <= safe_isha => angle_ishaa,
                    _ => safe_isha,
                }
            }
        };

        ishaa.adjust_time(parameters.time_adjustments(Prayer::Ishaa))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::precomputed::provider::ProviderCity;
    use crate::{Mazhab, Method};
    use chrono::{NaiveDate, TimeZone, Utc};

    const ALL_METHODS: [Method; 6] = [
        Method::MuslimWorldLeague,
        Method::Egyptian,
        Method::UmmAlQura,
        Method::MoonsightingCommittee,
        Method::NorthAmerica,
        Method::Singapore,
    ];

    #[test]
    fn calculate_times_for_moonsighting_method() {
        let date = NaiveDate::from_ymd_opt(2016, 1, 31).expect("Invalid date provided");
        let params = Method::MoonsightingCommittee.parameters();
        let coordinates = Coordinates::new(35.7750, -78.6336);
        let prayer_times = PrayerTimes::computed(date, coordinates, params);

        // fajr    = 2016-01-31 10:48:00 UTC
        // sunrise = 2016-01-31 12:16:00 UTC
        // dhuhr   = 2016-01-31 17:33:00 UTC
        // asr     = 2016-01-31 20:20:00 UTC
        // maghrib = 2016-01-31 22:43:00 UTC
        // ishaa    = 2016-02-01 00:05:00 UTC
        assert_eq!(
            prayer_times
                .time(Prayer::Fajr)
                .format("%-l:%M %p")
                .to_string(),
            "10:48 AM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Sunrise)
                .format("%-l:%M %p")
                .to_string(),
            "12:16 PM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Dhuhr)
                .format("%-l:%M %p")
                .to_string(),
            "5:33 PM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Asr)
                .format("%-l:%M %p")
                .to_string(),
            "8:20 PM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Maghrib)
                .format("%-l:%M %p")
                .to_string(),
            "10:43 PM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Ishaa)
                .format("%-l:%M %p")
                .to_string(),
            "12:05 AM"
        );
    }

    #[test]
    fn calculate_times_for_moonsighting_method_with_high_latitude() {
        let date = NaiveDate::from_ymd_opt(2016, 1, 1).expect("Invalid date provided");
        let mut params = Method::MoonsightingCommittee.parameters();
        params.mazhab = Mazhab::Hanafi;
        let coordinates = Coordinates::new(59.9094, 10.7349);
        let prayer_times = PrayerTimes::computed(date, coordinates, params);

        // fajr    = 2016-01-01 06:34:00 UTC
        // sunrise = 2016-01-01 08:19:00 UTC
        // dhuhr   = 2016-01-01 11:25:00 UTC
        // asr     = 2016-01-01 12:36:00 UTC
        // maghrib = 2016-01-01 14:25:00 UTC
        // ishaa    = 2016-01-01 16:02:00 UTC
        assert_eq!(
            prayer_times
                .time(Prayer::Fajr)
                .format("%-l:%M %p")
                .to_string(),
            "6:34 AM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Sunrise)
                .format("%-l:%M %p")
                .to_string(),
            "8:19 AM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Dhuhr)
                .format("%-l:%M %p")
                .to_string(),
            "11:25 AM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Asr)
                .format("%-l:%M %p")
                .to_string(),
            "12:36 PM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Maghrib)
                .format("%-l:%M %p")
                .to_string(),
            "2:25 PM"
        );
        assert_eq!(
            prayer_times
                .time(Prayer::Ishaa)
                .format("%-l:%M %p")
                .to_string(),
            "4:02 PM"
        );
    }

    fn beirut(date: NaiveDate) -> PrayerTimes {
        PrayerTimes::precomputed(date, Provider::DarElFatwa(ProviderCity::Beirut))
    }

    #[test]
    fn jan1_fajr_is_utc_03_07() {
        let pt = beirut(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert_eq!(
            pt.time(Prayer::Fajr),
            Utc.with_ymd_and_hms(2026, 1, 1, 3, 7, 0).unwrap()
        );
    }

    #[test]
    fn jan1_all_prayers() {
        let pt = beirut(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        // Local: fajr 5:07, sunrise 6:43, dhuhr 11:41, asr 2:21, maghrib 4:45, ishaa 6:07 (UTC+2)
        assert_eq!(
            pt.time(Prayer::Fajr),
            Utc.with_ymd_and_hms(2026, 1, 1, 3, 7, 0).unwrap()
        );
        assert_eq!(
            pt.time(Prayer::Sunrise),
            Utc.with_ymd_and_hms(2026, 1, 1, 4, 43, 0).unwrap()
        );
        assert_eq!(
            pt.time(Prayer::Dhuhr),
            Utc.with_ymd_and_hms(2026, 1, 1, 9, 41, 0).unwrap()
        );
        assert_eq!(
            pt.time(Prayer::Asr),
            Utc.with_ymd_and_hms(2026, 1, 1, 12, 21, 0).unwrap()
        );
        assert_eq!(
            pt.time(Prayer::Maghrib),
            Utc.with_ymd_and_hms(2026, 1, 1, 14, 45, 0).unwrap()
        );
        assert_eq!(
            pt.time(Prayer::Ishaa),
            Utc.with_ymd_and_hms(2026, 1, 1, 16, 7, 0).unwrap()
        );
    }

    #[test]
    fn mar29_dst_transition() {
        // Mar 29: local 4:59 am, UTC+3 → UTC 1:59
        let pt = beirut(NaiveDate::from_ymd_opt(2026, 3, 29).unwrap());
        assert_eq!(
            pt.time(Prayer::Fajr),
            Utc.with_ymd_and_hms(2026, 3, 29, 1, 59, 0).unwrap()
        );
    }

    #[test]
    fn apr1_utc_offset3() {
        // Apr 1: local 4:54 am, UTC+3 → UTC 1:54
        let pt = beirut(NaiveDate::from_ymd_opt(2026, 4, 1).unwrap());
        assert_eq!(
            pt.time(Prayer::Fajr),
            Utc.with_ymd_and_hms(2026, 4, 1, 1, 54, 0).unwrap()
        );
    }

    #[test]
    fn midnight_is_halfway_between_maghrib_and_fajr_tomorrow() {
        // Maghrib 14:45, next fajr 03:07 → night is 12h22m, half is 6h11m
        let pt = beirut(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert_eq!(
            pt.midnight(),
            Utc.with_ymd_and_hms(2026, 1, 1, 20, 56, 0).unwrap()
        );
    }

    #[test]
    fn last_third_of_night_starts_two_thirds_after_maghrib() {
        // Maghrib 14:45, next fajr 03:07 → night is 742 min, two thirds is 8h14m40s
        let pt = beirut(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert_eq!(
            pt.last_third_of_night(),
            Utc.with_ymd_and_hms(2026, 1, 1, 22, 59, 40).unwrap()
        );
    }

    #[test]
    fn night_times_fall_between_maghrib_and_fajr_tomorrow_when_computed() {
        let date = NaiveDate::from_ymd_opt(2015, 7, 12).unwrap();
        let coordinates = Coordinates::new(35.7750, -78.6336);
        let pt = PrayerTimes::computed(date, coordinates, Method::NorthAmerica.parameters());

        assert!(pt.time(Prayer::Maghrib) < pt.midnight());
        assert!(pt.midnight() < pt.last_third_of_night());
        assert!(pt.last_third_of_night() < pt.time(Prayer::FajrTomorrow));
    }

    #[test]
    fn adjusted_shifts_each_precomputed_prayer_by_its_minutes() {
        let adjustments = TimeAdjustment {
            fajr: -2,
            sunrise: 1,
            dhuhr: 3,
            asr: -4,
            maghrib: 5,
            ishaa: -6,
        };
        let pt = beirut(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()).adjusted(adjustments);

        let at = |d, h, m| Utc.with_ymd_and_hms(2026, 1, d, h, m, 0).unwrap();
        assert_eq!(pt.time(Prayer::Fajr), at(1, 3, 5));
        assert_eq!(pt.time(Prayer::Sunrise), at(1, 4, 44));
        assert_eq!(pt.time(Prayer::Dhuhr), at(1, 9, 44));
        assert_eq!(pt.time(Prayer::Asr), at(1, 12, 17));
        assert_eq!(pt.time(Prayer::Maghrib), at(1, 14, 50));
        assert_eq!(pt.time(Prayer::Ishaa), at(1, 16, 1));
        assert_eq!(pt.time(Prayer::FajrTomorrow), at(2, 3, 5));
    }

    #[test]
    fn adjusting_the_result_matches_adjusting_through_parameters() {
        let adjustments = TimeAdjustment {
            fajr: -3,
            sunrise: 2,
            dhuhr: 1,
            asr: -1,
            maghrib: 4,
            ishaa: -5,
        };
        let date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let places = [
            Coordinates::new(21.4225, 39.8262),
            Coordinates::new(51.5072, -0.1276),
            Coordinates::new(59.91, 10.75),
        ];

        for coordinates in places {
            for method in ALL_METHODS {
                let mut with_params = method.parameters();
                with_params.adjustments = adjustments;
                let expected = PrayerTimes::computed(date, coordinates, with_params);

                let actual = PrayerTimes::computed(date, coordinates, method.parameters())
                    .adjusted(adjustments);

                assert_eq!(actual, expected, "{method:?} at {coordinates:?}");
            }
        }
    }

    #[test]
    fn fajr_tomorrow_matches_computing_tomorrows_fajr_directly() {
        let dates = [
            NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2026, 3, 20).unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
            NaiveDate::from_ymd_opt(2028, 2, 28).unwrap(),
        ];
        let places = [
            Coordinates::new(33.8938, 35.5018),
            Coordinates::new(51.5072, -0.1276),
            Coordinates::new(59.91, 10.75),
        ];

        for date in dates {
            let next_day = date.succ_opt().unwrap();
            for coordinates in places {
                for method in ALL_METHODS {
                    let today = PrayerTimes::computed(date, coordinates, method.parameters());
                    let tomorrow =
                        PrayerTimes::computed(next_day, coordinates, method.parameters());

                    assert_eq!(
                        today.time(Prayer::FajrTomorrow),
                        tomorrow.time(Prayer::Fajr),
                        "{method:?} on {date} at {coordinates:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn precomputed_fajr_tomorrow_rolls_over_the_year() {
        let pt = beirut(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
        let next = beirut(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());

        assert_eq!(pt.time(Prayer::FajrTomorrow), next.time(Prayer::Fajr));
    }

    #[test]
    fn sunset_rounding_to_midnight_utc_rolls_over_to_the_next_day() {
        // Toronto, 14 April: sunset falls in the last 30 seconds before 00:00 UTC.
        let date = NaiveDate::from_ymd_opt(2026, 4, 14).unwrap();
        let toronto = Coordinates::new(43.6532, -79.3832);
        let pt = PrayerTimes::computed(date, toronto, Method::MuslimWorldLeague.parameters());

        assert_eq!(
            pt.time(Prayer::Maghrib),
            Utc.with_ymd_and_hms(2026, 4, 15, 0, 0, 0).unwrap()
        );
    }

    #[test]
    fn unreachable_twilight_angles_fall_back_to_the_middle_of_the_night() {
        // London, 21 June: the sun never gets 18° (fajr) or 17° (ishaa) below the
        // horizon, so MWL's default high-latitude rule puts both at mid-night.
        let date = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let london = Coordinates::new(51.5072, -0.1276);
        let pt = PrayerTimes::computed(date, london, Method::MuslimWorldLeague.parameters());

        let fajr_to_sunrise = pt.time(Prayer::Sunrise) - pt.time(Prayer::Fajr);
        let maghrib_to_ishaa = pt.time(Prayer::Ishaa) - pt.time(Prayer::Maghrib);

        assert!(
            (fajr_to_sunrise - maghrib_to_ishaa).num_seconds().abs() <= 60,
            "fajr is {fajr_to_sunrise} before sunrise, ishaa is {maghrib_to_ishaa} after maghrib"
        );
    }

    #[test]
    fn computed_handles_every_day_of_the_year_outside_the_polar_circles() {
        let places = [
            ("Toronto", Coordinates::new(43.6532, -79.3832)),
            ("Paris", Coordinates::new(48.8566, 2.3522)),
            ("London", Coordinates::new(51.5072, -0.1276)),
            ("Berlin", Coordinates::new(52.52, 13.405)),
            ("Oslo", Coordinates::new(59.9139, 10.7522)),
            ("Jakarta", Coordinates::new(-6.2088, 106.8456)),
            ("Sydney", Coordinates::new(-33.8688, 151.2093)),
        ];
        let methods = [
            Method::MuslimWorldLeague,
            Method::Egyptian,
            Method::UmmAlQura,
            Method::MoonsightingCommittee,
            Method::NorthAmerica,
            Method::Singapore,
        ];

        for (name, coordinates) in places {
            for method in methods {
                let mut date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
                while date.year() == 2026 {
                    let pt = PrayerTimes::computed(date, coordinates, method.parameters());
                    let order = [
                        Prayer::Fajr,
                        Prayer::Sunrise,
                        Prayer::Dhuhr,
                        Prayer::Asr,
                        Prayer::Maghrib,
                    ];
                    for pair in order.windows(2) {
                        assert!(
                            pt.time(pair[0]) < pt.time(pair[1]),
                            "{name} {method:?} {date}: {:?} is not before {:?}",
                            pair[0],
                            pair[1]
                        );
                    }
                    assert!(
                        pt.time(Prayer::Maghrib) <= pt.time(Prayer::Ishaa),
                        "{name} {method:?} {date}: ishaa is before maghrib"
                    );
                    date = date.succ_opt().unwrap();
                }
            }
        }
    }
}
