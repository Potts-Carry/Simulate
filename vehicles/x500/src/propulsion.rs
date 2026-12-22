//! Four Holybro 2216 KV920 brushless motors (stationary base, 12 enameled
//! copper stator coils, ventilated gunmetal bell, silver cooling stripes) and
//! four articulated 1045 twisted airfoil propellers under `/X500/Rotors/Rotor0..3`.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{DMat4, DVec3, Mat4, Vec3};

use crate::dimensions::{PROP_RADIUS_M, ROTOR_HUB_Z_M, ROTOR_SPECS, RotorSpec};
use crate::mesh::shapes::{Inside, aerofoil};
use crate::mesh::{
    ANODIZED_BLACK, COPPER, GUNMETAL, MeshBuilder, PROP_DISC_MAT, PROP_NYLON, SAFETY_ORANGE,
    SILVER_AL, X500MeshPrim, X500PartRole, fixed, part,
};

/// Generates static motor bases/stators and articulated `/X500/Rotors/Rotor0..3` prims.
pub(crate) fn prims() -> Vec<X500MeshPrim> {
    let mut motor_bases = MeshBuilder::new();
    let mut stators = MeshBuilder::new();
    let mut out = Vec::with_capacity(28);

    for spec in ROTOR_SPECS {
        let hub = spec.hub();
        let base_xy = Vec3::new(hub.x, hub.y, 0.0);
        add_stationary_motor(&mut motor_bases, &mut stators, base_xy);
        out.extend(rotor_group(spec));
    }

    out.insert(
        0,
        fixed(
            "/X500/Motors/CopperStators",
            X500PartRole::CabinExterior,
            COPPER,
            stators,
        ),
    );
    out.insert(
        0,
        fixed(
            "/X500/Motors/Bases",
            X500PartRole::CabinExterior,
            ANODIZED_BLACK,
            motor_bases,
        ),
    );
    out
}

fn add_stationary_motor(bases: &mut MeshBuilder, stators: &mut MeshBuilder, base_xy: Vec3) {
    // Chamfered mounting base resting on motor mount plate (Z = 0.0288).
    bases.tube(
        base_xy + Vec3::Z * 0.028_5,
        base_xy + Vec3::Z * 0.033_5,
        0.014_2,
        0.013_6,
        24,
    );
    // Bearing shaft boss inside stator.
    bases.tube(
        base_xy + Vec3::Z * 0.033_5,
        base_xy + Vec3::Z * 0.048_5,
        0.005_2,
        0.005_2,
        16,
    );
    // 12 wound copper stator coils clearly visible through lower gap.
    for k in 0..12_u32 {
        let a = TAU * k as f32 / 12.0;
        let (s, c) = a.sin_cos();
        let radial = Vec3::new(c, s, 0.0);
        let tan = Vec3::new(-s, c, 0.0);
        stators.slab(
            base_xy + radial * 0.009_2 + Vec3::Z * 0.039_8,
            tan * 0.001_9,
            radial * 0.002_6,
            Vec3::Z * 0.004_6,
        );
    }
}

fn rotor_bell_and_spinner() -> (MeshBuilder, MeshBuilder) {
    let mut bell = MeshBuilder::new();
    bell.collar(
        Vec3::new(0.0, -0.018, 0.0),
        Vec3::new(0.0, -0.008, 0.0),
        0.012_4,
        0.014_2,
        28,
    );
    bell.tube(
        Vec3::new(0.0, -0.008, 0.0),
        Vec3::new(0.0, -0.003_5, 0.0),
        0.014_2,
        0.012_6,
        28,
    );
    bell.tube(
        Vec3::new(0.0, -0.003_5, 0.0),
        Vec3::new(0.0, 0.001_5, 0.0),
        0.008_8,
        0.008_8,
        20,
    );
    let mut spinner = MeshBuilder::new();
    spinner.tube(
        Vec3::new(0.0, 0.001_5, 0.0),
        Vec3::new(0.0, 0.008_5, 0.0),
        0.006_6,
        0.004_2,
        18,
    );
    spinner.tube(
        Vec3::new(0.0, 0.008_5, 0.0),
        Vec3::new(0.0, 0.014_5, 0.0),
        0.004_2,
        0.001_0,
        14,
    );
    spinner.collar(
        Vec3::new(0.0, -0.008_4, 0.0),
        Vec3::new(0.0, -0.007_0, 0.0),
        0.013_9,
        0.014_4,
        28,
    );
    (bell, spinner)
}

/// Builds one articulated rotor assembly whose spin axis is local `+Y` mapped to aircraft `+Z`.
fn rotor_group(spec: RotorSpec) -> Vec<X500MeshPrim> {
    let hub = spec.hub();
    let rest = DMat4::from_translation(hub.as_dvec3()) * DMat4::from_rotation_x(FRAC_PI_2 as f64);
    let prefix = format!("/X500/Rotors/{}", spec.name);
    let spin_sign = if spec.ccw { 1.0_f32 } else { -1.0_f32 };
    let (bell, spinner) = rotor_bell_and_spinner();
    let (blades, tips) = propeller_1045(spin_sign);
    let mut disc = MeshBuilder::new();
    disc.disc_xz(PROP_RADIUS_M, 56);
    let axis = Some(DVec3::Y * f64::from(spin_sign));
    let mk = |leaf: &str, role, mat, mesh, dbl| {
        let mut p = part(&format!("{prefix}/{leaf}"), role, mat, rest, mesh);
        p.custom_hinge_axis = axis;
        p.double_sided = dbl;
        p
    };
    let _ = ROTOR_HUB_Z_M;
    vec![
        mk(
            "MotorBell",
            X500PartRole::PropellerSpinner,
            GUNMETAL,
            bell,
            false,
        ),
        mk(
            "Spinner",
            X500PartRole::PropellerSpinner,
            SILVER_AL,
            spinner,
            false,
        ),
        mk(
            "Blades",
            X500PartRole::PropellerBlades,
            PROP_NYLON,
            blades,
            false,
        ),
        mk(
            "SafetyTips",
            X500PartRole::PropellerBlades,
            SAFETY_ORANGE,
            tips,
            false,
        ),
        mk(
            "Disc",
            X500PartRole::PropellerDisc,
            PROP_DISC_MAT,
            disc,
            true,
        ),
    ]
}

/// Builds a 2-blade twisted NACA-section 1045 propeller (black hub/blades + orange tip stripes).
fn propeller_1045(spin_sign: f32) -> (MeshBuilder, MeshBuilder) {
    // Hub collar around M5 shaft.
    let mut body = MeshBuilder::new();
    body.tube(
        Vec3::new(0.0, -0.002_2, 0.0),
        Vec3::new(0.0, 0.003_8, 0.0),
        0.011_2,
        0.010_8,
        20,
    );
    let mut tips = MeshBuilder::new();

    // Main blade span (0.009..0.111 m) + painted safety orange tip (0.110..0.127 m).
    let main_stations: &[(f32, f32, f32, f32)] = &[
        (0.009, 0.011, 24.0, 0.002_6),
        (0.022, 0.016, 23.0, 0.002_2),
        (0.042, 0.023, 19.5, 0.001_9),
        (0.068, 0.025, 15.0, 0.001_5),
        (0.092, 0.021, 12.0, 0.001_2),
        (0.110, 0.0155, 10.2, 0.001_0),
    ];
    let tip_stations: &[(f32, f32, f32, f32)] = &[
        (0.1095, 0.0157, 10.2, 0.001_02),
        (0.120, 0.011, 9.2, 0.000_85),
        (0.127, 0.005_2, 8.5, 0.000_65),
    ];
    let single_body = blade_loft(main_stations, spin_sign);
    let single_tip = blade_loft(tip_stations, spin_sign);
    for k in 0..2_u32 {
        let rot = Mat4::from_rotation_y(TAU * (k as f32) * 0.5);
        body.append(single_body.clone(), rot);
        tips.append(single_tip.clone(), rot);
    }
    (body, tips)
}

fn blade_loft(stations: &[(f32, f32, f32, f32)], spin_sign: f32) -> MeshBuilder {
    let rings: Vec<Vec<Vec3>> = stations
        .iter()
        .map(|&(r, chord, pitch_deg, half_thick)| {
            let (s, c) = pitch_deg.to_radians().sin_cos();
            // Leading edge points into the rotation direction (±Z when blade lies along +X).
            let chord_dir = Vec3::new(0.0, -s, spin_sign * c);
            let thick_dir = Vec3::new(0.0, c, spin_sign * s);
            let leading = Vec3::new(r, 0.0, 0.0) - chord_dir * (0.35 * chord);
            aerofoil(leading, chord_dir * chord, thick_dir * half_thick)
        })
        .collect();
    let mut mesh = MeshBuilder::new();
    mesh.loft(&rings, true, Inside::Axis);
    mesh
}
