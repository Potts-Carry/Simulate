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

// The slot names refer to the 43-2285 hole pattern. Measurements use the
// uncropped scans. The Z-4986 scan includes the caption below the cockpit.
type Observation = (&'static str, [f64; 2]);
const LEFT: &[Observation] = &[
    ("gyro_horizon", [141., 170.]),
    ("magnetic_compass", [146., 235.]),
    ("flight_altimeter", [84., 228.]),
    ("dual_indicator_lower", [88., 273.]),
    ("flight_rate_of_climb", [199., 205.]),
    ("dual_indicator_right", [244., 211.]),
];
const RIGHT: &[Observation] = &[
    ("engine_mp_left", [362., 240.]),
    ("engine_mp_right", [408., 248.]),
    ("engine_rpm_left", [361., 284.]),
    ("engine_rpm_right", [404., 293.]),
    ("flight_altimeter", [454., 279.]),
    ("magnetic_compass", [513., 314.]),
    ("flight_airspeed", [456., 231.]),
    ("engine_coolant_left", [325., 294.]),
    ("engine_coolant_right", [323., 326.]),
];
const FRONT: &[Observation] = &[
    ("engine_mp_left", [273., 207.]),
    ("engine_mp_right", [329., 207.]),
    ("engine_rpm_left", [279., 253.]),
    ("engine_rpm_right", [333., 253.]),
    ("engine_gage_left", [286., 300.]),
    ("engine_gage_right", [339., 299.]),
    ("engine_coolant_left", [233., 270.]),
    ("engine_coolant_right", [238., 304.]),
    ("flight_altimeter", [387., 225.]),
    ("magnetic_compass", [456., 248.]),
    ("flight_rate_of_climb", [522., 225.]),
    ("turn_and_bank", [527., 270.]),
    ("aux_suction", [612., 277.]),
    ("aux_hydraulic_pressure", [544., 312.]),
    ("aux_hydraulic_system_pressure", [582., 312.]),
    ("dual_indicator_lower", [390., 273.]),
    ("flap_and_gear_position", [500., 313.]),
    ("ammeter", [575., 277.]),
    ("dual_indicator_right", [578., 235.]),
    ("fuel_front", [345., 134.]),
];

#[test]
fn gauges_project_to_their_own_openings_in_all_three_scans() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    let draws = asset.evaluate_draws(
        &sim_core::AirframeArticulation::default(),
        SlotCameraRole::PilotEye,
    );
    let [left, right] = wing_cameras();
    let front = ("Z-4986", [788, 619], super::Z4986_CAMERA);
    for ((view, size, camera), measurements, rms_limit) in
        [(left, LEFT, 3.5), (right, RIGHT, 5.5), (front, FRONT, 5.0)]
    {
        let mut sum = 0.0;
        for &(slot, observed) in measurements {
            let prefix = format!("/P38g/CockpitInterior/Instruments/{slot}/");
            let draw = draws
                .iter()
                .find(|d| {
                    let path = &asset.parts()[d.part_index].prim_path;
                    path.strip_prefix(&prefix).is_some_and(|s| !s.contains('/'))
                })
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
            let px = project(&camera, size, (lo + hi) * 0.5);
            let error = px.distance(DVec2::from(observed));
            assert!(error < 11.0, "{view} {slot} at {px}, error {error}");
            sum += error * error;
        }
        let rms = (sum / measurements.len() as f64).sqrt();
        assert!(rms < rms_limit, "{view} rms {rms}");
    }
}

// A homography of the panel alone cannot distinguish a misplaced camera
// from a misplaced board. Check the closer, curved bow in the same image.
#[test]
fn z4986_also_registers_the_windscreen_bow() {
    use sim_p38g::drawing::{WINDSCREEN_TOP_FRAME_FS_IN, fs_to_y};
    let y = fs_to_y(WINDSCREEN_TOP_FRAME_FS_IN);
    let frame = sim_p38g::p38g_mesh_prims()
        .into_iter()
        .find(|p| p.prim_path == "/P38g/Canopy/Frames")
        .unwrap();
    let mut points: Vec<_> = frame
        .vertices
        .iter()
        .map(|v| DVec3::from(v.position.map(f64::from)))
        .filter(|p| (p.y - f64::from(y - 0.015)).abs() < 0.001)
        .collect();
    points.sort_by(|a, b| a.x.total_cmp(&b.x));
    let projected: Vec<_> = points
        .into_iter()
        .map(|p| project(&super::Z4986_CAMERA, [788, 619], p))
        .collect();
    let mut sum = 0.;
    let contour = [
        [24., 340.],
        [43., 230.],
        [89., 143.],
        [140., 75.],
        [199., 33.],
        [262., 4.],
        [555., 5.],
        [653., 60.],
        [709., 123.],
        [768., 262.],
        [786., 330.],
    ];
    for landmark in contour {
        let q = DVec2::from(landmark);
        let distance = projected
            .windows(2)
            .filter_map(|pair| {
                let &[a, b] = pair else {
                    return None;
                };
                let d = b - a;
                let t = ((q - a).dot(d) / d.length_squared().max(1e-10)).clamp(0., 1.);
                Some(q.distance(a + d * t))
            })
            .fold(f64::INFINITY, f64::min);
        assert!(distance < 17., "{q} misses the frame by {distance} px");
        sum += distance * distance;
    }
    assert!((sum / contour.len() as f64).sqrt() < 10.);
}
