//! Live WP-3D 3D structural and interior landmarks queried directly from
//! `sim_wp3d::wp3d_mesh_prims()`, `sim_wp3d::stations`, and `sim_wp3d::wp3d_cockpit_contract()`.

use glam::{DVec3, Vec3};
use sim_wp3d::drawing::{INCH_M, MAIN_ROLLING_RADIUS_IN, NOSE_ROLLING_RADIUS_IN, station_to_m};
use sim_wp3d::stations::{PORT_CABIN_WINDOWS, STARBOARD_CABIN_WINDOWS};
use sim_wp3d::{Wp3dMeshPrim, wp3d_cockpit_contract, wp3d_mesh_prims};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Any,
}

struct Query {
    id: &'static str,
    suffix: &'static str,
    side: Side,
    toward: [f64; 3],
}

const EXTREME_BAND_M: f64 = 0.02;

const fn q(id: &'static str, suffix: &'static str, side: Side, toward: [f64; 3]) -> Query {
    Query {
        id,
        suffix,
        side,
        toward,
    }
}

const EXTERIOR_QUERIES: &[Query] = &[
    q("nose_tip", "/Radome/NoseCband", Side::Any, [0.0, 1.0, 0.0]),
    q(
        "gust_probe_tip",
        "/Probes/NoseGustProbeTip",
        Side::Any,
        [0.0, 1.0, 0.0],
    ),
    q(
        "gust_probe_tip_n42rf",
        "/Probes/NoseGustProbeN42rfTip",
        Side::Any,
        [0.0, 1.0, 0.0],
    ),
    q(
        "port_wingtip_probe_tip",
        "/Probes/PortWingtipGustProbeTip",
        Side::Left,
        [0.0, 1.0, 0.0],
    ),
    q("wingtip_l", "/Wing/UpperSkin", Side::Left, [-1.0, 0.0, 0.0]),
    q("wingtip_r", "/Wing/UpperSkin", Side::Right, [1.0, 0.0, 0.0]),
    q(
        "spinner_1",
        "/Prop1/SpinnerCone",
        Side::Left,
        [0.0, 1.0, 0.0],
    ),
    q(
        "spinner_2",
        "/Prop2/SpinnerCone",
        Side::Left,
        [0.0, 1.0, 0.0],
    ),
    q(
        "spinner_3",
        "/Prop3/SpinnerCone",
        Side::Right,
        [0.0, 1.0, 0.0],
    ),
    q(
        "spinner_4",
        "/Prop4/SpinnerCone",
        Side::Right,
        [0.0, 1.0, 0.0],
    ),
    q(
        "fin_top",
        "/Empennage/VerticalTail",
        Side::Any,
        [0.0, 0.0, 1.0],
    ),
    q(
        "tdr_tip",
        "/Radome/TdrTailCone",
        Side::Any,
        [0.0, -1.0, 0.0],
    ),
    q(
        "htail_tip_l",
        "/Empennage/HorizontalTail",
        Side::Left,
        [-1.0, 0.0, 0.0],
    ),
    q(
        "htail_tip_r",
        "/Empennage/HorizontalTail",
        Side::Right,
        [1.0, 0.0, 0.0],
    ),
    q(
        "lf_radome_fore",
        "/Radome/LfBellyForwardCap",
        Side::Any,
        [0.0, 1.0, 0.0],
    ),
    q(
        "lf_radome_aft",
        "/Radome/LfBellyAftShell",
        Side::Any,
        [0.0, -1.0, 0.0],
    ),
    q(
        "lf_radome_bottom",
        "/Radome/LfBellyAftShell",
        Side::Any,
        [0.0, 0.0, -1.0],
    ),
    q("nose_wheel", "/Gear/NoseWheel", Side::Any, [0.0, 0.0, -1.0]),
    q("wheel_l", "/Gear/WheelLeft", Side::Left, [0.0, 0.0, -1.0]),
    q("wheel_r", "/Gear/WheelRight", Side::Right, [0.0, 0.0, -1.0]),
    q(
        "windshield_center_top",
        "/Glass/WindshieldCenter",
        Side::Any,
        [0.0, 0.0, 1.0],
    ),
    q(
        "sfmr_pod_stbd",
        "/MissionPods/SfmrPod",
        Side::Right,
        [0.0, 1.0, 0.0],
    ),
    q(
        "port_underwing_pylon",
        "/MissionPods/PortCloudPhysicsPylon",
        Side::Left,
        [0.0, 0.0, -1.0],
    ),
];

fn static_tyre_deflection_m(id: &str) -> f64 {
    let inches = match id {
        "wheel_l" | "wheel_r" => 20.0 - MAIN_ROLLING_RADIUS_IN,
        "nose_wheel" => 14.0 - NOSE_ROLLING_RADIUS_IN,
        _ => return 0.0,
    };
    f64::from(inches * INCH_M)
}

fn prim_points(prims: &[Wp3dMeshPrim], suffix: &str) -> Vec<DVec3> {
    prims
        .iter()
        .filter(|p| p.prim_path.ends_with(suffix))
        .flat_map(|p| {
            p.vertices.iter().map(|v| {
                p.rest_to_aircraft
                    .transform_point3(Vec3::from(v.position).as_dvec3())
            })
        })
        .collect()
}

fn prim_center(prims: &[Wp3dMeshPrim], suffix: &str) -> Option<DVec3> {
    let pts = prim_points(prims, suffix);
    if pts.is_empty() {
        return None;
    }
    Some(pts.iter().copied().sum::<DVec3>() / pts.len() as f64)
}

fn extreme(points: &[DVec3], toward: DVec3) -> Option<DVec3> {
    let dir = toward.try_normalize()?;
    let peak = points
        .iter()
        .map(|p| p.dot(dir))
        .fold(f64::NEG_INFINITY, f64::max);
    if !peak.is_finite() {
        return None;
    }
    let mut sum = DVec3::ZERO;
    let mut count = 0_usize;
    for &p in points {
        if peak - p.dot(dir) <= EXTREME_BAND_M {
            sum += p;
            count = count.wrapping_add(1);
        }
    }
    (count > 0).then(|| sum / count as f64)
}

fn find_query(prims: &[Wp3dMeshPrim], query: &Query) -> Option<DVec3> {
    let pts: Vec<DVec3> = prim_points(prims, query.suffix)
        .into_iter()
        .filter(|p| match query.side {
            Side::Left => p.x < 0.0,
            Side::Right => p.x > 0.0,
            Side::Any => true,
        })
        .collect();
    extreme(&pts, DVec3::from(query.toward))
}

/// Returns all live 3D landmarks (exterior airframe + interior flight deck & mission cabin).
pub(super) fn wp3d_landmarks(on_ground: bool) -> Vec<(&'static str, DVec3)> {
    let prims = wp3d_mesh_prims();
    let mut out = Vec::with_capacity(48);
    for query in EXTERIOR_QUERIES {
        if let Some(mut at) = find_query(&prims, query) {
            if on_ground {
                at.z += static_tyre_deflection_m(query.id);
            }
            out.push((query.id, at));
        }
    }
    append_interior_landmarks(&prims, &mut out);
    out
}

fn append_interior_landmarks(prims: &[Wp3dMeshPrim], out: &mut Vec<(&'static str, DVec3)>) {
    let c = wp3d_cockpit_contract();
    out.push((
        "fd_engine_block_center",
        Vec3::from(c.center_engine_stack.center_m).as_dvec3(),
    ));
    out.push((
        "fd_pilot_yoke_hub",
        Vec3::from(c.control_wheel_hubs_m[0]).as_dvec3(),
    ));
    out.push((
        "fd_copilot_yoke_hub",
        Vec3::from(c.control_wheel_hubs_m[1]).as_dvec3(),
    ));
    let light_bar = prim_center(prims, "/Overhead/ForwardLightBar")
        .unwrap_or_else(|| station_to_m(204.5, 0.0, 191.2).as_dvec3());
    out.push(("fd_overhead_light_bar", light_bar));
    const STATIONS: &[(&str, f32, f32, f32)] = &[
        ("fd_compass_mount", 199.5, -0.5, 182.3),
        ("fd_fire_handle_1", 204.35, -6.05, 177.25),
        ("fd_fire_handle_4", 204.35, 4.8, 177.25),
        ("fd_power_levers_port", 218.0, -12.3, 163.2),
        ("fd_power_levers_stbd", 218.0, 12.3, 163.2),
        ("fd_flap_handle", 225.2, 5.2, 159.2),
        ("fd_afcs_turn_knob", 226.4, 0.1, 155.4),
        ("fd_rudder_trim_knob", 231.4, -1.9, 147.9),
        ("fd_overhead_corner_port", 206.0, -26.5, 193.6),
        ("fd_overhead_corner_stbd", 206.0, 26.5, 193.6),
        ("cabin_avaps_rack_top_fwd", 735.0, 14.5, 177.1),
        ("cabin_avaps_rack_top_aft", 735.0, 55.5, 177.1),
        ("cabin_avaps_chute_breech", 789.9, 32.5, 149.2),
        ("cabin_avaps_chute_floor", 798.0, 39.0, 129.0),
        ("cabin_axbt_chute_mouth", 787.0, 30.0, 133.0),
        ("cabin_observer_seat_02_084", 773.0, 38.0, 174.0),
        ("cabin_window_shade", 753.0, 58.5, 178.3),
    ];
    for &(id, fs, bl, wl) in STATIONS {
        out.push((id, station_to_m(fs, bl, wl).as_dvec3()));
    }
    push_engine_dials(out);
}

/// Middles of the engine dials on the leaning board: engines 1 to 4 across, and the rows of
/// torque, fuel flow and oil dials that `cockpit_01` shows clearly.
fn push_engine_dials(out: &mut Vec<(&'static str, DVec3)>) {
    const ROWS: [(f32, [&str; 4]); 3] = [
        (
            171.7,
            ["fd_dial_a1", "fd_dial_a2", "fd_dial_a3", "fd_dial_a4"],
        ),
        (
            165.45,
            ["fd_dial_c1", "fd_dial_c2", "fd_dial_c3", "fd_dial_c4"],
        ),
        (
            163.35,
            ["fd_dial_d1", "fd_dial_d2", "fd_dial_d3", "fd_dial_d4"],
        ),
    ];
    let (sin, cos) = 8.0_f32.to_radians().sin_cos();
    for (wl, ids) in ROWS {
        let rise = wl - 168.0;
        for (id, bl) in ids.into_iter().zip([-1.8_f32, 1.8, 5.4, 9.0]) {
            let at = station_to_m(206.0 - rise * sin, bl, 168.0 + rise * cos);
            out.push((id, at.as_dvec3()));
        }
    }
}

/// Returns holdout verification feature points (windows, markings, external probes/pods).
pub(super) fn wp3d_feature_points() -> Vec<(&'static str, DVec3)> {
    let prims = wp3d_mesh_prims();
    let mut out = Vec::with_capacity(28);
    for query in EXTERIOR_QUERIES {
        if matches!(
            query.id,
            "windshield_center_top"
                | "port_wingtip_probe_tip"
                | "gust_probe_tip"
                | "gust_probe_tip_n42rf"
                | "sfmr_pod_stbd"
                | "port_underwing_pylon"
        ) && let Some(at) = find_query(&prims, query)
        {
            out.push((query.id, at));
        }
    }
    let window_map = [
        ("PortFwdBubble", "port_fwd_bubble", -68.0_f32),
        ("PortMidBubble", "port_mid_bubble", -68.0),
        ("PortCabin1", "port_cabin_1", -68.0),
        ("PortCabin2", "port_cabin_2", -68.0),
        ("PortExitLow", "port_exit_low", -68.0),
        ("PortCabin3", "port_cabin_3", -68.0),
        ("PortAftBubble", "port_aft_bubble", -68.0),
        ("PortAftPort", "port_aft_port", -65.5),
    ];
    for (wid, fid, bl) in window_map {
        if let Some(w) = PORT_CABIN_WINDOWS.iter().find(|w| w.id == wid) {
            out.push((fid, station_to_m(w.fs_in, bl, w.wl_in).as_dvec3()));
        }
    }
    let stbd_map = [
        ("StbdFwdBubble", "stbd_fwd_bubble", 68.0_f32),
        ("StbdCabin1", "stbd_cabin_1", 68.0),
        ("StbdCabin2Exit", "stbd_cabin_2_exit", 68.0),
        ("StbdCabin3", "stbd_cabin_3", 68.0),
        ("StbdAftBubble", "stbd_aft_bubble", 68.0),
        ("StbdAftPort1", "stbd_aft_port_1", 68.0),
        ("StbdAftPort2", "stbd_aft_port_2", 67.0),
    ];
    for (wid, fid, bl) in stbd_map {
        if let Some(w) = STARBOARD_CABIN_WINDOWS.iter().find(|w| w.id == wid) {
            out.push((fid, station_to_m(w.fs_in, bl, w.wl_in).as_dvec3()));
        }
    }
    out.push((
        "noaa_fin_emblem",
        station_to_m(1182.0, 0.0, 276.0).as_dvec3(),
    ));
    out.push((
        "miss_piggy_door_art",
        station_to_m(809.0, -68.0, 161.0).as_dvec3(),
    ));
    out
}
