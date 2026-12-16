//! Sight lines from the three scans through the port quadrant.
//! Keep the inboard faces visible behind the staggered throttle levers.

use super::super::{Z4986_CAMERA, front_controls, wing_controls};
use super::{DVec2, fittings::points, project, visibility::Assembly, wing_cameras};
use sim_core::AirframeArticulation;

#[test]
fn upper_throttle_blades_clear_the_drum_in_both_views() {
    let mut state = AirframeArticulation::default();
    wing_controls(&mut state, true);
    let quadrant = Assembly::collect(&state, "EngineQuadrant");
    let [_, (_, size, camera)] = wing_cameras();
    for (pixel, suffix) in [
        ([175.9, 467.7], ""),
        ([174., 478.], ""),
        ([184., 464.], ""),
        ([189.6, 486.7], ""),
        ([192., 480.], ""),
        ([185., 491.], ""),
        ([159.8, 544.], "/Guides"),
        ([186., 524.], "/Guides"),
        ([175., 558.], "/Indicators"),
        ([178., 550.], "/Indicators"),
        ([172., 565.], "/Indicators"),
    ] {
        assert_eq!(
            quadrant.first(&camera, size, pixel),
            Some(suffix),
            "{pixel:?}"
        );
    }
    front_controls(&mut state);
    let quadrant = Assembly::collect(&state, "EngineQuadrant");
    for uv in [[192., 534.], [195., 530.]] {
        assert_eq!(
            quadrant.first(&Z4986_CAMERA, [788, 619], uv),
            Some("/Knobs"),
            "{uv:?}"
        );
    }
}

#[test]
fn observed_rims_constrain_both_size_and_position() {
    let [_, (_, size, camera)] = wing_cameras();
    let state = AirframeArticulation::default();
    for (path, x, samples) in [
        (
            "/EngineQuadrant/Guides",
            -0.2833,
            [
                [166., 466.],
                [173., 456.3],
                [182., 452.3],
                [187., 464.5],
                [178., 479.4],
                [169., 483.6],
            ],
        ),
        (
            "/EngineQuadrant",
            -0.2806,
            [
                [183., 487.8],
                [187.1, 479.3],
                [193.2, 476.5],
                [196., 484.8],
                [191.7, 494.7],
                [187., 496.9],
            ],
        ),
        (
            "/EngineQuadrant/Indicators",
            -0.287,
            [
                [167., 557.],
                [174.6, 548.8],
                [182.7, 548.4],
                [182., 559.3],
                [173., 567.9],
                [166.5, 565.2],
            ],
        ),
    ] {
        let rim = points(&state, path)
            .into_iter()
            .filter(|p| (p.x - x).abs() < 1e-6)
            .map(|p| project(&camera, size, p))
            .collect::<Vec<_>>();
        let mut sum = 0.;
        for xy in samples {
            let d = rim
                .iter()
                .map(|p| p.distance(DVec2::from_array(xy)))
                .fold(f64::INFINITY, f64::min);
            assert!(d < 2.1, "{path} {xy:?} missed by {d} px");
            sum += d * d;
        }
        assert!((sum / 6.).sqrt() < 1.4, "{path} rim");
    }
}
