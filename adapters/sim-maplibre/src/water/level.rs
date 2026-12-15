//! Visual water elevations in metres above the render datum. A cached DEM
//! sample is only a per-patch estimate and may include terrain exaggeration.

use super::manager::DrawnWaterTile;

/// The photogrammetry rejection plane is separate from the visible surface.
pub(super) const CUTOUT_MSL_M: f64 = 3.50;

#[derive(Clone, Copy)]
struct Level {
    estimated_msl_m: f64,
    render_clearance_m: f64,
}

impl Level {
    fn ocean(cutout: bool) -> Self {
        Self {
            estimated_msl_m: 0.0,
            render_clearance_m: if cutout { 0.0 } else { 1.15 },
        }
    }

    fn inland(estimate: Option<f64>) -> Option<Self> {
        Some(Self {
            estimated_msl_m: estimate?,
            render_clearance_m: 0.45,
        })
    }

    fn rendered_msl_m(self) -> f64 {
        self.estimated_msl_m + self.render_clearance_m
    }
}

impl DrawnWaterTile {
    /// Both geometry and its reflected camera wait for the inland estimate.
    pub(super) fn render_level_m(&self, cutout: bool) -> Option<f64> {
        let level = if self.patch.inland_sample.is_some() {
            Level::inland(self.elevation_m)?
        } else {
            Level::ocean(cutout)
        };
        Some(level.rendered_msl_m())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearance_is_render_only_and_missing_inland_estimates_stay_missing() {
        assert!(Level::inland(None).is_none());
        for h in [-213.0, 0.0, 613.0] {
            let lake = Level::inland(Some(h));
            assert_eq!(lake.map(|l| l.estimated_msl_m), Some(h));
            assert_eq!(lake.map(Level::rendered_msl_m), Some(h + 0.45));
        }
        assert_eq!(Level::ocean(false).estimated_msl_m, 0.0);
        assert_eq!(Level::ocean(false).rendered_msl_m(), 1.15);
        assert_eq!(Level::ocean(true).rendered_msl_m(), 0.0);
        assert_eq!(CUTOUT_MSL_M, 3.50);
    }
}
