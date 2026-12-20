use crate::astronomy::ops;
use crate::astronomy::unit::Angle;
use crate::astronomy::unit::Coordinates;
use crate::astronomy::unit::Stride;
use chrono::DateTime;
use chrono::Datelike;
use chrono::Duration;
use chrono::TimeZone;
use chrono::Utc;

#[derive(PartialEq, Debug, Copy, Clone)]
pub struct SolarCoordinates {
    // The declination of the sun, the angle between
    // the rays of the Sun and the plane of the Earth's equator.
    declination: Angle,

    // Right ascension of the Sun, the angular distance on the
    // celestial equator from the vernal equinox to the hour circle.
    right_ascension: Angle,

    // Apparent sidereal time, the hour angle of the vernal equinox.
    apparent_sidereal_time: Angle,
}

impl SolarCoordinates {
    fn new(julian_day: f64) -> Self {
        let julian_century = ops::julian_century(julian_day);
        let mean_solar_longitude = ops::mean_solar_longitude(julian_century);
        let mean_lunar_longitude = ops::mean_lunar_longitude(julian_century);
        let ascending_lunar_node = ops::ascending_lunar_node_longitude(julian_century);
        let apparent_solar_longitude =
            ops::apparent_solar_longitude(julian_century, mean_solar_longitude).radians();

        let mean_sidereal_time = ops::mean_sidereal_time(julian_century);
        let nutation_longitude = ops::nutation_in_longitude(
            mean_solar_longitude,
            mean_lunar_longitude,
            ascending_lunar_node,
        );
        let nutation_obliq = ops::nutation_in_obliquity(
            mean_solar_longitude,
            mean_lunar_longitude,
            ascending_lunar_node,
        );

        let mean_obliq_ecliptic = ops::mean_obliquity_of_the_ecliptic(julian_century);
        let apparent_obliq_ecliptic =
            ops::apparent_obliquity_of_the_ecliptic(julian_century, mean_obliq_ecliptic).radians();

        // Equation from Astronomical Algorithms page 165
        let declination = Angle::from_radians(
            (apparent_obliq_ecliptic.sin() * apparent_solar_longitude.sin()).asin(),
        );

        // Equation from Astronomical Algorithms page 165
        let right_ascension = Angle::from_radians(
            (apparent_obliq_ecliptic.cos() * apparent_solar_longitude.sin())
                .atan2(apparent_solar_longitude.cos()),
        )
        .unwound();

        // Equation from Astronomical Algorithms page 88
        let apparent_sidereal_time = Angle::new(
            mean_sidereal_time.degrees
                + ((nutation_longitude * 3600.0)
                    * Angle::new(mean_obliq_ecliptic.degrees + nutation_obliq)
                        .radians()
                        .cos())
                    / 3600.0,
        );

        SolarCoordinates {
            declination,
            right_ascension,
            apparent_sidereal_time,
        }
    }
}

// Solar Time
#[derive(Debug, Copy, Clone)]
pub struct SolarTime {
    date: DateTime<Utc>,
    observer: Coordinates,
    solar: SolarCoordinates,
    pub transit: DateTime<Utc>,
    pub sunrise: DateTime<Utc>,
    pub sunset: DateTime<Utc>,
    prev_solar: SolarCoordinates,
    next_solar: SolarCoordinates,
    approx_transit: f64,
}

impl SolarTime {
    pub fn new(date: DateTime<Utc>, coordinates: Coordinates) -> SolarTime {
        // All calculation need to occur at 0h0m UTC
        let today = Utc
            .with_ymd_and_hms(date.year(), date.month(), date.day(), 0, 0, 0)
            .single()
            .expect("Invalid date received.");
        let tomorrow = today.tomorrow();
        let yesterday = today.yesterday();
        let prev_solar = SolarCoordinates::new(yesterday.julian_day());
        let solar = SolarCoordinates::new(today.julian_day());
        let next_solar = SolarCoordinates::new(tomorrow.julian_day());
        // Standard sunrise/sunset depression is -50′ (refraction + solar
        // semi-diameter). An observer above sea level sees the horizon drop by
        // the horizon dip, so the sun must travel further before it appears to
        // rise or set. dip(degrees) ≈ 0.0293 * sqrt(elevation_in_metres).
        let dip = 0.0293 * coordinates.elevation.max(0.0).sqrt();
        let solar_altitude = Angle::new(-50.0 / 60.0 - dip);
        let approx_transit = ops::approximate_transit(
            coordinates.longitude_angle(),
            solar.apparent_sidereal_time,
            solar.right_ascension,
        );
        let transit_time = ops::corrected_transit(
            approx_transit,
            coordinates.longitude_angle(),
            solar.apparent_sidereal_time,
            solar.right_ascension,
            prev_solar.right_ascension,
            next_solar.right_ascension,
        );
        let sunrise_time = ops::corrected_hour_angle(
            approx_transit,
            solar_altitude,
            coordinates,
            false,
            solar.apparent_sidereal_time,
            solar.right_ascension,
            prev_solar.right_ascension,
            next_solar.right_ascension,
            solar.declination,
            prev_solar.declination,
            next_solar.declination,
        );
        let sunset_time = ops::corrected_hour_angle(
            approx_transit,
            solar_altitude,
            coordinates,
            true,
            solar.apparent_sidereal_time,
            solar.right_ascension,
            prev_solar.right_ascension,
            next_solar.right_ascension,
            solar.declination,
            prev_solar.declination,
            next_solar.declination,
        );

        SolarTime {
            date,
            observer: coordinates,
            solar,
            transit: SolarTime::setting_hour(transit_time, &date).unwrap(),
            sunrise: SolarTime::setting_hour(sunrise_time, &date).unwrap(),
            sunset: SolarTime::setting_hour(sunset_time, &date).unwrap(),
            prev_solar,
            next_solar,
            approx_transit,
        }
    }

    /// Time at which the sun is at `angle` relative to the horizon, before or
    /// after transit. `None` when the sun never reaches that angle on this day,
    /// e.g. 18° below the horizon in a high-latitude summer.
    pub fn time_for_solar_angle(&self, angle: Angle, after_transit: bool) -> Option<DateTime<Utc>> {
        let hours = ops::corrected_hour_angle(
            self.approx_transit,
            angle,
            self.observer,
            after_transit,
            self.solar.apparent_sidereal_time,
            self.solar.right_ascension,
            self.prev_solar.right_ascension,
            self.next_solar.right_ascension,
            self.solar.declination,
            self.prev_solar.declination,
            self.next_solar.declination,
        );

        SolarTime::setting_hour(hours, &self.date)
    }

    pub fn afternoon(&self, shadow_length: f64) -> DateTime<Utc> {
        let absolute_degrees = (self.observer.latitude - self.solar.declination.degrees).abs();
        let tangent = Angle::new(absolute_degrees);
        let inverse = shadow_length + tangent.radians().tan();
        let angle = Angle::from_radians((1.0 / inverse).atan());

        self.time_for_solar_angle(angle, true)
            .expect("the sun always reaches the asr altitude outside polar regions")
    }

    /// Turns fractional hours after `date`'s midnight into a time rounded to the
    /// nearest minute. Hours outside 0..24 land on the previous or next day, and
    /// rounding up from 23:59:30 rolls over to the next day. Returns `None` when
    /// the hour is undefined, e.g. the sun never reaches the requested angle.
    fn setting_hour(value: f64, date: &DateTime<Utc>) -> Option<DateTime<Utc>> {
        if !value.is_finite() {
            return None;
        }
        let midnight = date.date_naive().and_hms_opt(0, 0, 0)?.and_utc();
        let minutes = (value * 60.0).round() as i64;
        midnight.checked_add_signed(Duration::minutes(minutes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astronomy::ops;
    use chrono::{Datelike, Local, TimeZone, Utc};

    #[test]
    fn solar_coordinates() {
        let julian_day = ops::julian_day(1992, 10, 13, 0.0);
        let solar = SolarCoordinates::new(julian_day);

        assert_eq!(solar.declination.degrees, -7.7850685152648795);
        assert_eq!(solar.right_ascension.degrees, 198.380_822_142_518_8);
        assert_eq!(
            solar.right_ascension.unwound().degrees,
            198.380_822_142_518_8
        );
    }

    #[test]
    fn zero_out_time_for_a_date() {
        // Local date below is 2019-01-11T04:41:19Z in UTC
        let utc_date = Utc
            .with_ymd_and_hms(2019, 1, 11, 23, 41, 19)
            .single()
            .expect("Invalid date and time provided");
        let updated = Utc
            .with_ymd_and_hms(utc_date.year(), utc_date.month(), utc_date.day(), 0, 0, 0)
            .single();

        assert_eq!(updated, Utc.with_ymd_and_hms(2019, 1, 11, 0, 0, 0).single());
    }

    #[test]
    fn calculate_date_for_tomorrow() {
        let date = Local
            .with_ymd_and_hms(2019, 1, 10, 0, 0, 0)
            .single()
            .expect("Invalid date and time provided");
        let tomorrow = date.tomorrow();

        assert_eq!(tomorrow.year(), 2019);
        assert_eq!(tomorrow.month(), 1);
        assert_eq!(tomorrow.day(), 11);
    }

    #[test]
    fn calculate_julian_date() {
        let utc = Utc
            .with_ymd_and_hms(1992, 10, 13, 0, 0, 0)
            .single()
            .expect("Invalid date and time provided");
        let julian_day = ops::julian_day(1992, 10, 13, 0.0);

        assert_eq!(utc.julian_day(), julian_day);
        // Astronomical Algorithms, example 25.a: 1992 October 13.0 = JD 2448908.5
        assert_eq!(julian_day, 2448908.5);
    }

    #[test]
    fn calculate_solar_time() {
        let coordinates = Coordinates::new(35.0 + 47.0 / 60.0, -78.0 - 39.0 / 60.0);
        let date = Utc
            .with_ymd_and_hms(2015, 7, 12, 0, 0, 0)
            .single()
            .expect("Invalid date and time provided");
        let solar = SolarTime::new(date, coordinates);
        let transit_date = Utc.with_ymd_and_hms(2015, 7, 12, 17, 20, 0).unwrap();
        let sunrise_date = Utc.with_ymd_and_hms(2015, 7, 12, 10, 8, 0).unwrap();
        let sunset_date = Utc.with_ymd_and_hms(2015, 7, 13, 00, 32, 0).unwrap();

        assert_eq!(solar.transit, transit_date);
        assert_eq!(solar.sunrise, sunrise_date);
        assert_eq!(solar.sunset, sunset_date);
    }

    #[test]
    fn elevation_shifts_sunrise_earlier_and_sunset_later() {
        let date = Utc
            .with_ymd_and_hms(2015, 7, 12, 0, 0, 0)
            .single()
            .expect("Invalid date and time provided");

        let sea_level = SolarTime::new(
            date,
            Coordinates::new(35.0 + 47.0 / 60.0, -78.0 - 39.0 / 60.0),
        );
        let elevated = SolarTime::new(
            date,
            Coordinates::new_with_elevation(35.0 + 47.0 / 60.0, -78.0 - 39.0 / 60.0, 1000.0),
        );

        // At altitude the horizon drops, so sunrise is earlier and sunset later.
        assert!(elevated.sunrise < sea_level.sunrise);
        assert!(elevated.sunset > sea_level.sunset);

        // Transit (solar noon) is independent of elevation.
        assert_eq!(elevated.transit, sea_level.transit);
    }

    #[test]
    fn calculate_time_for_solar_angle() {
        let coordinates = Coordinates::new(35.0 + 47.0 / 60.0, -78.0 - 39.0 / 60.0);
        let date = Utc
            .with_ymd_and_hms(2015, 7, 12, 0, 0, 0)
            .single()
            .expect("Invalida date and time provided");
        let solar = SolarTime::new(date, coordinates);
        let angle = Angle::new(-6.0);
        let twilight_start = solar.time_for_solar_angle(angle, false).unwrap();
        let twilight_end = solar.time_for_solar_angle(angle, true).unwrap();

        assert_eq!(twilight_start.format("%-k:%M").to_string(), "9:38");
        assert_eq!(twilight_end.format("%-k:%M").to_string(), "1:02");
    }

    #[test]
    fn calculate_corrected_hour_angle() {
        let coordinates = Coordinates::new(35.0 + 47.0 / 60.0, -78.0 - 39.0 / 60.0);
        let date = Utc
            .with_ymd_and_hms(2015, 7, 12, 0, 0, 0)
            .single()
            .expect("Invalid date and time provided");
        let today = Utc
            .with_ymd_and_hms(date.year(), date.month(), date.day(), 0, 0, 0)
            .single()
            .expect("Invalid date and time provided.");
        let tomorrow = today.tomorrow();
        let yesterday = today.yesterday();
        let prev_solar = SolarCoordinates::new(yesterday.julian_day());
        let solar = SolarCoordinates::new(today.julian_day());
        let next_solar = SolarCoordinates::new(tomorrow.julian_day());
        let solar_altitude = Angle::new(-50.0 / 60.0);
        let approx_transit = ops::approximate_transit(
            coordinates.longitude_angle(),
            solar.apparent_sidereal_time,
            solar.right_ascension,
        );
        let sunrise_time = ops::corrected_hour_angle(
            approx_transit,
            solar_altitude,
            coordinates,
            false,
            solar.apparent_sidereal_time,
            solar.right_ascension,
            prev_solar.right_ascension,
            next_solar.right_ascension,
            solar.declination,
            prev_solar.declination,
            next_solar.declination,
        );

        assert_eq!(sunrise_time, 10.131_800_480_632_85);
    }

    #[test]
    fn time_for_solar_angle_is_none_when_the_sun_never_reaches_the_angle() {
        // London, 21 June: the sun never gets 18° below the horizon.
        let date = Utc.with_ymd_and_hms(2026, 6, 21, 0, 0, 0).unwrap();
        let solar = SolarTime::new(date, Coordinates::new(51.5072, -0.1276));
        let angle = Angle::new(-18.0);

        assert_eq!(solar.time_for_solar_angle(angle, false), None);
        assert_eq!(solar.time_for_solar_angle(angle, true), None);
    }

    #[test]
    fn setting_hour_rolls_over_to_the_next_day_when_rounding_reaches_midnight() {
        let date = Utc.with_ymd_and_hms(2026, 4, 14, 0, 0, 0).unwrap();
        // 23:59:35
        let hours = 23.0 + 59.0 / 60.0 + 35.0 / 3600.0;

        assert_eq!(
            SolarTime::setting_hour(hours, &date),
            Some(Utc.with_ymd_and_hms(2026, 4, 15, 0, 0, 0).unwrap())
        );
    }

    #[test]
    fn setting_hour_wraps_hours_outside_the_day() {
        let date = Utc.with_ymd_and_hms(2026, 4, 14, 0, 0, 0).unwrap();

        assert_eq!(
            SolarTime::setting_hour(-0.5, &date),
            Some(Utc.with_ymd_and_hms(2026, 4, 13, 23, 30, 0).unwrap())
        );
        assert_eq!(
            SolarTime::setting_hour(24.25, &date),
            Some(Utc.with_ymd_and_hms(2026, 4, 15, 0, 15, 0).unwrap())
        );
    }

    #[test]
    fn setting_hour_is_none_for_an_undefined_hour() {
        let date = Utc.with_ymd_and_hms(2026, 4, 14, 0, 0, 0).unwrap();

        assert_eq!(SolarTime::setting_hour(f64::NAN, &date), None);
    }
}
