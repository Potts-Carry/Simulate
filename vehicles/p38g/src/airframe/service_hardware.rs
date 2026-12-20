//! External wing & ground-handling service hardware for the P-38G-13-LO:
//! - Four upper-wing flush fuel filler caps (2 main + 2 forward reserve tanks in the
//!   centre section between gondola and booms, `T.O. 01-75F-1`),
//! - Conformal sanded non-skid black wing-walk strips flanking the central gondola,
//! - Under-wing fuel sump quick-drain bosses and rear-spar fuel overflow/vent stubs,
//! - Forged under-wing and aft-gondola jacking pad sockets (`AN 01-75F-2`),
//! - Under-wing and aft-boom mooring/tie-down rings.
//!
//! Provenance note: tank layout (90-gal main + 60-gal reserve per side between gondola and
//! booms), wing-walk strips, and 3-point jacking / mooring conventions follow `AN 01-75F-2`
//! and `T.O. 01-75F-1`; exact millimeter filler collar/drain/ring dimensions and chord
//! fractions are visual estimates pending a dimensioned station table for wing openings.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use crate::airframe::keel_z_at;
use crate::drawing::fs_to_y;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::{
    CADMIUM_PLATE, FUEL_CAP_RED, GEAR_ALUMINIUM, GUNMETAL, PANEL_BLACK, WALKWAY_BLACK, boom_point,
    wing_surface_point,
};

/// Evaluates `(point, outward_normal, span_tangent, aft_tangent)` on the wing skin at `(x, u)`.
pub(crate) fn wing_frame(x: f32, u: f32, upper: bool) -> (Vec3, Vec3, Vec3, Vec3) {
    let p = wing_surface_point(x, u, upper);
    let px = wing_surface_point(x + 0.02, u, upper);
    let pu = wing_surface_point(x, (u + 0.008).min(0.99), upper);
    let tx = (px - p).normalize_or(Vec3::X);
    let taft = (pu - p).normalize_or(Vec3::NEG_Y);
    let mut n = taft.cross(tx).normalize_or(Vec3::Z);
    if (upper && n.z < 0.0) || (!upper && n.z > 0.0) {
        n = -n;
    }
    let tx_ortho = (tx - n * tx.dot(n)).normalize_or(Vec3::X);
    let taft_ortho = n.cross(tx_ortho).normalize_or(Vec3::NEG_Y);
    (p, n, tx_ortho, taft_ortho)
}

pub(super) fn build_service_hardware(prims: &mut Vec<P38MeshPrim>) {
    build_wing_fuel_caps(prims);
    build_wing_walkways(prims);
    build_underwing_fuel_drains_and_vents(prims);
    build_jacking_pads_and_tie_downs(prims);
}

fn build_wing_fuel_caps(prims: &mut Vec<P38MeshPrim>) {
    let mut collars = MeshBuilder::new();
    let mut wells = MeshBuilder::new();
    let mut caps = MeshBuilder::new();

    // Two forward reserve tanks (WS ~52, u=0.24) and two main tanks (WS ~58, u=0.50).
    for side in [-1.0_f32, 1.0] {
        for (abs_x, u) in [(1.32_f32, 0.24_f32), (1.48, 0.50)] {
            let (p, n, tx, ty) = wing_frame(side * abs_x, u, true);
            // Bevelled flush aluminium filler collar ring seated directly onto the upper wing skin.
            collars.revolve(
                p,
                n,
                &[
                    [-0.003, 0.056],
                    [0.0025, 0.056],
                    [0.0040, 0.050],
                    [0.0040, 0.039],
                    [-0.004, 0.038],
                ],
                24,
            );
            // Perimeter flush mounting screws around the filler flange.
            for k in 0..8_u32 {
                let (s, c) = (TAU * k as f32 / 8.0).sin_cos();
                let rivet_p = p + (tx * c + ty * s) * 0.048 + n * 0.0028;
                collars.tube(rivet_p - n * 0.001, rivet_p + n * 0.0018, 0.0032, 0.0028, 8);
            }
            // Grounding jack socket & tiny scupper drain hole aft of the collar.
            let ground_p = p + ty * 0.072;
            collars.tube(
                ground_p - n * 0.002,
                ground_p + n * 0.0024,
                0.0075,
                0.0068,
                10,
            );
            wells.tube(ground_p, ground_p + n * 0.0028, 0.0035, 0.0035, 8);
            // Dark recessed collar interior.
            wells.revolve(p, n, &[[-0.002, 0.038], [-0.002, 0.0]], 20);
            // USAAF red flush twist-lock filler cap plate + recessed finger-lift tab.
            caps.revolve(
                p,
                n,
                &[
                    [-0.001, 0.034],
                    [0.0032, 0.034],
                    [0.0046, 0.031],
                    [0.0046, 0.0],
                ],
                24,
            );
            caps.slab(p + n * 0.0060, tx * 0.0045, ty * 0.022, n * 0.0024);
        }
    }

    prims.push(fixed(
        "/P38g/Wing/FuelCapCollars",
        P38PartRole::WingStrut,
        GEAR_ALUMINIUM,
        collars,
    ));
    prims.push(fixed(
        "/P38g/Wing/FuelCapWells",
        P38PartRole::WingStrut,
        PANEL_BLACK,
        wells,
    ));
    prims.push(fixed(
        "/P38g/Wing/FuelCaps",
        P38PartRole::WingStrut,
        FUEL_CAP_RED,
        caps,
    ));
}

fn build_wing_walkways(prims: &mut Vec<P38MeshPrim>) {
    let mut walks = MeshBuilder::new();
    const X_STEPS: usize = 6;
    const U_STEPS: usize = 12;

    // Non-skid sanded black wing-walk strips flanking the gondola Karman fillets.
    for side in [-1.0_f32, 1.0] {
        let mut rows: Vec<Vec<Vec3>> = Vec::with_capacity(X_STEPS + 1);
        for ix in 0..=X_STEPS {
            let x = side * (0.64 + (1.08 - 0.64) * (ix as f32 / X_STEPS as f32));
            let row: Vec<Vec3> = (0..=U_STEPS)
                .map(|iu| {
                    let u = 0.24 + (0.68 - 0.24) * (iu as f32 / U_STEPS as f32);
                    let (p, n, _, _) = wing_frame(x, u, true);
                    p + n * 0.0024
                })
                .collect();
            rows.push(row);
        }
        walks.loft_open(&rows, Inside::Point(Vec3::new(side * 0.86, -0.4, -4.0)));
    }

    prims.push(fixed(
        "/P38g/Wing/WalkwayStrips",
        P38PartRole::WingStrut,
        WALKWAY_BLACK,
        walks,
    ));
}

fn build_underwing_fuel_drains_and_vents(prims: &mut Vec<P38MeshPrim>) {
    let mut drains = MeshBuilder::new();
    let mut cavities = MeshBuilder::new();

    for side in [-1.0_f32, 1.0] {
        // Four flush under-wing fuel sump quick-drain valves directly beneath the 4 fuel tanks.
        for (abs_x, u) in [(1.32_f32, 0.26_f32), (1.48, 0.52)] {
            let (p, n, _, _) = wing_frame(side * abs_x, u, false);
            drains.revolve(
                p,
                n,
                &[
                    [-0.003, 0.024],
                    [0.003, 0.024],
                    [0.004, 0.017],
                    [0.004, 0.010],
                    [0.015, 0.0065],
                    [0.016, 0.0045],
                    [0.016, 0.0022],
                ],
                14,
            );
            cavities.tube(p + n * 0.006, p + n * 0.0165, 0.0022, 0.0022, 10);
        }
        // Aft-raked fuel tank overflow/vent mast stubs under each inner wing near the rear spar.
        let (pv, n, _, ty) = wing_frame(side * 1.76, 0.62, false);
        let dir = (n * 0.78 + ty * 0.62).normalize_or(Vec3::NEG_Z);
        drains.revolve(
            pv,
            n,
            &[[-0.003, 0.018], [0.003, 0.018], [0.005, 0.011]],
            12,
        );
        drains.tube(pv - dir * 0.006, pv + dir * 0.040, 0.0072, 0.0055, 12);
        cavities.tube(pv + dir * 0.032, pv + dir * 0.041, 0.0036, 0.0036, 10);
    }

    prims.push(fixed(
        "/P38g/Wing/ServiceDrains",
        P38PartRole::WingStrut,
        CADMIUM_PLATE,
        drains,
    ));
    prims.push(fixed(
        "/P38g/Wing/ServiceDrainBores",
        P38PartRole::WingStrut,
        PANEL_BLACK,
        cavities,
    ));
}

fn build_jacking_pads_and_tie_downs(prims: &mut Vec<P38MeshPrim>) {
    let mut pads = MeshBuilder::new();
    let mut rings = MeshBuilder::new();

    for side in [-1.0_f32, 1.0] {
        // Forged under-wing main-spar jacking pad socket outboard of each boom (WS 120, 35% chord).
        let (pj, nj, _, _) = wing_frame(side * 3.05, 0.35, false);
        pads.revolve(
            pj,
            nj,
            &[
                [-0.004, 0.044],
                [0.005, 0.042],
                [0.009, 0.032],
                [0.018, 0.022],
                [0.022, 0.016],
                [0.016, 0.009],
                [0.010, 0.0],
            ],
            18,
        );

        // Under-wing mooring/tie-down eye ring bolted to the main spar (WS 183, u=0.36).
        let (pt, nt, tx, ty) = wing_frame(side * 4.65, 0.36, false);
        add_tie_down_ring(&mut pads, &mut rings, pt, nt, tx, ty);

        // Aft-boom tail mooring/tie-down ring ahead of the ventral fin root (FS 382).
        let pb = boom_point(side, fs_to_y(382.0), PI);
        add_tie_down_ring(&mut pads, &mut rings, pb, Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y);
    }

    // Aft-gondola tail-stand jacking pad on the lower keel (FS 216, behind the nose wheel bay).
    let y_g = fs_to_y(216.0);
    let pg = Vec3::new(0.0, y_g, keel_z_at(0.0, y_g));
    pads.revolve(
        pg,
        Vec3::NEG_Z,
        &[
            [-0.004, 0.036],
            [0.005, 0.034],
            [0.014, 0.020],
            [0.018, 0.014],
            [0.012, 0.008],
            [0.008, 0.0],
        ],
        16,
    );

    prims.push(fixed(
        "/P38g/Wing/JackingPads",
        P38PartRole::WingStrut,
        GUNMETAL,
        pads,
    ));
    prims.push(fixed(
        "/P38g/Wing/TieDowns",
        P38PartRole::WingStrut,
        CADMIUM_PLATE,
        rings,
    ));
}

fn add_tie_down_ring(
    pads: &mut MeshBuilder,
    rings: &mut MeshBuilder,
    p: Vec3,
    n: Vec3,
    tx: Vec3,
    ty: Vec3,
) {
    pads.revolve(
        p,
        n,
        &[
            [-0.003, 0.032],
            [0.004, 0.031],
            [0.006, 0.022],
            [0.006, 0.0],
        ],
        14,
    );
    // Forged U-loop mooring eye curving 3.6 cm outward from the base plate.
    let loop_pts: Vec<Vec3> = (0..=10)
        .map(|i| {
            let a = PI * (i as f32 / 10.0);
            p + n * (0.004 + 0.032 * a.sin()) + ty * (0.018 * a.cos())
        })
        .collect();
    rings.conduit(&loop_pts, 0.0048, 10);
    // Flanking anchor rivets on the base plate.
    for sx in [-0.020_f32, 0.020] {
        let rp = p + tx * sx + n * 0.0035;
        pads.tube(rp - n * 0.001, rp + n * 0.0022, 0.0034, 0.0030, 8);
    }
}
