//! Projected centres alone cannot catch a part hidden by its neighbour.
//! Trace through one subassembly at native scan resolution.

use super::{AirframeCamera, DVec2, DVec3};
use sim_core::AirframeArticulation;
use sim_maplibre::{SlotCameraRole, UsdAircraftAsset};

pub(super) struct Assembly(Vec<(String, Vec<[DVec3; 3]>)>);

pub(super) fn scan_ray(cam: &AirframeCamera, size: [u32; 2], pixel: DVec2) -> DVec3 {
    let (right, up, front) = cam.axes();
    let centre = DVec2::from(size.map(f64::from)) * 0.5;
    let focal = centre.y / (0.5 * cam.fov_y_deg.to_radians()).tan();
    let at = pixel - centre - DVec2::from_array(cam.shift_2x_px.map(f64::from)) * 0.5;
    front + (right * at.x - up * at.y) / focal
}

pub(super) fn intersection(eye: DVec3, ray: DVec3, [a, b, c]: [DVec3; 3]) -> Option<(f64, DVec3)> {
    let u = b - a;
    let v = c - a;
    let delta = eye - a;
    let det = ray.dot(u.cross(v));
    if det.abs() < 1e-13 {
        return None;
    }
    let x = ray.dot(delta.cross(v)) / det;
    let y = ray.dot(u.cross(delta)) / det;
    let t = -delta.dot(u.cross(v)) / det;
    (x >= 0. && y >= 0. && x + y <= 1. && t > 0.).then_some((t, DVec3::new(1. - x - y, x, y)))
}

impl Assembly {
    pub(super) fn collect(state: &AirframeArticulation, group: &str) -> Self {
        let asset = UsdAircraftAsset::p38g_shared().unwrap();
        let prefix = format!("/P38g/CockpitInterior/{group}");
        let draws = asset.evaluate_draws(state, SlotCameraRole::PilotEye);
        let mut geometry = Vec::new();
        for draw in draws {
            let part = &asset.parts()[draw.part_index];
            let Some(name) = part.prim_path.strip_prefix(&prefix) else {
                continue;
            };
            let vertices: Vec<_> = part
                .vertices
                .iter()
                .map(|v| {
                    draw.part_to_aircraft
                        .transform_point3(DVec3::from(v.position.map(f64::from)))
                })
                .collect();
            let triangles = part
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| vertices[i as usize]))
                .collect();
            geometry.push((name.to_owned(), triangles));
        }
        assert!(!geometry.is_empty(), "{group}");
        Self(geometry)
    }

    pub(super) fn first(
        &self,
        cam: &AirframeCamera,
        size: [u32; 2],
        pixel: [f64; 2],
    ) -> Option<&str> {
        let ray = scan_ray(cam, size, DVec2::from(pixel));
        let eye = DVec3::from_array(cam.eye_m);
        self.0
            .iter()
            .filter_map(|(name, faces)| {
                let d = faces
                    .iter()
                    .filter_map(|&face| intersection(eye, ray, face).map(|(d, _)| d))
                    .min_by(f64::total_cmp)?;
                Some((d, name.as_str()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, name)| name)
    }
}

#[test]
fn seat_back_and_folded_web_leave_the_ring_arcs_and_cover_exposed() {
    let seat = Assembly::collect(&AirframeArticulation::default(), "BucketSeat");
    let [(_, ls, l), (_, rs, r)] = super::wing_cameras();
    for q in [
        [232., 728.],
        [243., 720.5],
        [259., 714.8],
        [268., 713.2],
        [282., 716.2],
        [453., 607.],
        [461., 586.1],
        [472., 577.5],
        [347., 744.],
        [410.5, 692.],
        [430., 735.],
        [391., 741.],
    ] {
        assert_eq!(seat.first(&l, ls, q), Some("/Hardware"), "port {q:?}");
    }
    for q in [
        [91.5, 684.],
        [102., 682.9],
        [115., 688.2],
        [124.5, 705.5],
        [118.1, 715.6],
    ] {
        assert_eq!(seat.first(&r, rs, q), Some("/Hardware"), "starboard {q:?}");
    }
    for q in [[40., 718.], [90., 714.]] {
        assert!(
            matches!(seat.first(&r, rs, q), Some("/Stitching" | "/Webbing")),
            "starboard {q:?}"
        );
    }
}

// The hanger can eclipse the inboard edge. Measure the opening
// in the pressing itself, including the small turned lip.
fn aperture(
    pedal: &Assembly,
    c: &AirframeCamera,
    size: [u32; 2],
    expected: [f64; 2],
    tolerance: f64,
) {
    let p = DVec2::from(expected);
    let radius = |dir: DVec2| {
        let blocked = |t: f64| {
            matches!(
                pedal.first(c, size, (p + dir * t).to_array()),
                Some("" | "/Edges" | "/Bead")
            )
        };
        assert!(!blocked(0.), "closed bore at {p}");
        assert!(blocked(9.), "missing rim at {p} along {dir}");
        let (mut lo, mut hi) = (0., 9.);
        for _ in 0..8 {
            let mid = (lo + hi) * 0.5;
            if blocked(mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        hi
    };
    let mut offset = DVec2::ZERO;
    for dir in [DVec2::X, DVec2::Y] {
        let (a, b) = (radius(dir), radius(-dir));
        assert!((9.3..15.8).contains(&(a + b)), "diameter {} at {p}", a + b);
        offset += dir * ((a - b) * 0.5);
    }
    assert!(
        offset.length() <= tolerance,
        "bore at {p} displaced by {offset}"
    );
}

#[test]
fn heel_bars_and_perforations_follow_the_two_photographed_strokes() {
    let [(_, ls, l), (_, rs, r)] = super::wing_cameras();
    let mut state = AirframeArticulation::default();
    super::super::wing_controls(&mut state, false);
    let starboard = Assembly::collect(&state, "RudderPedalRight");
    for q in [[208., 476.5], [242., 465.2]] {
        assert_eq!(starboard.first(&l, ls, q), Some("/Hinges"), "{q:?}");
    }
    for p in [[259.5, 400.], [260.5, 415.], [268.5, 425.], [261.5, 435.]] {
        assert_eq!(starboard.first(&l, ls, p), Some("/Links"), "{p:?}");
    }
    super::super::wing_controls(&mut state, true);
    let port = Assembly::collect(&state, "RudderPedalLeft");
    for [x, y] in [[318.5, 470.], [316.5, 480.], [315.5, 490.], [314.5, 500.]] {
        assert_eq!(port.first(&r, rs, [x, y]), Some("/Outboard"), "{x},{y}");
    }
    for q in [[325., 538.], [350., 547.5]] {
        assert_eq!(port.first(&r, rs, q), Some("/Hinges"), "{q:?}");
    }
    for q in [
        [349.35, 510.25],
        [365.94, 515.84],
        [383., 521.7],
        [352.15, 491.69],
        [368.6, 497.65],
        [386.85, 502.6],
    ] {
        aperture(&port, &r, rs, q, 1.8);
    }
    super::super::front_controls(&mut state);
    let port = Assembly::collect(&state, "RudderPedalLeft");
    let front = &super::super::Z4986_CAMERA;
    for q in [[275., 525.3], [306., 524.8]] {
        assert_eq!(port.first(front, [788, 619], q), Some("/Hinges"), "{q:?}");
    }
    for q in [
        [288.06, 488.36],
        [309.74, 487.7],
        [329.95, 486.71],
        [287.6, 466.8],
        [308., 466.],
        [328., 465.2],
    ] {
        aperture(&port, front, [788, 619], q, 2.3);
    }
}

#[test]
fn the_light_box_dimmer_and_four_handles_stand_clear_of_the_lid() {
    let mut state = AirframeArticulation::default();
    super::super::wing_controls(&mut state, false);
    let box_parts = Assembly::collect(&state, "Lighting");
    let [(_, a, l), (_, b, r)] = super::wing_cameras();
    for (uv, part) in [
        ([545., 414.], "Button"),
        ([498.5, 435.5], "Box/Dimmer"),
        ([512., 455.5], "Box/Handles"),
        ([509., 470.], "Box/Handles"),
        ([507.5, 481.5], "Box/Handles"),
        ([505., 492.5], "Box/Handles"),
        ([530., 497.5], "Box/Fittings"),
    ] {
        assert_eq!(box_parts.first(&l, a, uv), Some(part), "{uv:?}");
    }
    assert_eq!(box_parts.first(&r, b, [456., 655.]), Some("Box/Dimmer"));
    assert_eq!(box_parts.first(&r, b, [492., 668.]), Some("Button"));
}

#[test]
fn the_receiver_plug_and_loop_are_clear_of_the_radio_and_seat() {
    let mut state = AirframeArticulation::default();
    super::super::wing_controls(&mut state, false);
    let interior = Assembly::collect(&state, "");
    let [(_, size, l), _] = super::wing_cameras();
    for (at, part) in [
        ([491., 523.], "Knobs"),
        ([494., 542.5], "Knobs"),
        ([476.5, 533.5], "Knobs"),
        ([455., 522.], "Bezels"),
        ([467., 519.], "Cord"),
        ([477.5, 504.], "Cord"),
        ([478., 492.], "Cord"),
        ([476., 475.], "Cord"),
    ] {
        let key = format!("RangeReceiver/{part}");
        assert_eq!(interior.first(&l, size, at), Some(key.as_str()), "{at:?}");
    }
}

#[test]
fn radio_keys_and_selector_clear_their_apertures() {
    let mut state = AirframeArticulation::default();
    super::super::wing_controls(&mut state, false);
    let radio = Assembly::collect(&state, "Radio");
    let [(_, size, l), _] = super::wing_cameras();
    for p in [
        [450.3, 365.7],
        [458.8, 368.3],
        [466.9, 373.4],
        [475.4, 379.],
        [484., 384.3],
    ] {
        assert_eq!(radio.first(&l, size, p), Some("Keys"), "{p:?}");
    }
    for p in [[511., 381.], [506., 389.]] {
        assert_eq!(radio.first(&l, size, p), Some("Grip"), "{p:?}");
    }
    for p in [[493., 496.], [510., 513.], [536., 530.]] {
        assert_eq!(radio.first(&l, size, p), Some("Lead"), "{p:?}");
    }
}

#[test]
fn flap_cheek_and_hard_line_land_on_the_starboard_liner() {
    let mut state = AirframeArticulation::default();
    super::super::wing_controls(&mut state, false);
    let interior = Assembly::collect(&state, "");
    let [(_, size, l), _] = super::wing_cameras();
    for (at, part) in [
        ([369., 394.], "FlapGate/Cover"),
        ([390., 407.], "FlapGate/Cover"),
        ([408.5, 422.3], "FlapGate/Cover"),
        ([380., 365.], "FlapGate/Cover"),
        ([388., 390.], "FlapGate/Detents"),
        ([366., 455.], "RightLiner/Rivets"),
        ([388., 419.], "RightLiner/Rivets"),
        ([446., 465.], "RightLiner/Rivets"),
        ([374., 479.7], "RightLiner/Straps"),
        ([382., 490.], "RightLiner/Line"),
        ([395., 505.], "RightLiner/Line"),
        ([409., 511.], "RightLiner/Line"),
        ([415., 515.], "RightLiner/Straps"),
        ([425., 525.], "RightLiner/Line"),
    ] {
        assert_eq!(interior.first(&l, size, at), Some(part), "{at:?}");
    }
}

#[test]
fn the_footwell_rivets_and_tube_fall_on_both_inner_cheeks() {
    let [(_, ls, l), (_, rs, r)] = super::wing_cameras();
    let liner = Assembly::collect(&AirframeArticulation::default(), "FootwellLiners");
    for q in [
        [288.5, 467.5],
        [289.5, 453.5],
        [289.5, 438.5],
        [289.5, 431.5],
        [291.5, 408.5],
    ] {
        assert_eq!(liner.first(&l, ls, q), Some("/Rivets"), "{q:?}");
    }
    for q in [
        [294.5, 538.5],
        [293.5, 524.5],
        [293.5, 508.5],
        [293.5, 500.5],
        [293.5, 493.5],
        [292.5, 477.5],
        [292.5, 464.5],
    ] {
        assert_eq!(liner.first(&r, rs, q), Some("/Rivets"), "{q:?}");
    }
    for q in [[270., 411.], [281., 420.], [301., 431.], [307., 435.]] {
        assert_eq!(liner.first(&l, ls, q), Some("/Line"), "{q:?}");
    }
    for q in [[294., 415.5], [288., 425.]] {
        assert_eq!(liner.first(&l, ls, q), Some("/Clips"), "{q:?}");
    }
}

#[test]
fn both_wings_look_through_the_web_and_past_the_lower_cover() {
    let mut state = AirframeArticulation::default();
    for (i, (_, size, cam)) in super::wing_cameras().into_iter().enumerate() {
        super::super::wing_controls(&mut state, i == 1);
        let interior = Assembly::collect(&state, "");
        let rays = if i == 0 {
            [
                ([162.31, 453.98], "Footways"),
                ([166., 454.], "Pedestal/Web"),
                ([173., 443.], "Pedestal/Web"),
                ([189., 455.], "RudderPedalRight/Edges"),
                ([199., 431.], "SwitchBoxes/Plated"),
                ([215., 455.], "RudderPedalRight"),
            ]
        } else {
            [
                ([438.82, 529.56], "Footways"),
                ([435., 529.], "Pedestal/Web"),
                ([437., 525.6], "Pedestal/Web"),
                ([461., 531.], "SwitchBoxes/Plated"),
                ([465., 569.], "Pedestal/Studs"),
                ([475., 563.], "Pedestal/Studs"),
            ]
        };
        for (at, part) in rays {
            assert_eq!(interior.first(&cam, size, at), Some(part), "{i} at {at:?}");
        }
    }
}
