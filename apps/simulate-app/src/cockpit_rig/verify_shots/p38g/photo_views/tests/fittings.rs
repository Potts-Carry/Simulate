//! Landmarks independent of the camera solution. Work on the exported
//! surfaces so a displaced subassembly cannot pass on its design origin.

use super::super::Z4986_CAMERA;
use super::{DVec2, DVec3, project, wing_cameras};
use sim_p38g::{P38MeshPrim, p38g_mesh_prims};

fn midpoint(parts: &[P38MeshPrim], suffix: &str, select: impl Fn(DVec3) -> bool) -> DVec3 {
    let part = parts
        .iter()
        .find(|p| p.prim_path.ends_with(suffix))
        .unwrap();
    let positions = part.vertices.iter().map(|v| {
        part.rest_to_aircraft
            .transform_point3(DVec3::from(v.position.map(f64::from)))
    });
    let (min, max) = positions.filter(|&v| select(v)).fold(
        (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
        |(lo, hi), v| (lo.min(v), hi.max(v)),
    );
    let c = min.midpoint(max);
    assert!(c.is_finite(), "empty region on {suffix}");
    c
}

fn front(p: DVec3, uv: [f64; 2], limit: f64) {
    let result = project(&Z4986_CAMERA, [788, 619], p);
    assert!(
        result.distance(DVec2::from(uv)) <= limit,
        "Z-4986 at {p} gave {result}, measured {uv:?}"
    );
}

fn wings(p: DVec3, seen: [[f64; 2]; 2], limit: f64) {
    for ((name, size, camera), uv) in wing_cameras().into_iter().zip(seen) {
        let result = project(&camera, size, p);
        assert!(
            result.distance(DVec2::from(uv)) <= limit,
            "{name} at {p} gave {result}, measured {uv:?}"
        );
    }
}

#[test]
fn both_electrical_meters_ears_and_lower_box_register_in_place() {
    let parts = p38g_mesh_prims();
    for (i, (dial, ear, pins)) in [
        ([580., 361.], [394.5, 305.], [[110.5, 432.5], [356., 463.]]),
        ([626., 359.], [439.5, 305.], [[134., 425.], [379.5, 467.5]]),
    ]
    .into_iter()
    .enumerate()
    {
        let crystal = midpoint(&parts, "/SwitchBoxes/CoverGlass", |v| {
            (v.x > 0.297) == (i == 1)
        });
        let stud = midpoint(&parts, "/PanelMount/Studs", |v| {
            v.z > 0.23 && (v.x > 0.) == (i == 1)
        });
        let pin = midpoint(&parts, "/SwitchBoxes/Plated", |v| {
            v.y < 0.636 && v.z > 0.1 && (v.x > -0.0855) == (i == 1)
        });
        front(crystal, dial, 1.8);
        front(stud, ear, 2.3);
        wings(pin, pins, 3.6);
    }
    let cover = midpoint(&parts, "/SwitchBoxes/Plated", |v| {
        v.z < 0.065 && v.x > 0.036 && v.x < 0.126 && v.y < 0.661
    });
    wings(cover, [[209., 434.], [464.8, 533.1]], 1.35);
    let title = midpoint(&parts, "/Placards/MainSwitchBox", |_| true);
    front(title, [496., 386.], 1.8);
    let [(_, size, cam), _] = wing_cameras();
    let location = project(&cam, size, title);
    assert!(
        location.distance(DVec2::new(213.6, 350.8)) < 4.9,
        "{location}"
    );
}

pub(super) fn points(state: &sim_core::AirframeArticulation, suffix: &str) -> Vec<DVec3> {
    let asset = sim_maplibre::UsdAircraftAsset::p38g_shared().unwrap();
    let draws = asset.evaluate_draws(state, sim_maplibre::SlotCameraRole::PilotEye);
    let draw = draws
        .iter()
        .find(|d| asset.parts()[d.part_index].prim_path.ends_with(suffix))
        .unwrap();
    asset.parts()[draw.part_index]
        .vertices
        .iter()
        .map(|v| {
            draw.part_to_aircraft
                .transform_point3(DVec3::from(v.position.map(f64::from)))
        })
        .collect()
}

// A world-aligned bounding box changes centre when its contents
// pitch. The same vertices must carry each landmark in every pose.
fn centre(vertices: impl Iterator<Item = DVec3>) -> DVec3 {
    let (sum, count) = vertices.fold((DVec3::ZERO, 0_usize), |(sum, count), p| {
        (sum + p, count + 1)
    });
    assert!(count > 0);
    sum / count as f64
}

fn trim_marks(state: &sim_core::AirframeArticulation) -> [DVec3; 4] {
    let knob = points(state, "/AileronTab");
    let hub = centre(knob.iter().copied());
    let dial = points(state, "/AileronTab/Studs");
    let upper = centre(dial.iter().copied().filter(|v| v.z > hub.z + 0.029));
    let starboard = centre(dial.iter().copied().filter(|v| v.x > hub.x + 0.034));
    let needle = points(state, "/AileronTab/Pointer");
    let arrow = needle
        .iter()
        .max_by(|a, b| a.distance(hub).total_cmp(&b.distance(hub)))
        .unwrap();
    [hub, upper, starboard, *arrow]
}

#[test]
fn trim_follows_the_column_but_rotates_inside_its_own_cover() {
    let mut state = sim_core::AirframeArticulation::default();
    for (i, (name, size, camera)) in wing_cameras().into_iter().enumerate() {
        super::super::wing_controls(&mut state, i == 1);
        let marks = trim_marks(&state);
        for (k, obs) in [
            [[342.5, 284.3], [540.1, 431.3]],
            [[334.5, 259.6], [530.7, 398.1]],
            [[365.8, 285.6], [571.2, 450.7]],
            [[342.7, 259.5], [541.8, 403.]],
        ]
        .into_iter()
        .enumerate()
        {
            let px = project(&camera, size, marks[k]);
            assert!(
                px.distance(obs[i].into()) < if k == 0 { 3.35 } else { 2.25 },
                "{name} trim mark {k}: {px} vs {:?}",
                obs[i]
            );
        }
    }
    let forward = trim_marks(&state);
    super::super::front_controls(&mut state);
    let aft = trim_marks(&state);
    assert!(aft[0].y < forward[0].y - 0.24);
    for k in [1, 2, 3] {
        let distance = aft[k].distance(aft[0]);
        assert!((distance - forward[k].distance(forward[0])).abs() < 1e-5);
    }
    for value in [-1., 1.] {
        state.cockpit.trim_norm = [value, 0., 0.];
        let rotated = trim_marks(&state);
        assert!(rotated[3].distance(aft[3]) > 0.038);
        assert!(rotated[1].distance(aft[1]) < 1e-6);
        assert!(rotated[2].distance(aft[2]) < 1e-6);
        assert!(rotated[0].distance(aft[0]) < 0.0015);
    }
}

#[test]
fn the_mouth_branch_and_ferrule_fit_the_exposed_duct_in_z4986() {
    let parts = p38g_mesh_prims();
    let landmark = |select: fn(DVec3) -> bool| midpoint(&parts, "/Demister/Rims", select);
    front(landmark(|p| p.x < 0.100), [469., 86.], 1.8);
    front(landmark(|p| p.x > 0.221 && p.x < 0.280), [604., 187.], 2.0);
    front(landmark(|p| p.z > 0.384 && p.z < 0.420), [639., 254.], 1.8);
}

pub(super) fn limits(state: &sim_core::AirframeArticulation, suffix: &str) -> DVec3 {
    let mesh = points(state, suffix);
    let (low, high) = mesh.into_iter().fold(
        (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
        |(low, high), p| (low.min(p), high.max(p)),
    );
    (low + high) * 0.5
}

#[test]
fn selector_matches_both_exposures_and_travels_aft_along_its_gate() {
    let mut state = sim_core::AirframeArticulation::default();
    super::super::wing_controls(&mut state, false);
    let [(_, size, cam), _] = wing_cameras();
    let photo = limits(&state, "/FlapLever/Knob");
    let left = project(&cam, size, photo);
    assert!(left.distance(DVec2::new(385., 256.)) < 1.0, "{left}");
    super::super::front_controls(&mut state);
    let knob = limits(&state, "/FlapLever/Knob");
    front(knob, [677., 343.], 1.0);
    assert!(knob.distance(photo) < 0.00001);
    use sim_core::FlapSelector::{Closed, Down, Maneuver, Up};
    let [up, hold, mid, down] = [Up, Closed, Maneuver, Down].map(|command| {
        state.cockpit.flap_selector = command;
        limits(&state, "/FlapLever/Knob")
    });
    assert!(up.y > hold.y && hold.y > mid.y && mid.y > down.y);
    assert!(hold.distance(knob) < 0.00001);
}

#[test]
fn the_screened_lamp_moves_forward_behind_the_crossarm() {
    let mut state = sim_core::AirframeArticulation::default();
    super::super::wing_controls(&mut state, false);
    let path = "/ControlColumn/RightLamp/Rim";
    let lamp = limits(&state, path);
    let [(_, _, cam), _] = wing_cameras();
    let eye = DVec3::from_array(cam.eye_m);
    assert!(occluded_by_arm(&state, eye, lamp));
    super::super::front_controls(&mut state);
    let aft = limits(&state, path);
    assert!(!occluded_by_arm(
        &state,
        DVec3::from_array(Z4986_CAMERA.eye_m),
        aft
    ));
    front(aft, [661., 453.], 1.4);
    assert!(lamp.y > aft.y + 0.25);
}

fn occluded_by_arm(state: &sim_core::AirframeArticulation, eye: DVec3, lamp: DVec3) -> bool {
    let asset = sim_maplibre::UsdAircraftAsset::p38g_shared().unwrap();
    let suffix = "/ControlColumn/Arm";
    let arm = asset
        .parts()
        .iter()
        .find(|part| part.prim_path.ends_with(suffix))
        .unwrap();
    let vertices = points(state, suffix);
    let ray = lamp - eye;
    arm.indices.as_chunks::<3>().0.iter().any(|face| {
        let [a, b, c] = face.map(|i| vertices[i as usize]);
        let u = b - a;
        let v = c - a;
        let delta = eye - a;
        let determinant = ray.dot(u.cross(v));
        if determinant.abs() < 1e-13 {
            return false;
        }
        let x = ray.dot(delta.cross(v)) / determinant;
        let y = ray.dot(u.cross(delta)) / determinant;
        let t = -delta.dot(u.cross(v)) / determinant;
        x >= 0. && y >= 0. && x + y <= 1. && (0.0..1.0).contains(&t)
    })
}

#[test]
fn opposing_wing_views_register_nine_hood_snaps() {
    let parts = p38g_mesh_prims();
    type Stud = ([f64; 3], [f64; 2]);
    let observations: [&[Stud]; 2] = [
        &[
            ([195., 494., 605.], [346., 140.]),
            ([281., 456., 527.], [405., 193.]),
            ([356., 415., 444.], [454., 247.]),
            ([387., 357., 355.], [485., 312.]),
        ],
        &[
            ([-172., 474., 616.], [240., 194.]),
            ([-267., 447., 530.], [179., 249.]),
            ([-350., 411., 443.], [126., 303.]),
            ([-393., 533., 327.], [167., 333.]),
            ([-398., 708., 322.], [229., 293.]),
        ],
    ];
    for ((name, size, camera), marks) in wing_cameras().into_iter().zip(observations) {
        for &(xyz_mm, seen) in marks {
            let p = midpoint(&parts, "/InstrumentHood/SnapHeads", |v| {
                v.distance(DVec3::from(xyz_mm) * 0.001) < 0.014
            });
            let px = project(&camera, size, p);
            assert!(
                px.distance(seen.into()) < 1.1,
                "{name} fastener {seen:?} at {px}"
            );
        }
    }
}

#[test]
fn right_bow_heat_slot_and_swinging_stay_register_with_the_hatch_open() {
    let parts = p38g_mesh_prims();
    let on = midpoint(&parts, "/Canopy/HeaterLegend", |_| true);
    let upper = midpoint(&parts, "/Placards/CockpitHeat", |_| true);
    let lower = midpoint(&parts, "/Placards/CockpitHeatLower", |_| true);
    let knob = upper.midpoint(lower);
    wings(on, [[485., 157.], [561., 302.]], 3.);
    wings(knob, [[499., 211.], [558., 379.]], 3.6);
    front(knob, [744., 355.], 2.);
    let mut state = sim_core::AirframeArticulation::default();
    let sleeve = |state: &sim_core::AirframeArticulation| points(state, "/OpenBrace/Sleeve");
    let stowed = sleeve(&state);
    state.cockpit.canopy.hatch = 1.;
    let clear = sleeve(&state);
    assert!(centre(stowed.into_iter()).x < 0.278);
    let crest = centre(clear.iter().copied().filter(|p| p.z > 0.788));
    // The end of the curved sleeve leaves the field in Z-4986.
    front(crest, [759., 125.], 6.);
    wings(crest, [[500., 25.], [574., 129.]], 6.);
    assert!(
        clear
            .iter()
            .any(|p| project(&Z4986_CAMERA, [788, 619], *p).x > 788.)
    );
}

#[test]
fn the_reading_lamp_swings_with_its_lead_inboard_in_z4986() {
    let mut state = sim_core::AirframeArticulation::default();
    let ends = |state: &sim_core::AirframeArticulation| {
        ["/MapLight/Lens", "/MapLight/Gland"].map(|name| centre(points(state, name).into_iter()))
    };
    super::super::wing_controls(&mut state, false);
    let [glass, cord] = ends(&state);
    wings(glass, [[69., 311.], [94., 264.]], 3.5);
    wings(cord, [[57., 389.], [106., 329.]], 4.);
    super::super::front_controls(&mut state);
    let [glass, cord] = ends(&state);
    front(glass, [82., 369.], 3.);
    front(cord, [162., 405.], 3.);
}

#[test]
fn independent_lever_arcs_register_against_z4986() {
    let mut state = sim_core::AirframeArticulation::default();
    super::super::wing_controls(&mut state, false);
    super::super::front_controls(&mut state);
    for (path, uv, limit) in [
        ("/propeller_left/Knob", [135., 430.], 0.8),
        ("/propeller_right/Knob", [157., 428.], 2.3),
        ("/throttle_left/Knob", [162., 562.], 2.9),
        ("/throttle_right/Knob", [202., 562.], 1.8),
        ("/mixture_left/Knob", [174., 322.], 3.),
        ("/mixture_right/Knob", [195., 342.], 4.),
        ("/ElevatorTabWheel/Handle", [247., 549.], 4.),
    ] {
        front(limits(&state, path), uv, limit);
    }
}

#[test]
fn trim_crank_cap_and_serrated_edge_have_their_own_landmarks() {
    let mut state = sim_core::AirframeArticulation::default();
    super::super::wing_controls(&mut state, true);
    let rim = points(&state, "/ElevatorTabWheel");
    let cap = centre(rim.iter().copied().filter(|p| p.x > -0.249));
    let (_, size, cam) = wing_cameras()
        .into_iter()
        .find(|(n, _, _)| *n == "right")
        .unwrap();
    let uv = project(&cam, size, cap);
    assert!(
        uv.distance(DVec2::new(262.5, 512.5)) < 2.,
        "crank cap at {uv}"
    );
    super::super::front_controls(&mut state);
    // Pair both ends of each crest. The centre of the serrations
    // remains distinguishable even where the side faces are dark.
    let wheel = points(&state, "/ElevatorTabWheel");
    let ends = |x: f64| {
        wheel
            .iter()
            .copied()
            .filter(move |p| (p.x - x).abs() < 1.0e-6)
    };
    let near = ends(-0.2886)
        .zip(ends(-0.2814))
        .map(|(a, b)| {
            assert!((a.y - b.y).hypot(a.z - b.z) < 1.0e-6);
            project(&Z4986_CAMERA, [788, 619], a.midpoint(b))
        })
        .collect::<Vec<_>>();
    for pixel in [
        [226., 489.],
        [223., 503.],
        [222., 524.],
        [223., 548.],
        [225., 556.],
    ] {
        let delta = near
            .iter()
            .map(|q| q.distance(DVec2::from(pixel)))
            .fold(f64::INFINITY, f64::min);
        assert!(delta < 2., "rim edge {pixel:?} off by {delta} px");
    }
}

#[test]
fn the_crank_primer_and_oxygen_panel_share_one_pedestal_in_both_exposures() {
    let parts = p38g_mesh_prims();
    for (part, left, right, tolerance) in [
        ("FlowGlass", [149.8, 519.3], [369.4, 568.], 1.4),
        ("PressureLamp", [166.7, 546.], [365.5, 600.], 1.2),
        ("oxygen_regulator/print", [192.3, 503.], [416., 584.5], 1.1),
        ("Diluter", [224.5, 507.8], [434.5, 610.5], 1.4),
        ("Bypass", [190.7, 480.], [438., 567.8], 1.45),
    ] {
        let p = midpoint(&parts, &format!("/Pedestal/{part}"), |_| true);
        wings(p, [left, right], tolerance);
    }
    let dot = |upper| midpoint(&parts, "/Pedestal/OxygenDot", |p| (p.y > 0.599) == upper);
    wings(dot(false), [[205.8, 514.45], [412.5, 600.6]], 1.1);
    wings(dot(true), [[197.8, 489.4], [435., 579.8]], 1.35);
    // The crown is convex. Its box centre is below the visible screw.
    let hub = DVec3::new(0.059, 0.486, -0.101);
    let screw = midpoint(&parts, "/Pedestal/Hardware", |v| v.distance(hub) < 0.007);
    wings(screw, [[242.3, 552.35], [402.2, 653.3]], 0.75);
    let tip = |sign: f64| {
        midpoint(&parts, "/Pedestal/primer_handle/print", |v| {
            sign * (v.y - 0.486) > 0.024
        })
    };
    wings(tip(1.), [[234.7, 542.1], [410.6, 642.3]], 1.15);
    wings(tip(-1.), [[248.3, 564.1], [395., 667.1]], 1.7);
    let crank = midpoint(&parts, "/RudderTab/Handle", |_| true);
    wings(crank, [[265., 608.5], [339.9, 697.2]], 1.4);
}

#[test]
fn sloping_trim_stand_registers_on_both_wings() {
    let parts = p38g_mesh_prims();
    let markings = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/Pedestal/rudder_trim/print"))
        .unwrap();
    let v = markings.vertices.first().unwrap();
    let [u, w] = v.uv.map(f64::from);
    let up = DVec3::new(0., 0.98228725, 0.18738131);
    let scale = 0.0605 * 64. / 31.;
    let delta = DVec3::X * (0.5 - u) + up * (w - 0.5 + 0.708 * 31. / 64.);
    let label = markings
        .rest_to_aircraft
        .transform_point3(DVec3::from(v.position.map(f64::from)) + delta * scale);
    wings(label, [[208.5, 584.], [369., 657.5]], 1.85);
    for (centre, marks) in [
        ([-21., 367., -173.], [[235., 648.25], [319.65, 716.65]]),
        ([-38., 400., -169.], [[215.2, 636.1], [321.28, 695.4]]),
        ([-54., 425., -164.], [[199.4, 627.4], [321.15, 678.8]]),
        ([-49., 494., -150.], [[182.3, 593.], [345.7, 646.7]]),
        ([-23., 517., -146.], [[190.3, 576.55], [367.5, 643.3]]),
        ([-2., 462., -152.], [[215.95, 595.6], [362., 671.9]]),
    ] {
        let stud = midpoint(&parts, "/Pedestal/Hardware", |v| {
            v.distance(DVec3::from(centre) * 0.001) < 0.00645
        });
        wings(stud, marks, 1.45);
    }
}

#[test]
fn the_curved_title_stays_with_the_lamp_and_clears_the_pedal_in_z4986() {
    let mut state = sim_core::AirframeArticulation::default();
    let mark = "/Placards/ColumnNotice";
    let cap = "/ControlColumn/LeftLamp/Cap";
    let ink = "/ControlColumn/Arm/Ink";
    super::super::wing_controls(&mut state, false);
    let title = centre(points(&state, mark).into_iter());
    let barrel = limits(&state, cap);
    let letters = centre(points(&state, ink).into_iter());
    let [(_, size, camera), _] = wing_cameras();
    let at = |p| project(&camera, size, p);
    assert!(at(title).distance(DVec2::new(159.3, 250.9)) < 2.1);
    assert!(at(barrel).distance(DVec2::new(119., 306.)) < 2.8);
    super::super::front_controls(&mut state);
    let tilted = centre(points(&state, mark).into_iter());
    front(tilted, [382.2, 484.5], 2.7);
    let other = centre(points(&state, ink).into_iter());
    assert!((letters.distance(title) - other.distance(tilted)).abs() < 1e-6);
    assert!((barrel.distance(title) - limits(&state, cap).distance(tilted)).abs() < 0.0013);
    let port = points(&state, cap);
    let rim = port
        .iter()
        .map(|&p| project(&Z4986_CAMERA, [788, 619], p).y)
        .fold(f64::INFINITY, f64::min);
    assert!(
        (516.0..523.0).contains(&rim),
        "upper edge in Z-4986 at {rim}"
    );
}

mod canopy;
mod hood;
mod ignition;
mod oxygen;
mod port;
mod sections;
