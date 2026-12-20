use miqat::Coordinates;
use miqat::prelude::Qiblah;

/// Direction of the Qiblah from `coordinates`, in degrees clockwise from true north
/// (0..360). Elevation is ignored.
#[uniffi::export]
pub fn qiblah_direction(coordinates: Coordinates) -> f64 {
    within_full_turn(Qiblah::new(coordinates).value())
}

/// Core's angle unwinding returns exactly 360.0 for a tiny negative bearing
/// (floating-point rounding), which is the same direction as 0.0.
fn within_full_turn(degrees: f64) -> f64 {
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

    #[test]
    fn qiblah_direction_in_degrees_from_true_north() {
        // Sydney and Anchorage have negative raw bearings, so this also covers
        // wrapping them into 0..360.
        for (name, coordinates, expected) in [
            ("New York", at(40.7128, -74.0059, 0.0), 58.48),
            ("Sydney", at(-33.8688, 151.2093, 0.0), 277.50),
            ("Anchorage", at(61.2181, -149.9003, 0.0), 350.88),
        ] {
            let direction = qiblah_direction(coordinates);

            assert!((direction - expected).abs() < 0.01, "{name}: {direction}");
        }
    }

    #[test]
    fn qiblah_direction_ignores_elevation() {
        assert_eq!(
            qiblah_direction(at(40.7128, -74.0059, 2_000.0)),
            qiblah_direction(at(40.7128, -74.0059, 0.0)),
        );
    }

    #[test]
    fn full_turn_wraps_to_zero() {
        assert_eq!(within_full_turn(360.0), 0.0);
        assert_eq!(within_full_turn(359.9), 359.9);
    }
}
