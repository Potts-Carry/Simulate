//! Boxes in latitude and longitude that rule out areas before their outline is looked at.

/// The smallest box around some positions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeoBounds {
    south: f64,
    north: f64,
    west: f64,
    east: f64,
}

impl GeoBounds {
    /// The box around positions given as latitude and longitude in degrees. Without any position it
    /// meets nothing.
    #[must_use]
    pub fn around(positions: impl IntoIterator<Item = (f64, f64)>) -> Self {
        let nowhere = Self {
            south: f64::INFINITY,
            north: f64::NEG_INFINITY,
            west: f64::INFINITY,
            east: f64::NEG_INFINITY,
        };
        positions
            .into_iter()
            .fold(nowhere, |held, (lat_deg, lon_deg)| Self {
                south: held.south.min(lat_deg),
                north: held.north.max(lat_deg),
                west: held.west.min(lon_deg),
                east: held.east.max(lon_deg),
            })
    }

    /// True when the position is in the box or on its edge.
    #[must_use]
    pub fn contains(&self, lat_deg: f64, lon_deg: f64) -> bool {
        (self.south..=self.north).contains(&lat_deg) && (self.west..=self.east).contains(&lon_deg)
    }

    /// True when both boxes have a position in common.
    #[must_use]
    pub fn meets(&self, other: &Self) -> bool {
        self.south <= other.north
            && other.south <= self.north
            && self.west <= other.east
            && other.west <= self.east
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_meet_when_they_touch_and_not_beside_each_other() {
        let new_york = GeoBounds::around([(40.5, -74.5), (41.0, -73.5)]);
        assert!(new_york.contains(41.0, -73.5));
        assert!(!new_york.contains(41.1, -74.0));
        let touching = GeoBounds::around([(41.0, -73.5), (42.0, -72.0)]);
        assert!(new_york.meets(&touching) && touching.meets(&new_york));
        let beside = GeoBounds::around([(40.6, -73.0), (40.9, -72.0)]);
        assert!(!new_york.meets(&beside));
    }

    #[test]
    fn no_position_meets_nothing() {
        let nothing = GeoBounds::around([]);
        assert!(!nothing.contains(0.0, 0.0));
        assert!(!nothing.meets(&GeoBounds::around([(0.0, 0.0)])));
    }
}
