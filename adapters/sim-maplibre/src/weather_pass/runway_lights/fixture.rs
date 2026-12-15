//! Effective emitting apertures and pitch in metres for the projected image.
//! These are optical model parameters, independent of intensity step and housing size.

use super::GpuRunwayLight;
use glam::DVec3;

/// Aviation red for stop bars, edge restrictions and low indications.
pub(super) const RED: [f64; 3] = [1.0, 0.006, 0.004];
/// Aviation green for thresholds and tri-color on-slope indications.
pub(super) const GREEN: [f64; 3] = [0.004, 1.0, 0.15];
/// Caution-zone amber.
pub(super) const AMBER: [f64; 3] = [1.0, 0.39, 0.008];
/// Warm white for steady runway and approach lamps.
pub(super) const WHITE: [f64; 3] = [1.0, 0.94, 0.82];
/// Cool white for flashers and runway end identifiers.
pub(super) const STROBE: [f64; 3] = [0.81, 0.92, 1.0];

/// A lens with optional neighbours across and down the runway.
#[derive(Clone, Copy)]
pub(super) struct Fixture {
    diameter_m: f32,
    spacing: [f32; 4],
}

impl Fixture {
    /// High-intensity flasher with a 35 cm effective aperture.
    pub(super) const FLASHER: Self = Self::new(0.35, 0.0, 0.0);
    const INDICATOR: Self = Self::new(0.32, 0.0, 0.0);

    /// Model a lens and its neighbouring pitch across and along the runway, in metres.
    pub(super) const fn new(diameter_m: f32, across_m: f32, along_m: f32) -> Self {
        Self {
            diameter_m,
            spacing: [across_m, along_m, 0.0, 0.0],
        }
    }

    /// Signed spacing runs from the inboard unit toward the outboard unit.
    pub(super) fn indicator(step_m: f64, index: usize, gap_m: f64) -> Self {
        Self {
            spacing: [step_m as f32, 0.0, index as f32, gap_m as f32],
            ..Self::INDICATOR
        }
    }
}

/// Emit no geometry for extinguished or invalid lamps.
pub(super) fn push_light(
    out: &mut Vec<GpuRunwayLight>,
    pos_enu: DVec3,
    fixture: Fixture,
    [r, g, b]: [f64; 3],
    intensity: f64,
) {
    let intensity = intensity as f32;
    if intensity <= 0.0 || !intensity.is_finite() || !pos_enu.is_finite() {
        return;
    }
    out.push(GpuRunwayLight {
        pos_radius: pos_enu
            .as_vec3()
            .extend(fixture.diameter_m * 0.5)
            .to_array(),
        color_intensity: [r as f32, g as f32, b as f32, intensity],
        spacing: fixture.spacing,
    });
}
