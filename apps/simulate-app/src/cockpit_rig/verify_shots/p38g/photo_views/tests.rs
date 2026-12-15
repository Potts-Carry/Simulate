//! Pixel observations on Lockheed's 061019-F-1234P-004 and -003 wing
//! photographs in their uncropped 600×786 and 580×758 scans. Compare
//! articulated meshes in the same cameras used for the GPU captures.

use super::{AirframeCamera, wing_cameras};
use glam::{DVec2, DVec3};
use sim_maplibre::{SlotCameraRole, UsdAircraftAsset};

fn project(cam: &AirframeCamera, size: [u32; 2], point: DVec3) -> DVec2 {
    let (right, up, front) = cam.axes();
    let rel = point - DVec3::from_array(cam.eye_m);
    let half = DVec2::from(size.map(f64::from)) * 0.5;
    let focal = half.y / (0.5 * cam.fov_y_deg.to_radians()).tan();
    assert!(rel.dot(front) > 0.0);
    half + DVec2::new(right.dot(rel), -up.dot(rel)) * focal / rel.dot(front)
}

#[test]
fn both_wing_views_register_the_controls_in_the_same_pose() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    let mut state = sim_core::AirframeArticulation::default();
    state.cockpit.prop_norm = [0.0; 2];
    state.cockpit.mixture_norm = [0.0; 2];
    let draws = asset.evaluate_draws(&state, SlotCameraRole::PilotEye);
    let centre = |suffix: &str| {
        let draw = draws
            .iter()
            .find(|d| asset.parts()[d.part_index].prim_path.ends_with(suffix))
            .unwrap();
        let part = &asset.parts()[draw.part_index];
        let (lo, hi) = part
            .vertices
            .iter()
            .map(|v| {
                draw.part_to_aircraft
                    .transform_point3(DVec3::from(v.position.map(f64::from)))
            })
            .fold(
                (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
                |(l, h), p| (l.min(p), h.max(p)),
            );
        (lo + hi) * 0.5
    };
    let hub = DVec3::from(
        sim_p38g::p38g_cockpit_contract()
            .control_wheel_hub_m
            .map(f64::from),
    );
    let targets = [
        (hub - DVec3::Y * 0.027, [[223., 302.], [337., 367.]], 10.),
        (
            centre("/throttle_left/Knob"),
            [[81., 514.], [102., 437.]],
            18.,
        ),
        (
            centre("/throttle_right/Knob"),
            [[121., 496.], [134., 444.]],
            18.,
        ),
    ];
    for (i, (side, size, cam)) in wing_cameras().into_iter().enumerate() {
        for (point, seen, limit) in targets {
            let px = project(&cam, size, point);
            assert!(
                px.distance(DVec2::from(seen[i])) < limit,
                "{side} {point} at {px}"
            );
        }
        if side == "right" {
            let px = project(&cam, size, centre("/ElevatorTabWheel/Hub"));
            assert!(
                px.distance(DVec2::new(235., 495.)) < 15.0,
                "trim wheel at {px}"
            );
        }
    }
}
