//! Moving controls of the WP-3D centre pedestal: mechanically ganged dual power lever
//! quadrants (`throttle_0..3` on both flanks), condition levers (`propeller_0..3`), the
//! `WING FLAPS` handle (`flap_selector`), and the elevator, rudder, and aileron trims.

use std::f32::consts::TAU;

use glam::Vec3;

use super::pedestal::{AFT_FACE_FS_IN, shelf_wl};
use super::{
    BEZEL_BLACK, BRUSHED_STEEL, DECK_GREY, FLAP_BROWN, GRIP_TAN, HAZARD_YELLOW, MACHINED_ALU,
    POINTER_WHITE, TRIM_WHEEL_GREY, control, interior, turn,
};
use crate::drawing::{INCH_M, station_to_m};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, fair_curve};

/// Power lever pivot station and waterline, inches.
const QUADRANT_FS_WL_IN: (f32, f32) = (214.5, 149.2);
/// Unsigned buttlines of one flank's four power levers, inboard to outboard.
const LEVER_BL_IN: [f32; 4] = [10.4, 11.65, 12.9, 14.15];
/// Crest radius of the ribs between the lever slots, inches.
const RIB_RADIUS_IN: f32 = 9.5;
/// Lean of the authored power levers toward the crew, radians.
const LEVER_LEAN: f32 = -0.25;

/// Builds every articulated pedestal control and the fixed quadrant ribs around the levers.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut out = Vec::with_capacity(36);
    out.push(quadrant_ribs());
    out.extend(power_levers());
    out.extend(condition_levers());
    out.extend(flap_lever());
    out.extend(trims());
    out
}

/// Point `r` inches from the quadrant pivot, `angle` radians forward of vertical.
fn on_quadrant(bl: f32, r: f32, angle: f32) -> Vec3 {
    let (fs, wl) = QUADRANT_FS_WL_IN;
    station_to_m(fs - r * angle.sin(), bl, wl + r * angle.cos())
}

/// Cast humps separating the lever slots (`cockpit_05`).
fn quadrant_ribs() -> Wp3dMeshPrim {
    let mut ribs = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        for k in 0..5_u32 {
            let bl = side * (9.45 + 1.24 * k as f32);
            let rows: Vec<Vec<Vec3>> = (0..=20_u32)
                .map(|i| {
                    let a = -0.78 + 1.46 * i as f32 / 20.0;
                    [
                        (-0.38_f32, 7.4_f32),
                        (-0.38, RIB_RADIUS_IN - 0.55),
                        (-0.24, RIB_RADIUS_IN - 0.12),
                        (0.0, RIB_RADIUS_IN),
                        (0.24, RIB_RADIUS_IN - 0.12),
                        (0.38, RIB_RADIUS_IN - 0.55),
                        (0.38, 7.4),
                    ]
                    .map(|(x, r)| on_quadrant(bl + x, r, a))
                    .to_vec()
                })
                .collect();
            let (fs, wl) = QUADRANT_FS_WL_IN;
            ribs.loft_open(&rows, Inside::Point(station_to_m(fs, bl, wl)));
        }
    }
    let mut prim = interior("CenterPedestal/QuadrantRibs", DECK_GREY, ribs);
    prim.double_sided = true;
    prim
}

fn power_levers() -> Vec<Wp3dMeshPrim> {
    const CHANNELS: [&str; 4] = ["throttle_0", "throttle_1", "throttle_2", "throttle_3"];
    let (fs, wl) = QUADRANT_FS_WL_IN;
    let pivot = station_to_m(fs, 0.0, wl);
    let mut out = Vec::with_capacity(12);
    for (idx, (&channel, &bl)) in CHANNELS.iter().zip(LEVER_BL_IN.iter()).enumerate() {
        // Authored at a quarter throttle, leaning toward the crew.
        let joint = [turn(channel, pivot, Vec3::NEG_X, 0.62, 0.0)];
        let mut shanks = MeshBuilder::new();
        let mut grips = MeshBuilder::new();
        let mirrored = LEVER_BL_IN.iter().rev().nth(idx).copied().unwrap_or(bl);
        for lever_bl in [-mirrored, bl] {
            add_power_lever(&mut shanks, &mut grips, lever_bl);
        }
        let eng = idx.wrapping_add(1);
        for (suffix, material, mesh) in
            [("Shanks", MACHINED_ALU, shanks), ("Grips", GRIP_TAN, grips)]
        {
            let path = format!("/Wp3d/FlightDeck/Controls/PowerLever{eng}{suffix}");
            out.push(control(&path, material, mesh, &joint));
        }
    }
    out
}

/// How far inboard of its grip a shank enters its slot, inches: the shanks sweep across one
/// another in `cockpit_01`.
const SHANK_SWEEP_IN: f32 = 0.35;

/// Flat S-bent shank with a barrel grip that sits flush against its neighbours.
fn add_power_lever(shanks: &mut MeshBuilder, grips: &mut MeshBuilder, bl: f32) {
    let bend = [
        (3.0_f32, -0.01_f32),
        (7.5, -0.05),
        (9.8, 0.08),
        (12.0, 0.01),
        (14.5, 0.0),
    ]
    .map(|(r, a)| {
        let sweep = SHANK_SWEEP_IN * ((13.6 - r) / 3.8).clamp(0.0, 1.0);
        on_quadrant(bl - bl.signum() * sweep, r, LEVER_LEAN + a)
    });
    let path = fair_curve(&bend, 5);
    let rows: Vec<Vec<Vec3>> = path
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let ahead = path.get(i.wrapping_add(1)).copied().unwrap_or(p);
            let behind = path.get(i.wrapping_sub(1)).copied().unwrap_or(p);
            let along = (ahead - behind).normalize_or(Vec3::Z);
            let deep = along.cross(Vec3::X) * 0.0072;
            let wide = Vec3::X * 0.0030;
            vec![
                p - wide - deep,
                p + wide - deep,
                p + wide + deep,
                p - wide + deep,
            ]
        })
        .collect();
    shanks.loft(&rows, true, Inside::Axis);
    let head = on_quadrant(bl, 14.5, LEVER_LEAN);
    let half = Vec3::X * (0.61 * INCH_M);
    grips.revolve(
        head - half,
        Vec3::X,
        &[
            [0.0, 0.0],
            [0.0, 0.0125],
            [0.0015, 0.0142],
            [0.0285, 0.0142],
            [0.0300, 0.0125],
            [0.0300, 0.0],
        ],
        22,
    );
}

fn condition_levers() -> Vec<Wp3dMeshPrim> {
    const CHANNELS: [&str; 4] = ["propeller_0", "propeller_1", "propeller_2", "propeller_3"];
    let mut out = Vec::with_capacity(12);
    for (idx, (&channel, bl)) in CHANNELS.iter().zip([-0.9_f32, 0.7, 5.7, 7.3]).enumerate() {
        let pivot = station_to_m(210.6, bl, 160.6);
        let tip = station_to_m(210.2, bl, 163.0);
        let joint = [turn(channel, pivot, Vec3::NEG_X, 0.55, 0.5)];
        let mut stalk = MeshBuilder::new();
        let mut cap = MeshBuilder::new();
        let mut stripe = MeshBuilder::new();
        stalk.tube(pivot, tip, 0.0042, 0.0034, 12);
        cap.ellipsoid(tip, Vec3::new(0.0062, 0.0062, 0.0085), 14, 8);
        stripe.tube(
            tip - Vec3::Z * 0.012,
            tip - Vec3::Z * 0.009,
            0.0050,
            0.0050,
            12,
        );
        let eng = idx.wrapping_add(1);
        for (suffix, material, mesh) in [
            ("Stalk", BRUSHED_STEEL, stalk),
            ("Cap", MACHINED_ALU, cap),
            ("Stripe", HAZARD_YELLOW, stripe),
        ] {
            let path = format!("/Wp3d/FlightDeck/Controls/ConditionLever{eng}{suffix}");
            out.push(control(&path, material, mesh, &joint));
        }
    }
    out
}

fn flap_lever() -> Vec<Wp3dMeshPrim> {
    let (fs, bl) = (225.8_f32, 5.2_f32);
    let pivot = station_to_m(fs + 0.7, bl, shelf_wl(fs) - 4.0);
    let top = station_to_m(fs - 0.6, bl, shelf_wl(fs) + 3.9);
    let joint = [turn("flap_selector", pivot, Vec3::X, 0.24, 0.0)];
    let mut gate = MeshBuilder::new();
    let mut shaft = MeshBuilder::new();
    let mut handle = MeshBuilder::new();
    gate.slab(
        station_to_m(225.0, bl, shelf_wl(225.0) + 0.16),
        Vec3::X * 0.011,
        (station_to_m(222.6, bl, shelf_wl(222.6)) - station_to_m(227.4, bl, shelf_wl(227.4))) * 0.5,
        Vec3::Z * 0.0025,
    );
    shaft.slab(
        (pivot + top) * 0.5,
        Vec3::X * 0.0032,
        Vec3::Y * 0.0075,
        (top - pivot) * 0.5,
    );
    handle.casting(
        top + Vec3::Z * 0.010,
        Vec3::X * 0.031,
        Vec3::Y * 0.017,
        Vec3::Z * 0.0105,
        0.006,
    );
    vec![
        interior("CenterPedestal/FlapGate", DECK_GREY, gate),
        control(
            "/Wp3d/FlightDeck/Controls/FlapLeverShaft",
            BRUSHED_STEEL,
            shaft,
            &joint,
        ),
        control(
            "/Wp3d/FlightDeck/Controls/FlapLeverHandle",
            FLAP_BROWN,
            handle,
            &joint,
        ),
    ]
}

/// Large pale elevator trim wheels on both flanks, and the rudder and aileron trim knobs on
/// the pedestal's aft face (`cockpit_05`, `cockpit_06`).
fn trims() -> Vec<Wp3dMeshPrim> {
    let hub = station_to_m(214.5, 0.0, 152.2);
    let elevator = [turn("trim_elevator", hub, Vec3::X, 1.8, 0.0)];
    let mut wheels = MeshBuilder::new();
    let mut stripes = MeshBuilder::new();
    let radius = 7.0 * INCH_M;
    for side in [-1.0_f32, 1.0] {
        let base = station_to_m(214.5, side * 15.45, 152.2);
        wheels.revolve(
            base,
            Vec3::X * side,
            &[
                [0.0, 0.0],
                [0.0, radius - 0.004],
                [0.004, radius],
                [0.018, radius],
                [0.024, radius - 0.006],
                [0.024, 0.0],
            ],
            64,
        );
        for k in 0..12_u32 {
            let (s, c) = (TAU * k as f32 / 12.0).sin_cos();
            let p = base + Vec3::new(side * 0.0242, s * 0.80 * radius, c * 0.80 * radius);
            stripes.slab(
                p,
                Vec3::new(0.0, s, c) * 0.012,
                Vec3::new(0.0, c, -s) * 0.0010,
                Vec3::X * 0.0004,
            );
        }
    }
    let knob = |fs: f32, bl: f32, wl: f32, r: f32, channel: &'static str| {
        let centre = station_to_m(fs, bl, wl);
        let mut mesh = MeshBuilder::new();
        mesh.fluted(centre, Vec3::NEG_Y, r, 0.60 * r, 18);
        mesh.slab(
            centre + Vec3::NEG_Y * (0.66 * r),
            Vec3::Z * (0.92 * r),
            Vec3::X * (0.13 * r),
            Vec3::Y * (0.10 * r),
        );
        (mesh, [turn(channel, centre, Vec3::NEG_Y, 1.6, 0.0)])
    };
    let (rudder, rudder_joint) = knob(AFT_FACE_FS_IN + 0.1, -1.9, 147.9, 0.043, "trim_rudder");
    let (aileron, aileron_joint) = knob(AFT_FACE_FS_IN + 0.1, 1.75, 149.15, 0.019, "trim_aileron");
    let path = |name: &str| format!("/Wp3d/FlightDeck/Controls/{name}");
    vec![
        control(
            &path("ElevatorTrimWheels"),
            TRIM_WHEEL_GREY,
            wheels,
            &elevator,
        ),
        control(
            &path("ElevatorTrimStripes"),
            POINTER_WHITE,
            stripes,
            &elevator,
        ),
        control(&path("RudderTrimKnob"), MACHINED_ALU, rudder, &rudder_joint),
        control(
            &path("AileronTrimKnob"),
            BEZEL_BLACK,
            aileron,
            &aileron_joint,
        ),
    ]
}
