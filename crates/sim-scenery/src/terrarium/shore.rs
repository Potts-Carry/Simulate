//! A render-only coastal profile for vector shorelines with a measured distance.

use super::TerrariumTile;

/// One sample of a mapped coast at a terrain texel centre.
#[derive(Clone, Copy, Debug)]
pub struct ShoreSample {
    /// Whether the point is inside the marine water polygon.
    pub ocean: bool,
    /// Unsigned horizontal distance to the nearest real marine boundary in metres.
    pub distance_m: f32,
    /// Mapped beach coverage, feathered from one on sand to zero on other land.
    pub sand: f32,
}

impl TerrariumTile {
    /// Lay a render copy of the DEM onto a surveyed coastline. A continuous
    /// landward slope removes the step between bathymetry and the land survey.
    /// Keep this separate from the tile handed to the flight model.
    ///
    /// Supply the distance between texel centres in metres and one sample for
    /// each texel in row-major order. Invalid input leaves the tile unchanged.
    pub fn drape_mapped_coast(&mut self, samples: &[ShoreSample], pixel_m: f32) -> bool {
        if samples.len() != self.heights_m.len()
            || !pixel_m.is_finite()
            || pixel_m <= 0.0
            || samples.iter().any(|s| {
                !s.distance_m.is_finite() || s.distance_m < 0.0 || !(0.0..=1.0).contains(&s.sand)
            })
        {
            return false;
        }
        let mut changed = false;
        for (height, sample) in self.heights_m.iter_mut().zip(samples) {
            let h = if sample.ocean {
                0.0
            } else {
                sample.grade(*height)
            };
            changed |= h != *height;
            *height = h;
        }
        // The offshore survey sometimes extends beneath small islands.
        // Flood only the connected negative component, stopping at a ridge.
        for (i, sample) in samples.iter().enumerate() {
            if sample.distance_m <= pixel_m && self.heights_m.get(i).is_some_and(|&h| h < 0.0) {
                self.raise_submerged(i);
                changed = true;
            }
        }
        self.drape_ocean_surface(None, pixel_m) || changed
    }
}

impl ShoreSample {
    fn grade(self, h: f32) -> f32 {
        let d = self.distance_m;
        if d >= 110.0 || h < 0.0 {
            return h;
        }
        // Dunes and cliffs have different profiles. Use distance in metres
        // throughout, so a change of zoom doesn't move the foot of the bank.
        let sand = self.sand;
        let bank = d * (0.093 + 0.81 * ramp(6.0, 29.0, d));
        let beach = d * (0.064 + 0.075 * ramp(24.0, 85.0, d));
        let limit = bank + sand * (beach - bank);
        let blend = 1.0 - ramp(10.0 + 54.0 * sand, 33.0 + 77.0 * sand, d);
        // A land survey can also end in a flat block of zeroes. Rebuild
        // the low side only inside confirmed sand, below the dune line.
        let floor = beach * sand * (1.0 - ramp(32.0, 72.0, d));
        let graded = h.max(floor).min(limit);
        h + (graded - h) * blend
    }
}

fn ramp(start: f32, end: f32, x: f32) -> f32 {
    let t = ((x - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beach_joins_without_a_step_but_keeps_the_headland() -> Result<(), crate::SceneryError> {
        let mut dem = TerrariumTile::from_heights(6, 1, vec![8., 38., 38., 4., 38., 38.])?;
        let samples = [6.0, 1.5, 22.0, 48.0, 120.0, 22.0].map(|d| ShoreSample {
            ocean: false,
            distance_m: d,
            sand: 1.0,
        });
        let [mut sea, a, b, c, d, mut headland] = samples;
        sea.ocean = true;
        headland.sand = 0.0;
        assert!(dem.drape_mapped_coast(&[sea, a, b, c, d, headland], 4.5));
        assert_eq!(dem.texel(0, 0), Some(0.0));
        assert!(dem.texel(1, 0).is_some_and(|h| (0.0..0.12).contains(&h)));
        assert!(dem.texel(2, 0).is_some_and(|h| (1.3..1.5).contains(&h)));
        assert_eq!(dem.texel(3, 0), Some(4.0));
        assert_eq!(dem.texel(4, 0), Some(38.0));
        assert!(dem.texel(5, 0).is_some_and(|h| h > 24.0));
        Ok(())
    }

    #[test]
    fn grade_is_zoom_independent_and_preserves_polders() -> Result<(), crate::SceneryError> {
        let raw = TerrariumTile::from_heights(4, 1, vec![-9., -14., 18., -3.])?;
        let samples = [1.0, 6.0, 15.0, 45.0].map(|distance_m| ShoreSample {
            ocean: false,
            distance_m,
            sand: 0.7,
        });
        let mut fine = raw.clone();
        let mut coarse = raw.clone();
        assert!(!fine.drape_mapped_coast(&[], 3.0));
        assert_eq!(fine, raw);
        assert!(fine.drape_mapped_coast(&samples, 3.0));
        assert!(coarse.drape_mapped_coast(&samples, 9.0));
        assert_eq!(fine, coarse);
        assert_eq!(fine.texel(1, 0), Some(0.0));
        assert_eq!(fine.texel(3, 0), Some(-3.0));
        Ok(())
    }

    #[test]
    fn invalid_coast_is_rejected_before_mutating_any_texels() -> Result<(), crate::SceneryError> {
        let original = TerrariumTile::from_heights(2, 1, vec![4.0, 5.0])?;
        let sea = ShoreSample {
            ocean: true,
            distance_m: 0.0,
            sand: 0.0,
        };
        for (d, sand) in [
            (f32::NAN, 0.0),
            (-1.0, 1.0),
            (0.0, f32::INFINITY),
            (0.0, 1.1),
        ] {
            let mut tile = original.clone();
            let bad = ShoreSample {
                ocean: false,
                distance_m: d,
                sand,
            };
            assert!(!tile.drape_mapped_coast(&[sea, bad], 1.0));
            assert_eq!(tile, original);
        }
        Ok(())
    }

    #[test]
    fn discontinuous_survey_on_a_mapped_beach_grades_both_sides() {
        let beach = ShoreSample {
            ocean: false,
            distance_m: 26.0,
            sand: 1.0,
        };
        assert!((beach.grade(0.0) - beach.grade(38.0)).abs() < 0.001);
        let bank = ShoreSample { sand: 0.0, ..beach };
        assert_eq!(bank.grade(0.0), 0.0);
        assert_eq!(bank.grade(12.0), 12.0);
    }
}
