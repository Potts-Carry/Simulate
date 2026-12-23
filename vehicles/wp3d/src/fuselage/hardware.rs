//! External NOAA WP-3D antennas, dorsal HF catenary wires, SATCOM fairing, fin UHF stub,
//! ventral blades, aft belly AVAPS dropsonde & AXBT launch chutes, pitot/AoA/TAT probes,
//! rotating anti-collision beacons, and static discharge wicks.

use glam::Vec3;

use super::windshield_spec::{
    fuselage_theta_for_wl, in_m, sculpted_fuselage_normal, sculpted_fuselage_point,
};
use crate::drawing::{VTAIL_CAP_WL_IN, bl_to_x, station_to_m, wl_to_z};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, aerofoil, fixed, glowing};
use crate::stations::{
    ANTIGLARE_MATTE_BLACK, BARE_ALUMINUM, INCONEL_EXHAUST, NOAA_WHITE, RADOME_GLOSS_BLACK,
    htail_surface_point, vtail_surface_point, wing_surface_point,
};

/// Builds all external antennas, dorsal HF wires, AVAPS chutes, air-data probes, beacons, and wicks.
pub(crate) fn hardware_prims() -> Vec<Wp3dMeshPrim> {
    vec![
        build_dorsal_hf_mast(),
        build_dorsal_hf_wires(),
        build_dorsal_antennas_and_satcom(),
        build_fin_uhf_antenna(),
        build_ventral_blades(),
        build_avaps_dropsonde_chutes(),
        build_air_data_probes(),
        build_dorsal_beacon(),
        build_ventral_beacon(),
        build_static_discharge_wicks(),
    ]
}

/// Radius of the dorsal HF wires, metres (assumed: an insulated wire about a quarter inch
/// across).
pub const HF_WIRE_RADIUS_M: f32 = 0.0032;

/// Head of the dorsal HF mast at `FS 337`.
fn hf_mast_head() -> Vec3 {
    station_to_m(337.0, 0.0, 227.5)
}

/// Both ends of the HF wire on `side`: the mast's spreader and the vertical fin tip.
fn hf_wire_ends(side: f32) -> [Vec3; 2] {
    [
        station_to_m(337.0 + 22.0 * side, side * 2.0, 226.5 - 2.0 * side),
        station_to_m(1171.0, side * 1.2, 397.0),
    ]
}

/// The mast of the twin dorsal HF wires at `FS 335`, with their spreaders and insulators.
fn build_dorsal_hf_mast() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    // Forward swept dorsal mast at FS 335.
    let base = sculpted_fuselage_point(331.0, 0.0) - Vec3::Z * 0.02;
    let top = hf_mast_head();
    let mast_rings = [
        aerofoil(base + Vec3::Y * 0.08, Vec3::NEG_Y * 0.16, Vec3::X * 0.022),
        aerofoil(top + Vec3::Y * 0.05, Vec3::NEG_Y * 0.10, Vec3::X * 0.015),
    ];
    mesh.loft(&mast_rings, true, Inside::Axis);

    for side in [-1.0_f32, 1.0] {
        let [p0, p1] = hf_wire_ends(side);
        // Short spreader bar & ceramic stand-off insulators at both ends.
        mesh.tube(top, p0, 0.003, 0.003, 8);
        mesh.ellipsoid(p0.lerp(p1, 0.025), Vec3::new(0.007, 0.030, 0.007), 10, 8);
        mesh.ellipsoid(p0.lerp(p1, 0.975), Vec3::new(0.007, 0.030, 0.007), 10, 8);
    }
    fixed(
        "/Wp3d/Hardware/DorsalHfWiresHardware",
        Wp3dPartRole::CabinExterior,
        ANTIGLARE_MATTE_BLACK,
        mesh,
    )
}

/// Iconic twin dorsal HF wire antennas running from the forward fuselage mast (`FS 335`)
/// to near the vertical fin tip (`FS 1171, WL 397`) with gentle catenary sag.
fn build_dorsal_hf_wires() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        let [p0, p1] = hf_wire_ends(side);
        let steps = 20_usize;
        let pts: Vec<Vec3> = (0..=steps)
            .map(|i| {
                let t = i as f32 / steps as f32;
                let sag = 4.0 * t * (1.0 - t) * 0.11;
                p0.lerp(p1, t) - Vec3::Z * sag
            })
            .collect();
        mesh.conduit(&pts, HF_WIRE_RADIUS_M, 6);
    }

    fixed(
        "/Wp3d/Hardware/DorsalHfWires",
        Wp3dPartRole::CabinExterior,
        ANTIGLARE_MATTE_BLACK,
        mesh,
    )
}

/// Dorsal SATCOM housing (`FS 780`), GPS teardrop dome (`FS 522`), and fwd/aft VHF blades.
fn build_dorsal_antennas_and_satcom() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();

    // Faceted white dorsal SATCOM housing (`FS 759..800`, `6.3 in` proud, `user_01`).
    let deck = |fs0: f32, fs1: f32, half: f32, wl: f32| -> Vec<Vec3> {
        [[fs0, -half], [fs1, -half], [fs1, half], [fs0, half]]
            .iter()
            .map(|&[fs, bl]| station_to_m(fs, bl, wl))
            .collect()
    };
    mesh.loft(
        &[
            deck(757.0, 802.0, 11.0, 215.6),
            deck(765.0, 795.0, 8.0, 224.0),
            deck(765.6, 794.4, 7.4, 224.3),
        ],
        true,
        Inside::Axis,
    );

    // Low GPS teardrop dome, seen in `ext_09` between FS 507 and FS 540.
    let gps_c = station_to_m(522.0, 0.0, 217.8);
    mesh.ellipsoid(gps_c, Vec3::new(in_m(5.0), in_m(9.5), in_m(5.2)), 18, 10);

    // Forward (`FS 300`, `14" H`) and aft (`FS 873`, `9" H`) swept white dorsal VHF blades.
    for &(fs, h_in, chord_in) in &[(300.0_f32, 14.0_f32, 11.0_f32), (873.0, 9.5, 6.5)] {
        add_swept_blade(&mut mesh, fs, 216.5, h_in, chord_in, 1.0);
    }

    fixed(
        "/Wp3d/Hardware/DorsalAntennasWhite",
        Wp3dPartRole::CabinExterior,
        NOAA_WHITE,
        mesh,
    )
}

/// Exact `6.62 in` fin-top UHF antenna stub atop the vertical fin cap (NASA Fig 2-2).
fn build_fin_uhf_antenna() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    let base = station_to_m(1198.0, 0.0, VTAIL_CAP_WL_IN - 1.6);
    let top = station_to_m(1199.0, 0.0, VTAIL_CAP_WL_IN + 6.62);
    let rings = [
        aerofoil(
            base + Vec3::Y * in_m(3.8),
            Vec3::NEG_Y * in_m(7.6),
            Vec3::X * in_m(0.85),
        ),
        aerofoil(
            top + Vec3::Y * in_m(1.8),
            Vec3::NEG_Y * in_m(3.6),
            Vec3::X * in_m(0.45),
        ),
    ];
    mesh.loft(&rings, true, Inside::Axis);
    fixed(
        "/Wp3d/Hardware/FinUhfAntenna",
        Wp3dPartRole::CabinExterior,
        NOAA_WHITE,
        mesh,
    )
}

/// Prominent swept black ventral blade directly aft of the LF radome (`FS 522`, visible in
/// `user_01` and `ext_14`) plus aft ventral ATC transponder / DME blades.
fn build_ventral_blades() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    add_swept_blade(&mut mesh, 522.0, 68.0, 29.0, 7.5, -1.0);
    add_swept_blade(&mut mesh, 648.0, 83.0, 6.5, 5.5, -1.0);
    add_swept_blade(&mut mesh, 792.0, 83.0, 7.0, 6.0, -1.0);
    fixed(
        "/Wp3d/Hardware/VentralBladeAntenna",
        Wp3dPartRole::CabinExterior,
        RADOME_GLOSS_BLACK,
        mesh,
    )
}

fn add_swept_blade(
    mesh: &mut MeshBuilder,
    fs_in: f32,
    base_wl: f32,
    height_in: f32,
    chord_in: f32,
    z_sign: f32,
) {
    let root = station_to_m(fs_in, 0.0, base_wl);
    let tip = station_to_m(fs_in + height_in * 0.42, 0.0, base_wl + z_sign * height_in);
    let c0 = in_m(chord_in);
    let c1 = c0 * 0.48;
    let t0 = c0 * 0.09;
    let t1 = c1 * 0.08;
    let rings = [
        aerofoil(root + Vec3::Y * (0.5 * c0), Vec3::NEG_Y * c0, Vec3::X * t0),
        aerofoil(tip + Vec3::Y * (0.5 * c1), Vec3::NEG_Y * c1, Vec3::X * t1),
    ];
    mesh.loft(&rings, true, Inside::Axis);
}

/// Aft starboard-belly AVAPS GPS Dropsonde & AXBT ejector chute fairings (`FS 815..845, BL +22"`).
fn build_avaps_dropsonde_chutes() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    for &fs in &[822.0_f32, 838.0_f32] {
        let th = std::f32::consts::PI - (22.0_f32 / 68.0).asin();
        let skin = sculpted_fuselage_point(fs, th);
        let out = sculpted_fuselage_normal(fs, th);
        // Aerodynamic blister scoop + 45-degree aft-canted launch chute sleeve.
        let sleeve_dir = (out * 0.72 - Vec3::Y * 0.69).normalize_or(Vec3::NEG_Z);
        mesh.ellipsoid(
            skin + out * 0.018,
            Vec3::new(in_m(4.2), in_m(7.8), in_m(2.8)),
            16,
            10,
        );
        mesh.tube(
            skin - sleeve_dir * 0.03,
            skin + sleeve_dir * 0.085,
            in_m(2.5),
            in_m(2.3),
            18,
        );
    }
    // Flush starboard APU exhaust louver grille (`FS 300, BL +58", WL 115"`).
    let apu_th = fuselage_theta_for_wl(300.0, 115.0, 1.0);
    let apu_p = sculpted_fuselage_point(300.0, apu_th);
    let apu_n = sculpted_fuselage_normal(300.0, apu_th);
    let apu_up = Vec3::Y.cross(apu_n).normalize_or(Vec3::Z);
    mesh.casting(
        apu_p + apu_n * 0.005,
        Vec3::Y * 0.14,
        apu_up * 0.095,
        apu_n * 0.008,
        0.014,
    );
    fixed(
        "/Wp3d/Hardware/AvapsBellyChutesHardware",
        Wp3dPartRole::CabinExterior,
        INCONEL_EXHAUST,
        mesh,
    )
}

/// Dual L-shaped heated pitot masts, dual AoA vanes, and dual Rosemount TAT probes.
fn build_air_data_probes() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        // Heated pitot-static L-mast in the cheatline (FS 247, WL 146, `user_01`).
        let p_th = fuselage_theta_for_wl(247.0, 146.0, side);
        let p_base = sculpted_fuselage_point(247.0, p_th);
        let p_n = sculpted_fuselage_normal(247.0, p_th);
        let p_elbow = p_base + p_n * 0.145 - Vec3::Y * 0.025;
        let p_tip = p_elbow + Vec3::Y * 0.24;
        mesh.tube(p_base - p_n * 0.01, p_elbow, 0.014, 0.010, 10);
        mesh.tube(p_elbow - Vec3::Y * 0.02, p_tip, 0.010, 0.0055, 12);
        mesh.casting(
            p_base + p_n * 0.004,
            Vec3::Y * 0.04,
            Vec3::Z * 0.03,
            p_n * 0.005,
            0.006,
        );

        // Angle-of-Attack (AoA) vane & base plate (FS 218, WL 144).
        let a_th = fuselage_theta_for_wl(218.0, 144.0, side);
        let a_base = sculpted_fuselage_point(218.0, a_th);
        let a_n = sculpted_fuselage_normal(218.0, a_th);
        mesh.tube(a_base - a_n * 0.005, a_base + a_n * 0.015, 0.036, 0.034, 16);
        let vane_root = a_base + a_n * 0.012;
        let vane_tip = vane_root + a_n * 0.095 - Vec3::Y * 0.02;
        let v_rings = [
            aerofoil(
                vane_root + Vec3::Y * 0.025,
                Vec3::NEG_Y * 0.065,
                Vec3::Z * 0.004,
            ),
            aerofoil(
                vane_tip + Vec3::Y * 0.018,
                Vec3::NEG_Y * 0.048,
                Vec3::Z * 0.003,
            ),
        ];
        mesh.loft(&v_rings, true, Inside::Axis);

        // Rosemount Total Air Temperature (TAT) probe (FS 248, WL 125).
        let t_th = fuselage_theta_for_wl(248.0, 125.0, side);
        let t_base = sculpted_fuselage_point(248.0, t_th);
        let t_n = sculpted_fuselage_normal(248.0, t_th);
        let t_head = t_base + t_n * 0.085;
        mesh.tube(t_base - t_n * 0.005, t_head, 0.016, 0.014, 12);
        mesh.tube(
            t_head - Vec3::Y * 0.04,
            t_head + Vec3::Y * 0.055,
            0.018,
            0.016,
            14,
        );
    }

    fixed(
        "/Wp3d/Hardware/AirDataProbesHardware",
        Wp3dPartRole::CabinExterior,
        BARE_ALUMINUM,
        mesh,
    )
}

/// Dorsal beacon at `FS 831`, just aft of the SATCOM housing (`user_01`).
fn build_dorsal_beacon() -> Wp3dMeshPrim {
    build_rotating_beacon("/Wp3d/Hardware/BeaconDorsal", 831.0, 217.8, 1.0)
}

fn build_ventral_beacon() -> Wp3dMeshPrim {
    build_rotating_beacon("/Wp3d/Hardware/BeaconVentral", 725.0, 82.0, -1.0)
}

fn build_rotating_beacon(path: &str, fs_in: f32, wl_in: f32, z_sign: f32) -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    let base = station_to_m(fs_in, 0.0, wl_in);
    let dir = Vec3::Z * z_sign;
    mesh.tube(base - dir * 0.012, base + dir * 0.028, 0.058, 0.052, 20);
    mesh.ellipsoid(base + dir * 0.055, Vec3::new(0.048, 0.048, 0.058), 18, 12);
    fixed(
        path,
        Wp3dPartRole::BeaconLight,
        glowing([0.88, 0.04, 0.03], [2.4, 0.10, 0.06]),
        mesh,
    )
}

/// Slender trailing-edge static discharge wicks on wingtips, H-tail tips, and vertical fin.
fn build_static_discharge_wicks() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        // Wingtip static discharge wicks (3 per wingtip).
        for &bl in &[591.5_f32, 594.5, 596.8] {
            let te = wing_surface_point(side * bl_to_x(bl), 0.99, true);
            mesh.tube(te, te - Vec3::Y * 0.20, 0.0045, 0.0020, 6);
        }
        // Horizontal stabilizer tip static wicks (2 per tip).
        for &bl in &[253.0_f32, 256.0] {
            let te = htail_surface_point(side * bl_to_x(bl), 0.99, true);
            mesh.tube(te, te - Vec3::Y * 0.16, 0.0040, 0.0018, 6);
        }
    }
    // Vertical fin upper cap trailing-edge static wicks.
    for &wl in &[411.0_f32, 415.5, 418.8] {
        let te = vtail_surface_point(wl_to_z(wl), 0.99, 1.0);
        let p = Vec3::new(0.0, te.y, te.z);
        mesh.tube(p, p - Vec3::Y * 0.17, 0.0040, 0.0018, 6);
    }
    fixed(
        "/Wp3d/Hardware/StaticWicksHardware",
        Wp3dPartRole::CabinExterior,
        ANTIGLARE_MATTE_BLACK,
        mesh,
    )
}
