//! Scales of the flight-deck gauges: the angle of a hand, degrees clockwise
//! from twelve, at each reading. The dial is printed and the hand is turned by
//! the same law.

/// Straight stretches between `[reading, degrees]` points in rising order.
#[derive(Clone, Copy, Debug)]
pub(super) struct Law(&'static [[f32; 2]]);

impl Law {
    /// Angle at `reading`, stopped at either end of the scale.
    pub(super) fn at(self, reading: f32) -> f32 {
        let mut held = self.0.first().copied().unwrap_or_default();
        for &[value, deg] in self.0 {
            let [from, start] = held;
            if reading <= value {
                let span = (value - from).max(f32::EPSILON);
                return start + (deg - start) * ((reading - from) / span).clamp(0., 1.);
            }
            held = [value, deg];
        }
        let [_, end] = held;
        end
    }

    /// The last reading on the scale.
    pub(super) fn end(self) -> f32 {
        self.0.last().map_or(0., |&[value, _]| value)
    }
}

/// Radar altimeter, feet, measured off both dials in US Navy photograph
/// DN-ST-86 of a P-3C panel, to about 4 degrees.
pub(super) const RADAR_FT: Law = Law(&[
    [0., 0.],
    [100., 40.],
    [200., 81.],
    [300., 120.],
    [400., 161.],
    [500., 180.],
    [600., 193.],
    [700., 205.],
    [800., 222.],
    [900., 239.],
    [1_000., 258.],
    [2_000., 274.],
    [3_000., 291.],
    [4_000., 308.],
    [5_000., 325.],
]);

/// Angle of attack. The scale runs anticlockwise from the foot of the dial, as
/// the 10, 20 and 30 on the same panel lie. One unit is taken as one degree.
pub(super) const INCIDENCE_DEG: Law = Law(&[[-4., 243.], [30., -77.]]);

/// Outside air temperature on the left of its dial, warm at the top.
pub(super) const AIR_C: Law = Law(&[[-50., -167.5], [50., -12.5]]);

/// Fowler flap travel at each deflection: the detents of the flight model.
pub(super) const FLAP_TRAVEL_PERCENT: Law = Law(&[[0., 0.], [10., 39.], [18., 78.], [40., 100.]]);

/// Flap travel, percent, from the marks at 20 and 60 and the LAND block.
pub(super) const FLAP_PERCENT: Law = Law(&[[0., 0.], [100., 272.]]);

/// Brake pressure, thousands of pounds per square inch. The span is assumed.
pub(super) const BRAKE_KPSI: Law = Law(&[[0., -135.], [4., 135.]]);
