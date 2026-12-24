use super::*;

const PLANET_M: f64 = 6_371_000.0;
const SKY: Sky = Sky {
    cover: 0.45,
    depth_m: 2_900.0,
};

fn found(centre: DVec3, reach_m: f64, sky: Sky) -> Vec<Cloud> {
    let region = Region {
        centre: centre.normalize(),
        planet_m: PLANET_M,
        reach_m,
    };
    super::super::tests::stages().map_or_else(Vec::new, |stages| clouds(&region, sky, stages))
}

// Part of the ground below cloud, from the discs that have the area of each footprint.
fn shaded(centre: DVec3, sky: Sky) -> f64 {
    let stages = super::super::tests::stages().unwrap_or_default();
    let centre = centre.normalize();
    let [east, north, _] = super::super::axes(centre);
    let list: Vec<_> = found(centre, 60_000.0, sky)
        .iter()
        .map(|c| {
            let area = stages.get(c.stage).map_or(0.0, |s| s.area_m2) * c.scale * c.scale;
            (
                c.place.dot(east) * PLANET_M,
                c.place.dot(north) * PLANET_M,
                f64::from(area) / std::f64::consts::PI,
            )
        })
        .collect();
    let mut under = 0;
    for k in 0..6_400_i32 {
        let (x, y) = (
            f64::from(k % 80 - 40) * 1_000.0,
            f64::from(k / 80 - 40) * 1_000.0,
        );
        let hit = list
            .iter()
            .any(|&(a, b, r2)| (x - a).powi(2) + (y - b).powi(2) < r2);
        under += i32::from(hit);
    }
    f64::from(under) / 6_400.0
}

#[test]
fn every_viewer_finds_the_same_clouds() {
    let here = DVec3::new(0.21, -0.72, 0.55).normalize();
    let there = beside(here, 0.13, [9_000.0 / PLANET_M, 0.0]);
    let far = found(there, 40_000.0, SKY);
    let near: Vec<_> = found(here, 20_000.0, SKY);
    assert!(near.len() > 50, "only {} clouds", near.len());
    for cloud in near {
        // Members stand up to five kilometres from the tower of their group.
        assert!(far.contains(&cloud), "{cloud:?}");
    }
}

#[test]
fn edges_corners_and_poles_look_like_everywhere_else() {
    let middle = found(DVec3::X, 300_000.0, SKY).len() as f64;
    for place in [
        DVec3::Z,
        DVec3::NEG_Z,
        DVec3::new(1.0, 1.0, 0.0),
        DVec3::new(-1.0, 0.02, 1.0),
        DVec3::new(1.0, -1.0, 1.0),
        DVec3::new(0.3, -0.8, 0.6),
    ] {
        let ratio = found(place, 300_000.0, SKY).len() as f64 / middle;
        assert!(
            (0.8..1.25).contains(&ratio),
            "{place} has {ratio:.2} of the usual number"
        );
    }
}

#[test]
fn the_ground_under_cloud_follows_the_weather() {
    for depth_m in [500.0, 1_100.0, 2_900.0] {
        let mut last = 0.0;
        for cover in [0.15, 0.35, 0.55, 0.75] {
            let sky = Sky { cover, depth_m };
            let share = shaded(DVec3::new(0.3, -0.8, 0.6), sky);
            tracing::debug!(depth_m, cover, share, "ground under cumulus");
            assert!(
                share > last,
                "{depth_m} m, {cover}: {share:.2} after {last:.2}"
            );
            assert!(
                (share - f64::from(cover)).abs() < 0.07,
                "{depth_m} m, {cover}: {share:.2}"
            );
            last = share;
        }
    }
}

#[test]
fn clouds_stay_inside_their_layer() {
    let stages = super::super::tests::stages().unwrap_or_default();
    for depth_m in [300.0, 1_100.0, 2_900.0, 4_500.0] {
        for cloud in found(
            DVec3::Y,
            60_000.0,
            Sky {
                cover: 0.5,
                depth_m,
            },
        ) {
            let top = stages.get(cloud.stage).map_or(0.0, |s| s.top_m) * cloud.scale;
            assert!(top < 1.25 * depth_m, "{top} m in a layer of {depth_m} m");
        }
    }
}
