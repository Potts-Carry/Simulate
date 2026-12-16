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
    half + DVec2::from_array(cam.shift_2x_px.map(f64::from)) * 0.5
        + DVec2::new(right.dot(rel), -up.dot(rel)) * focal / rel.dot(front)
}

#[test]
fn both_wing_views_register_the_same_engine_settings() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    let mut state = sim_core::AirframeArticulation::default();
    super::wing_controls(&mut state, false);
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
    let targets = [
        (
            centre("/propeller_left/Knob"),
            [[16., 532.], [82., 425.]],
            0.8,
        ),
        (
            centre("/propeller_right/Knob"),
            [[42., 524.], [92., 428.]],
            3.5,
        ),
        (
            centre("/throttle_left/Knob"),
            [[82.5, 513.], [103., 435.5]],
            3.0,
        ),
        (
            centre("/throttle_right/Knob"),
            [[121., 495.5], [135., 444.]],
            1.2,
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
            for (path, uv) in [
                ("/mixture_left/Knob", [203., 354.]),
                ("/mixture_right/Knob", [221., 360.]),
                // Black grip between the rim and the bright end cap.
                ("/ElevatorTabWheel/Handle", [257., 510.]),
            ] {
                let px = project(&cam, size, centre(path));
                assert!(px.distance(DVec2::from(uv)) < 3.2, "{path} at {px}");
            }
            let px = project(&cam, size, centre("/ElevatorTabWheel/Hub"));
            assert!(
                px.distance(DVec2::new(235., 495.)) < 3.0,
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
    ("directional_gyro", [146., 235.]),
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
    ("directional_gyro", [513., 314.]),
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
    ("directional_gyro", [456., 248.]),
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
fn stationary_exposures_preserve_the_surveyed_plane_on_every_face() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    for view in ["left", "right", "front"] {
        let mut state = sim_core::AirframeArticulation {
            engine_vibration_rad: [0.0011, -0.0012, 0.0001],
            ..Default::default()
        };
        super::wing_controls(&mut state, view == "right");
        if view == "front" {
            super::front_controls(&mut state);
        }
        let mut count = 0usize;
        for draw in asset.evaluate_draws(&state, SlotCameraRole::PilotEye) {
            let part = &asset.parts()[draw.part_index];
            let face = part
                .prim_path
                .strip_prefix("/P38g/CockpitInterior/Instruments/")
                .is_some_and(|s| s.matches('/').count() == 1);
            if face || part.prim_path.ends_with("/InstrumentPanel/Board") {
                assert!(
                    draw.part_to_aircraft
                        .abs_diff_eq(part.rest_to_aircraft, 1e-9),
                    "{view} displaced {}",
                    part.prim_path
                );
                count = count.wrapping_add(1);
            }
        }
        assert_eq!(count, 28);
    }
}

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
        [(left, LEFT, 1.5), (right, RIGHT, 2.4), (front, FRONT, 2.4)]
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
            assert!(error < 4.8, "{view} {slot} at {px}, error {error}");
            sum += error * error;
        }
        let rms = (sum / measurements.len() as f64).sqrt();
        assert!(rms < rms_limit, "{view} rms {rms}");
    }
}

// The forward and aft edges have different silhouettes in oblique views.
// Reserve every second native measurement on all three scans.
mod quadrant;
mod registration;
mod switchbox;
mod visibility;

fn signed_gap(rim: &[DVec2], q: DVec2) -> Option<f64> {
    rim.windows(2)
        .filter_map(|pair| {
            let &[a, b] = pair else {
                return None;
            };
            let d = b - a;
            let t = ((q - a).dot(d) / d.length_squared().max(1e-10)).clamp(0., 1.);
            let delta = q - a - d * t;
            Some(delta.length().copysign(delta.perp_dot(d)))
        })
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
}

// Compare the centre of each swept section with the observed arc, so
// increasing the tube radius cannot mask a misplaced or misshapen wheel.
#[test]
fn both_wing_views_and_the_aft_column_setting_follow_the_observed_rim() {
    let asset = UsdAircraftAsset::p38g_shared().unwrap();
    let raw = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vehicles/p38g/design/cockpit_survey.json"
    ));
    let source: serde_json::Value = serde_json::from_str(raw).unwrap();
    let [left, right] = wing_cameras();
    let front = ("front", [788, 619], super::Z4986_CAMERA);
    let mut state = sim_core::AirframeArticulation::default();
    for (view, size, cam) in [left, right, front] {
        super::wing_controls(&mut state, view == "right");
        if view == "front" {
            super::front_controls(&mut state);
        }
        let draws = asset.evaluate_draws(&state, SlotCameraRole::PilotEye);
        let (part, matrix) = draws
            .iter()
            .find_map(|d| {
                let p = asset.parts().get(d.part_index)?;
                p.prim_path
                    .ends_with("/ControlWheel")
                    .then_some((p, d.part_to_aircraft))
            })
            .unwrap();
        let position = |v: [f32; 3]| DVec3::from(v.map(f64::from));
        let mut sections = Vec::new();
        let first = part.vertices[0].position;
        let seam = part
            .vertices
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, v)| v.position == first)
            .unwrap()
            .0;
        assert!(seam >= 12 && seam.is_multiple_of(2));
        let mut previous: Option<DVec3> = None;
        for r in part.vertices.chunks_exact(seam + 1) {
            if r[0].position != r[seam].position {
                break;
            }
            let mid = (position(r[0].position) + position(r[seam / 2].position)) * 0.5;
            // Endcaps also have closed sections. Don't connect the
            // two grips across the open top of the rim.
            if previous.is_some_and(|p| p.distance(mid) > 0.012) {
                break;
            }
            previous = Some(mid);
            sections.push(project(&cam, size, matrix.transform_point3(mid)));
        }
        assert!(sections.len() > 90);
        let samples: Vec<[f64; 2]> =
            serde_json::from_value(source[view]["wheel_rim"].clone()).unwrap();
        let mut sum = 0.;
        for q in &samples {
            let distance = signed_gap(&sections, DVec2::from_array(*q)).unwrap();
            assert!(distance.abs() < 5.0, "{view} {q:?} misses by {distance}");
            sum += distance * distance;
        }
        let rms = (sum / samples.len() as f64).sqrt();
        assert!(rms < 1.3, "{view} rim RMS {rms}");
        if view != "front" {
            let axle = part.control_joints[1];
            let hub = matrix.transform_point3(axle.origin);
            let aft = -matrix.transform_vector3(axle.axis);
            let boss = fittings::points(&state, "/ControlWheel/Boss");
            check_hub_stripe(&cam, size, &boss, hub, aft, view == "left");
        }
    }
}

fn check_hub_stripe(
    cam: &AirframeCamera,
    size: [u32; 2],
    boss: &[DVec3],
    hub: DVec3,
    aft: DVec3,
    left: bool,
) {
    let stripe: Vec<_> = boss
        .iter()
        .copied()
        .filter(|p| (*p - hub).dot(aft) > 0.0392)
        .map(|p| project(cam, size, p))
        .collect();
    assert!(stripe.len() > 20);
    let (lo, hi) = stripe.iter().fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(lo, hi), &q| (lo.min(q), hi.max(q)),
    );
    let seen = if left {
        DVec2::new(233., 307.)
    } else {
        DVec2::new(329., 371.2)
    };
    assert!(((lo + hi) * 0.5).distance(seen) < 2.2, "{lo} {hi}");
    assert!((14.0..19.0).contains(&(hi.x - lo.x)), "{lo} {hi}");
}

// The two wing exposures have different column pitch. Track the
// same dome tips through both draw transforms, including the
// staggered centre head. The port wall is hidden from the right.
#[test]
fn the_upright_has_one_rivet_pattern_across_both_wing_poses() {
    let mut state = sim_core::AirframeArticulation::default();
    state.cockpit.pitch_norm = -0.84;
    let path = "/ControlColumn/Ferrules";
    let rest = fittings::points(&state, path);
    let peak = |x: f64, y: f64, z: f64| {
        let aim = DVec3::new(x, y, z) * 0.001;
        let dir = if x < 235. {
            -DVec3::X
        } else {
            DVec3::new(0., -1., 0.149)
        };
        let (i, p) = rest
            .iter()
            .enumerate()
            .filter(|(_, p)| p.distance(aim) < 0.006)
            .max_by(|(_, a), (_, b)| a.dot(dir).total_cmp(&b.dot(dir)))
            .unwrap();
        assert!(p.distance(aim) < 0.001);
        i
    };
    let tips = [
        (peak(251., 498., 207.), [345.6, 366.7]),
        (peak(276., 498., 207.), [358., 362.55]),
        (peak(264., 493., 170.), [352.45, 386.25]),
        (peak(251., 487., 132.), [345.8, 407.4]),
        (peak(276., 487., 132.), [357.6, 403.7]),
        (peak(232., 536., 202.), [323.65, 362.1]),
        (peak(232., 517., 205.), [329.6, 366.1]),
        (peak(232., 533., 164.), [322.55, 382.]),
        (peak(232., 508., 167.), [330.8, 386.8]),
        (peak(232., 524., 126.), [323.6, 402.1]),
        (peak(232., 505., 129.), [329.55, 406.3]),
    ];
    let right = [[534.6, 534.9], [554., 541.3], [540.4, 563.5], [528.6, 584.]];
    for (name, size, cam) in wing_cameras() {
        super::wing_controls(&mut state, name == "right");
        let metal = fittings::points(&state, path);
        for (k, (index, left)) in tips.iter().enumerate() {
            let seen = if name == "left" {
                left
            } else if let Some(r) = right.get(k) {
                r
            } else {
                break;
            };
            let projected = project(&cam, size, metal[*index]);
            assert!(
                projected.distance(DVec2::from(*seen)) < 1.35,
                "{name} {k} {projected}"
            );
        }
    }
}

#[test]
fn the_boss_below_the_trim_scale_and_the_cover_screws_move_together() {
    let mut state = sim_core::AirframeArticulation::default();
    state.cockpit.pitch_norm = -0.84;
    let path = "/ControlColumn/Ferrules";
    let raw = fittings::points(&state, path);
    let landmarks = [
        ([0.236, 0.5157, 0.2867], [[336.3, 322.1], [532.35, 475.15]]),
        ([0.2079, 0.5071, 0.3162], [[326.2, 312.4], [509.8, 453.6]]),
        ([0.1475, 0.5146, 0.373], [[293., 286.], [469.5, 401.7]]),
    ];
    for (side, (name, size, camera)) in wing_cameras().into_iter().enumerate() {
        super::wing_controls(&mut state, side == 1);
        let points = fittings::points(&state, path);
        for (tip, obs) in landmarks {
            let origin = DVec3::from(tip);
            let cluster = raw
                .iter()
                .zip(&points)
                .filter(|(p, _)| p.distance(origin) < 0.0047);
            let (mut n, mut sum) = (0_usize, DVec3::ZERO);
            for (_, p) in cluster {
                n += 1;
                sum += *p;
            }
            assert!(n > 12);
            let q = project(&camera, size, sum / n as f64);
            assert!(q.distance(DVec2::from(obs[side])) < 2.35, "{name} {q}");
        }
    }
}

mod fittings;
mod hands;

mod instruments;
