use miqat::Coordinates;
use miqat::prelude::Qiblah;

/// Direction of the Qiblah from `coordinates`, in degrees clockwise from true north
/// (0..360). Elevation is ignored. Latitude must be within ±90° (not validated); a NaN
/// or infinite latitude or longitude returns NaN.
#[uniffi::export]
pub fn qiblah_direction(coordinates: Coordinates) -> f64 {
    clamp_full_turn(Qiblah::new(coordinates).value())
}

/// Core's angle unwinding returns exactly 360.0 for a tiny negative bearing
/// (floating-point rounding), which is the same direction as 0.0.
fn clamp_full_turn(degrees: f64) -> f64 {
    if degrees >= 360.0 { 0.0 } else { degrees }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(latitude: f64, longitude: f64, elevation: f64) -> Coordinates {
        Coordinates {
            latitude,
            longitude,
            elevation,
        }
    }

    const NEW_YORK: (f64, f64) = (40.7128, -74.0059);
    const SYDNEY: (f64, f64) = (-33.8688, 151.2093);
    const ANCHORAGE: (f64, f64) = (61.2181, -149.9003);

    #[test]
    fn qiblah_direction_in_degrees_from_true_north() {
        // Sydney and Anchorage have negative raw bearings, which core wraps into 0..360.
        for (name, (latitude, longitude), expected) in [
            ("New York", NEW_YORK, 58.48),
            ("Sydney", SYDNEY, 277.50),
            ("Anchorage", ANCHORAGE, 350.88),
        ] {
            let direction = qiblah_direction(at(latitude, longitude, 0.0));

            assert!((direction - expected).abs() < 0.01, "{name}: {direction}");
        }
    }

    #[test]
    fn qiblah_direction_ignores_elevation() {
        for (latitude, longitude) in [NEW_YORK, SYDNEY, ANCHORAGE] {
            let at_sea_level = qiblah_direction(at(latitude, longitude, 0.0));

            for elevation in [-430.0, 2_000.0, 8_849.0] {
                assert_eq!(
                    qiblah_direction(at(latitude, longitude, elevation)),
                    at_sea_level,
                    "({latitude}, {longitude}) at {elevation} m"
                );
            }
        }
    }

    #[test]
    fn qiblah_direction_of_non_finite_coordinates_is_nan() {
        assert!(qiblah_direction(at(f64::NAN, 0.0, 0.0)).is_nan());
        assert!(qiblah_direction(at(0.0, f64::INFINITY, 0.0)).is_nan());
    }

    #[test]
    fn clamp_full_turn_wraps_only_a_full_turn_to_zero() {
        assert_eq!(clamp_full_turn(360.0), 0.0);
        assert_eq!(clamp_full_turn(359.99999999999994), 359.99999999999994);
        assert_eq!(clamp_full_turn(0.0), 0.0);
    }
}
