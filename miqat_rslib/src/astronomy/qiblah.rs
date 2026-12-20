use crate::astronomy::unit::Coordinates;
use miqat::prelude::Qiblah;

/// Direction of the Qiblah from `coordinates`, in degrees clockwise from true north
/// (0..360). Elevation is ignored.
#[uniffi::export]
pub fn qiblah_direction(coordinates: Coordinates) -> f64 {
    Qiblah::new(coordinates).value()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qiblah_direction_is_within_a_full_turn_in_every_quadrant() {
        // New York (~58°) comes straight out of atan2; Sydney (~277°) and
        // Anchorage (~351°) come out negative and have to be unwound.
        for (latitude, longitude) in [
            (40.7128, -74.0059),
            (-33.8688, 151.2093),
            (61.2181, -149.9003),
        ] {
            let direction = qiblah_direction(Coordinates {
                latitude,
                longitude,
                elevation: 0.0,
            });

            assert!(
                (0.0..360.0).contains(&direction),
                "({latitude}, {longitude}) -> {direction}"
            );
        }
    }
}
