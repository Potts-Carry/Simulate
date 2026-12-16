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

#[test]
fn paired_heads_on_the_rear_straps_are_resolved_from_each_wing() {
    let paired = [
        [[52.3, 554.6], [134.9, 475.2]],
        [[52.7, 561.0], [136.1, 481.]],
        [[36.9, 560.6], [125.1, 470.8]],
        [[36.9, 566.6], [125.8, 476.6]],
        [[51.3, 575.2], [134.6, 492.]],
        [[51.3, 583.2], [135.4, 499.2]],
    ];
    for (i, (name, size, cam)) in wing_cameras().into_iter().enumerate() {
        let mut state = AirframeArticulation::default();
        wing_controls(&mut state, i == 1);
        let body = Assembly::collect(&state, "EngineQuadrant");
        for pair in paired {
            let px = pair[i];
            assert_eq!(
                body.first(&cam, size, px),
                Some("/Guides"),
                "{name} at {px:?}"
            );
        }
    }
}

#[test]
fn pipe_elbows_and_stand_fasteners_follow_the_wing_and_front_views() {
    let mut state = AirframeArticulation::default();
    wing_controls(&mut state, true);
    let [_, (_, size, cam)] = wing_cameras();
    let stand = Assembly::collect(&state, "PortStand");
    for xy in [
        [229., 597.],
        [236., 593.],
        [250., 585.],
        [256., 582.],
        [260.5, 578.8],
        [283., 579.],
        [285., 563.],
        [285., 556.],
    ] {
        assert_eq!(stand.first(&cam, size, xy), Some("/Tube"), "{xy:?}");
    }
    for xy in [
        [225., 609.],
        [224., 619.],
        [225.3, 639.6],
        [263., 597.],
        [265., 610.],
        [305., 538.],
    ] {
        assert_eq!(stand.first(&cam, size, xy), Some("/Hardware"), "{xy:?}");
    }
    front_controls(&mut state);
    let stand = Assembly::collect(&state, "PortStand");
    for xy in [
        [242., 560.],
        [247., 565.],
        [249., 570.],
        [249., 576.],
        [247., 585.],
    ] {
        assert_eq!(
            stand.first(&Z4986_CAMERA, [788, 619], xy),
            Some("/Conduit"),
            "{xy:?}"
        );
    }
}

#[test]
fn the_reading_lamp_lead_runs_from_the_ferrule_to_the_sill() {
    let mut state = AirframeArticulation::default();
    wing_controls(&mut state, true);
    let leads = Assembly::collect(&state, "MapLight/");
    let [(_, left, l), (_, right, r)] = wing_cameras();
    assert_eq!(leads.first(&l, left, [55., 390.]), Some("Gland"));
    assert_eq!(leads.first(&l, left, [57., 410.]), Some("Cable"));
    for (pixel, name) in [
        ([108., 329.], "Gland"),
        ([113., 335.], "Cable"),
        ([116., 343.], "Cable"),
        ([116., 350.], "Cable"),
        ([113., 360.], "Cable"),
        ([110., 370.], "Cable"),
        ([109., 380.], "Cable"),
        ([108., 390.], "Cable"),
        ([108., 400.], "Return"),
        ([109., 411.], "Return"),
        ([109., 418.], "Return"),
        ([109., 422.5], "Return"),
    ] {
        assert_eq!(leads.first(&r, right, pixel), Some(name), "{pixel:?}");
    }
    front_controls(&mut state);
    let leads = Assembly::collect(&state, "MapLight/");
    for (uv, name) in [
        ([164., 414.], "Cable"),
        ([165., 421.], "Cable"),
        ([163., 435.], "Cable"),
        ([157., 453.], "Cable"),
        ([148., 474.], "Return"),
        ([134., 498.], "Return"),
        ([121., 512.], "Return"),
        ([107., 525.], "Return"),
        ([98., 531.], "Return"),
        ([89., 534.], "Tail"),
        ([78., 537.], "Tail"),
        ([69., 538.], "Loop"),
        ([58., 538.], "Clamp"),
    ] {
        assert_eq!(
            leads.first(&Z4986_CAMERA, [788, 619], uv),
            Some(name),
            "{uv:?}"
        );
    }
}

#[test]
fn the_ball_neck_and_flat_of_the_gear_lever_cross_both_sight_lines() {
    let mut state = AirframeArticulation::default();
    wing_controls(&mut state, true);
    let [_, (_, size, wing)] = wing_cameras();
    let rear = super::super::camera::LEFT_REAR;
    let gear = Assembly::collect(&state, "GearLever");
    let cap = points(&state, "/GearLever/Knob");
    let ball = cap
        .iter()
        .copied()
        .reduce(glam::DVec3::min)
        .unwrap()
        .midpoint(cap.into_iter().reduce(glam::DVec3::max).unwrap());
    for (camera, size, centre, on, off) in [
        (
            &wing,
            size,
            [111., 611.],
            [[138., 557.], [129., 575.], [124., 585.], [117., 599.]],
            [[130., 560.], [126., 570.], [136., 575.], [112., 599.]],
        ),
        (
            &rear,
            [380, 198],
            [279.2, 112.2],
            [[290., 110.], [300., 108.], [309., 106.], [325., 104.]],
            [[290., 105.], [300., 112.], [309., 102.], [325., 108.]],
        ),
    ] {
        let px = project(camera, size, ball);
        assert!(px.distance(DVec2::from(centre)) < 1.55, "ball at {px}");
        for coord in on {
            assert_eq!(gear.first(camera, size, coord), Some(""), "{coord:?}");
        }
        for coord in off {
            assert_eq!(gear.first(camera, size, coord), None, "{coord:?}");
        }
    }
}
