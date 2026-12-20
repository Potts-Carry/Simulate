//! Detailed P-38G nose armament (20 mm Hispano AN-M2 cannon + 4x .50 cal AN/M2
//! Brownings with perforated cooling jackets, recessed hollow muzzles, streamlined
//! blast-tube fairings, nose gun-bay Dzus fasteners, recessed shell ejection chutes,
//! and airfoil-section aerial masts).

use std::f32::consts::PI;

use glam::Vec3;

use crate::airframe::keel_z_at;
use crate::drawing::fs_to_y;
use crate::gondola::gondola_point;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, aerofoil, fixed};
use crate::stations::{BRASS_SHELL, GUNMETAL, NEUTRAL_GRAY, OLIVE_DRAB, PANEL_BLACK};

/// Inner .50s, starboard then port: staggered, standing above the nose cap.
const INNER_MG_MUZZLES: [Vec3; 2] = [Vec3::new(0.116, 3.42, 0.21), Vec3::new(-0.116, 3.28, 0.21)];
/// Outer .50s: recessed in their blast ports in the nose's upper sides.
const OUTER_MG_MUZZLES: [Vec3; 2] = [
    Vec3::new(0.2475, 2.89, 0.108),
    Vec3::new(-0.2475, 2.89, 0.108),
];
/// The 20 mm Hispano AN-M2 cannon on the centreline below the inner pair.
const CANNON_MUZZLE: Vec3 = Vec3::new(0.0, 3.52, 0.036);

pub(super) fn build_nose_armament(prims: &mut Vec<P38MeshPrim>) {
    let mut guns = MeshBuilder::new();
    let mut troughs = MeshBuilder::new();
    let mut fasteners = MeshBuilder::new();

    build_hispano_cannon(&mut guns, &mut troughs);
    for tip in INNER_MG_MUZZLES.into_iter().chain(OUTER_MG_MUZZLES) {
        build_browning_fifty(&mut guns, &mut troughs, tip);
    }
    build_gun_bay_fasteners(&mut fasteners);

    prims.push(fixed(
        "/P38g/Gondola/NoseArmament",
        P38PartRole::CabinExterior,
        GUNMETAL,
        guns,
    ));
    prims.push(fixed(
        "/P38g/Gondola/GunBlastTroughs",
        P38PartRole::CabinExterior,
        PANEL_BLACK,
        troughs,
    ));
    prims.push(fixed(
        "/P38g/Gondola/GunBayFasteners",
        P38PartRole::CabinExterior,
        GUNMETAL,
        fasteners,
    ));
    build_shell_chutes(prims);
    build_nose_gun_camera(prims);
    build_aerial_masts(prims);
}

/// 16 mm G.S.A.P. nose gun-camera aperture below the 20 mm Hispano AN-M2 cannon.
/// Early P-38F and P-38G-13-LO aircraft carried the gun camera in the lower central nose
/// cap before later blocks relocated it to the left wing pylon to escape cannon recoil;
/// exact bezel diameter and vertical station below the cannon bore are visual estimates.
fn build_nose_gun_camera(prims: &mut Vec<P38MeshPrim>) {
    // Seated cleanly flush on the curved forward nose cap directly below the 20 mm Hispano
    // cannon (`CANNON_MUZZLE.z = +0.036`), extending back into the nose skin so the entire
    // machined bezel ring and coated optical lens sit proud of the nose loft with zero gap.
    let axis = Vec3::new(0.0, 0.0, -0.105);
    let y_front = 3.532_f32;
    let mut bezel = MeshBuilder::new();
    let mut bore = MeshBuilder::new();
    let mut lens = MeshBuilder::new();

    bezel.revolve(
        axis,
        Vec3::Y,
        &[
            [y_front - 0.055, 0.028],
            [y_front - 0.004, 0.027],
            [y_front + 0.004, 0.025],
            [y_front + 0.005, 0.019],
            [y_front - 0.004, 0.018],
            [y_front - 0.030, 0.017],
        ],
        22,
    );
    bore.revolve(
        axis,
        Vec3::Y,
        &[[y_front - 0.028, 0.017], [y_front - 0.028, 0.0]],
        16,
    );
    lens.revolve(
        axis,
        Vec3::Y,
        &[
            [y_front - 0.004, 0.018],
            [y_front, 0.013],
            [y_front + 0.002, 0.0],
        ],
        18,
    );

    let lens_mat = crate::mesh::P38Material {
        diffuse_rgb: [0.18, 0.28, 0.34],
        emissive_rgb: [0.01, 0.02, 0.03],
        metallic: 0.14,
        roughness: 0.05,
        opacity: 0.72,
    };
    prims.push(fixed(
        "/P38g/Gondola/GunCameraBezel",
        P38PartRole::CabinExterior,
        GUNMETAL,
        bezel,
    ));
    prims.push(fixed(
        "/P38g/Gondola/GunCameraBore",
        P38PartRole::CabinExterior,
        PANEL_BLACK,
        bore,
    ));
    prims.push(fixed(
        "/P38g/Gondola/GunCameraLens",
        P38PartRole::CabinExterior,
        lens_mat,
        lens,
    ));
}

fn build_hispano_cannon(guns: &mut MeshBuilder, troughs: &mut MeshBuilder) {
    let tip = CANNON_MUZZLE;
    let axis = Vec3::new(tip.x, 0.0, tip.z);
    // Stepped barrel, recoil spring sleeve, muzzle collar, and chamfered hollow muzzle lip.
    guns.revolve(
        axis,
        Vec3::Y,
        &[
            [tip.y - 0.72, 0.030],
            [tip.y - 0.42, 0.029],
            [tip.y - 0.41, 0.024],
            [tip.y - 0.11, 0.021],
            [tip.y - 0.10, 0.027],
            [tip.y - 0.032, 0.026],
            [tip.y - 0.030, 0.023],
            [tip.y - 0.004, 0.022],
            [tip.y, 0.018],
            [tip.y, 0.0115],
            [tip.y - 0.045, 0.0115],
        ],
        24,
    );
    // Recessed dark bore interior so head-on closeups show a real hollow 20 mm muzzle.
    troughs.revolve(
        axis,
        Vec3::Y,
        &[[tip.y - 0.042, 0.0112], [tip.y - 0.042, 0.0]],
        18,
    );
    // Streamlined blast-tube collar fairing seated into the nose cap skin.
    troughs.revolve(
        axis,
        Vec3::Y,
        &[
            [tip.y - 0.56, 0.040],
            [tip.y - 0.30, 0.036],
            [tip.y - 0.22, 0.034],
            [tip.y - 0.21, 0.029],
            [tip.y - 0.38, 0.029],
        ],
        20,
    );
    // Recoil sleeve clamping bands.
    for dy in [0.16_f32, 0.22, 0.28] {
        guns.tube(
            tip - Vec3::Y * (dy + 0.014),
            tip - Vec3::Y * dy,
            0.0265,
            0.0265,
            18,
        );
    }
}

fn build_browning_fifty(guns: &mut MeshBuilder, troughs: &mut MeshBuilder, tip: Vec3) {
    let axis = Vec3::new(tip.x, 0.0, tip.z);
    // Perforated cooling jacket + stepped barrel + chamfered hollow .50 cal muzzle.
    guns.revolve(
        axis,
        Vec3::Y,
        &[
            [tip.y - 0.74, 0.022],
            [tip.y - 0.14, 0.021],
            [tip.y - 0.135, 0.0175],
            [tip.y - 0.020, 0.0165],
            [tip.y - 0.018, 0.0185],
            [tip.y - 0.003, 0.018],
            [tip.y, 0.0145],
            [tip.y, 0.0072],
            [tip.y - 0.040, 0.0072],
        ],
        20,
    );
    troughs.revolve(
        axis,
        Vec3::Y,
        &[[tip.y - 0.038, 0.0070], [tip.y - 0.038, 0.0]],
        14,
    );
    // Annular machined jacket cooling ribs between ports.
    for step in 0..5_u32 {
        let y0 = tip.y - 0.17 - step as f32 * 0.042;
        guns.tube(
            Vec3::new(tip.x, y0 - 0.012, tip.z),
            Vec3::new(tip.x, y0, tip.z),
            0.0235,
            0.0235,
            16,
        );
    }
    // Recessed blast-port fairing collar blended into the nose skin.
    troughs.revolve(
        axis,
        Vec3::Y,
        &[
            [tip.y - 0.54, 0.033],
            [tip.y - 0.34, 0.031],
            [tip.y - 0.27, 0.029],
            [tip.y - 0.26, 0.024],
            [tip.y - 0.42, 0.024],
        ],
        18,
    );
}

fn build_gun_bay_fasteners(mesh: &mut MeshBuilder) {
    // Central nose gun-bay piano hinge ridge from FS 18 to FS 58.
    let hinge_pts: Vec<Vec3> = (0..=8)
        .map(|i| {
            let fs = 18.0 + (58.0 - 18.0) * (i as f32 / 8.0);
            gondola_point(fs_to_y(fs), 0.0) + Vec3::Z * 0.0035
        })
        .collect();
    for pair in hinge_pts.windows(2) {
        let [a, b] = pair else { continue };
        mesh.tube(*a, *b, 0.0042, 0.0042, 8);
    }
    // Dzus quarter-turn fastener heads along the port & starboard gun-bay door seams.
    for side in [-1.0_f32, 1.0] {
        for i in 0..=7_u32 {
            let fs = 19.0 + (56.0 - 19.0) * (i as f32 / 7.0);
            let y = fs_to_y(fs);
            let theta = side * 0.44 * PI;
            let p = gondola_point(y, theta);
            let p_dn = gondola_point(y, theta + side * 0.04);
            let p_aft = gondola_point(y - 0.03, theta);
            let n = ((p_dn - p).cross(p_aft - p) * side).normalize_or(Vec3::Z);
            mesh.tube(p - n * 0.001, p + n * 0.0022, 0.0055, 0.0050, 8);
        }
    }
    // Nose-cap parting ring fasteners around FS 17.
    let y_cap = fs_to_y(17.0);
    for i in 0..10_u32 {
        let theta = -0.45 * PI + (i as f32 / 9.0) * (0.90 * PI);
        let p = gondola_point(y_cap, theta);
        let n = (p - Vec3::new(0.0, y_cap, 0.0)).normalize_or(Vec3::Z);
        mesh.tube(p - n * 0.001, p + n * 0.0020, 0.0050, 0.0045, 8);
    }
}

fn build_shell_chutes(prims: &mut Vec<P38MeshPrim>) {
    let mut lips = MeshBuilder::new();
    let mut throats = MeshBuilder::new();
    let mut guides = MeshBuilder::new();

    for (cx, cy) in [
        (-0.18_f32, 2.48_f32),
        (-0.09, 2.42),
        (0.0, 2.36),
        (0.09, 2.42),
        (0.18, 2.48),
    ] {
        let z = keel_z_at(cx, cy);
        // Thin streamlined sheet-metal ejection chute lip flush against the lower nose skin.
        lips.slab(
            Vec3::new(cx, cy + 0.056, z - 0.008),
            Vec3::X * 0.020,
            Vec3::Y * 0.010,
            Vec3::Z * 0.011,
        );
        for sx in [-0.018_f32, 0.018] {
            lips.slab(
                Vec3::new(cx + sx, cy, z - 0.006),
                Vec3::X * 0.003,
                Vec3::Y * 0.058,
                Vec3::Z * 0.010,
            );
        }
        // Dark recessed chute opening throat.
        throats.cuboid(
            Vec3::new(cx - 0.015, cy - 0.052, z - 0.012),
            Vec3::new(cx + 0.015, cy + 0.048, z + 0.016),
        );
        // Subtle brass ejection deflector baffle tucked inside the throat.
        guides.slab(
            Vec3::new(cx, cy - 0.028, z - 0.004),
            Vec3::X * 0.013,
            Vec3::Y * 0.016,
            Vec3::Z * 0.0025,
        );
    }

    prims.push(fixed(
        "/P38g/Gondola/ShellChuteLips",
        P38PartRole::CabinExterior,
        NEUTRAL_GRAY,
        lips,
    ));
    prims.push(fixed(
        "/P38g/Gondola/ShellChuteThroats",
        P38PartRole::CabinExterior,
        PANEL_BLACK,
        throats,
    ));
    prims.push(fixed(
        "/P38g/Gondola/ShellEjectionChutes",
        P38PartRole::CabinExterior,
        BRASS_SHELL,
        guides,
    ));
}

fn build_aerial_masts(prims: &mut Vec<P38MeshPrim>) {
    let mut masts = MeshBuilder::new();
    let mut bases = MeshBuilder::new();
    add_nose_aerial_mast(&mut masts, &mut bases);
    add_dorsal_and_fin_masts(&mut masts, &mut bases);
    prims.push(fixed(
        "/P38g/Gondola/AerialMasts",
        P38PartRole::CabinExterior,
        OLIVE_DRAB,
        masts,
    ));
    prims.push(fixed(
        "/P38g/Gondola/AerialMastBases",
        P38PartRole::CabinExterior,
        PANEL_BLACK,
        bases,
    ));
}

fn add_nose_aerial_mast(masts: &mut MeshBuilder, bases: &mut MeshBuilder) {
    let nose_base_z = keel_z_at(0.0, 2.70);
    let nose_sections: Vec<Vec<Vec3>> = [
        (0.0_f32, 0.070_f32, 0.009_f32),
        (-0.14, 0.054, 0.007),
        (-0.30, 0.036, 0.0045),
    ]
    .into_iter()
    .map(|(dz, chord, half_t)| {
        let y_le = 2.72 + dz * 0.42;
        aerofoil(
            Vec3::new(0.0, y_le, nose_base_z + 0.01 + dz),
            Vec3::new(0.0, -chord, 0.0),
            Vec3::new(half_t, 0.0, 0.0),
        )
    })
    .collect();
    masts.loft(&nose_sections, true, Inside::Axis);
    bases.ellipsoid(
        Vec3::new(0.0, 2.69, nose_base_z),
        Vec3::new(0.020, 0.055, 0.014),
        12,
        6,
    );
}

fn add_dorsal_and_fin_masts(masts: &mut MeshBuilder, bases: &mut MeshBuilder) {
    let spine_y = fs_to_y(178.0);
    let spine_z = gondola_point(spine_y, 0.0).z;
    let dorsal_sections: Vec<Vec<Vec3>> = [
        (0.0_f32, 0.115_f32, 0.011_f32),
        (0.18, 0.088, 0.0085),
        (0.36, 0.056, 0.0055),
        (0.46, 0.036, 0.0040),
    ]
    .into_iter()
    .map(|(dz, chord, half_t)| {
        let y_le = spine_y + 0.05 - dz * 0.16;
        aerofoil(
            Vec3::new(0.0, y_le, spine_z - 0.01 + dz),
            Vec3::new(0.0, -chord, 0.0),
            Vec3::new(half_t, 0.0, 0.0),
        )
    })
    .collect();
    masts.loft(&dorsal_sections, true, Inside::Axis);
    bases.ellipsoid(
        Vec3::new(0.0, spine_y, spine_z + 0.004),
        Vec3::new(0.024, 0.075, 0.018),
        14,
        6,
    );
    let tip = Vec3::new(0.0, spine_y - 0.04, spine_z + 0.44);
    for step in 0..2_u32 {
        let dy = step as f32 * 0.012;
        bases.tube(
            tip - Vec3::Y * (dy + 0.008),
            tip - Vec3::Y * dy,
            0.007,
            0.007,
            10,
        );
    }
    for side in [-1.0_f32, 1.0] {
        let bx = side * crate::stations::BOOM_X;
        let p = Vec3::new(bx, -7.12, 1.80);
        bases.tube(p, p + Vec3::new(0.0, 0.01, 0.045), 0.0055, 0.0035, 8);
    }
}
