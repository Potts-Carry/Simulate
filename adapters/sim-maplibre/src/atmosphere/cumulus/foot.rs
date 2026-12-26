//! A flat, broad underside for the simulated clouds.
//!
//! The turrets of the simulated cloud bulge out over a narrow foot, so that it looks like a
//! ball from the side. Air condenses at the same height below all of a real cumulus.

use super::Stage;

/// Share of the height of a cloud that the foot takes up.
const SHARE: f32 = 0.35;
/// Metres that the side of the foot draws in for every metre down.
/// More would use up the narrow lobes before they reach the base.
const SLOPE: f32 = 0.12;
/// Steps of the stored distance in a metre.
const STEPS: f32 = 255.0 / 320.0;

/// Fills the foot of every cloud with the outline of the levels above it.
///
/// `distance` and `water` hold one byte for each texel, level by level, and `sheet` is the
/// number of texels in a level.
pub(super) fn widen(distance: &mut [u8], water: &mut [u8], stages: &[Stage], sheet: usize) {
    for stage in stages {
        let loss = (SLOPE * stage.level_m * STEPS).round() as u8;
        let foot = (SHARE * stage.levels as f32) as usize;
        for level in (0..foot).rev() {
            let start = (stage.first_level as usize + level) * sheet;
            let shape = distance.split_at_mut_checked(start + sheet);
            let wet = water.split_at_mut_checked(start + sheet);
            let (Some((shape, shape_above)), Some((wet, wet_above))) = (shape, wet) else {
                return;
            };
            let here = shape.iter_mut().zip(wet).skip(start);
            for ((d, w), (&above, &rich)) in here.zip(shape_above.iter().zip(&*wet_above)) {
                let filled = above.saturating_sub(loss);
                if filled > *d {
                    (*d, *w) = (filled, rich.max(*w));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ledge_reaches_down_to_the_base_and_draws_in_on_the_way() {
        let stage = Stage {
            levels: 10,
            level_m: 20.0,
            ..Stage::default()
        };
        // A stem in the first of three columns, a ledge over the second, nothing over the third.
        let mut distance = [200, 0, 0].repeat(10);
        let mut water = [90, 0, 0].repeat(10);
        for level in 3..10 {
            for (plane, value) in [(&mut distance, 180), (&mut water, 70)] {
                if let Some(texel) = plane.get_mut(3 * level + 1) {
                    *texel = value;
                }
            }
        }
        let above = distance.clone();
        widen(&mut distance, &mut water, &[stage], 3);
        let column = |plane: &[u8], n: usize| {
            let column = plane.iter().copied().skip(n).step_by(3);
            column.collect::<Vec<_>>()
        };
        assert_eq!(column(&distance, 0), [200; 10]);
        assert_eq!(column(&distance, 2), [0; 10]);
        let ledge = column(&distance, 1);
        assert_eq!(ledge.first_chunk(), Some(&[174, 176, 178]));
        assert_eq!(ledge.get(3..), column(&above, 1).get(3..));
        assert_eq!(column(&water, 1), [70; 10]);
        assert_eq!(column(&water, 2), [0; 10]);
    }
}
