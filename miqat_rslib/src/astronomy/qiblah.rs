use crate::astronomy::unit::Coordinates;
use miqat::prelude::Qiblah;

/// Direction of the Qiblah from `coordinates`, in degrees clockwise from true north
/// (0..360).
#[uniffi::export]
pub fn qiblah(coordinates: Coordinates) -> f64 {
    Qiblah::new(coordinates).value()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qiblah_from_new_york_city() {
        let nyc = Coordinates {
            latitude: 40.7128,
            longitude: -74.0059,
            elevation: 0.0,
        };

        assert!((qiblah(nyc) - 58.4817635).abs() < 1e-7);
    }
}
