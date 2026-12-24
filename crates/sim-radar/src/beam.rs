//! The height of a fan beam, cut into slices.

use sim_rf::two_way_response;

#[cfg(test)]
mod tests;

/// Slices the beam's height is cut into. In a beam 4 degrees tall they stand
/// 900 m apart at 200 km, finer than the rain is deep.
const SLICES: u32 = 41;
/// Reach of the outermost slice from the beam axis, in beamwidths. The
/// two-way pattern is 37 dB down there.
const SLICE_REACH: f64 = 1.25;

/// One slice of the beam's height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Slice {
    /// Elevation above the horizontal, radians.
    pub(crate) elevation_rad: f64,
    /// Share of the two-way response, the slices summing to one.
    pub(crate) weight: f64,
}

/// Elevation between neighbouring slices, radians.
pub(crate) fn slice_step_rad(beamwidth_deg: f64) -> f64 {
    (2.0 * SLICE_REACH * beamwidth_deg / f64::from(SLICES - 1)).to_radians()
}

/// The beam cut into slices about `axis_deg` above the horizontal.
pub(crate) fn slices(axis_deg: f64, beamwidth_deg: f64) -> Vec<Slice> {
    let step = 2.0 * SLICE_REACH / f64::from(SLICES - 1);
    let raw: Vec<(f64, f64)> = (0..SLICES)
        .map(|i| {
            let off_deg = (f64::from(i) * step - SLICE_REACH) * beamwidth_deg;
            let weight = two_way_response(off_deg, beamwidth_deg, 0.0);
            ((axis_deg + off_deg).to_radians(), weight)
        })
        .collect();
    let total: f64 = raw.iter().map(|(_, weight)| weight).sum();
    raw.into_iter()
        .map(|(elevation_rad, weight)| Slice {
            elevation_rad,
            weight: weight / total,
        })
        .collect()
}
