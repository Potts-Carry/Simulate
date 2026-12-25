//! Iconic NOAA WP-3D radar radomes: Lower Fuselage (LF) C-Band two-tone belly radome
//! (`FS 327..473`, forward satin silver-grey erosion cap + aft gloss black dielectric shell),
//! Tail Doppler Radar (TDR) X-Band cylindrical-ogive tail cone (`FS 1240..1441`), and
//! nose C-band radome hinge seam, latches, and lightning diverter strips.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use super::windshield_spec::{
    TDR_COLLAR_FS, nose_radome_aft_fs, sculpted_fuselage_normal, sculpted_fuselage_point,
};
use crate::drawing::{
    LF_RADOME_BOTTOM_WL_IN, LF_RADOME_FS_IN, LF_RADOME_HALF_HEIGHT_IN, LF_RADOME_HALF_WIDTH_IN,
    TDR_CENTER_WL_IN, WP3D_TDR_TIP_FS_IN, fs_to_y, station_to_m, wl_to_z,
};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, fixed};
use crate::stations::{
    BARE_ALUMINUM, LF_SILVER_CAP, NOAA_GULL_GREY, NOAA_WHITE, RADOME_GLOSS_BLACK,
};

/// Builds all WP-3D radar radomes and radome service hardware.
pub(crate) fn radome_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(6);
    prims.push(build_nose_radome_hardware());
    prims.extend(build_lf_belly_radome());
    prims.extend(build_tdr_tail_cone());
    prims
}

fn build_nose_radome_hardware() -> Wp3dMeshPrim {
    let mut mesh = MeshBuilder::new();
    let segs = 48_usize;
    let mut seam_pts: Vec<Vec3> = (0..=segs)
        .map(|i| {
            let th = -PI + TAU * i as f32 / segs as f32;
            let p = sculpted_fuselage_point(nose_radome_aft_fs(th), th);
            let n = sculpted_fuselage_normal(nose_radome_aft_fs(th), th);
            p + n * 0.002
        })
        .collect();
    if let Some(&first) = seam_pts.first() {
        seam_pts.push(first);
    }
    mesh.conduit(&seam_pts, 0.0045, 8);

    for th in [-0.72 * PI, -0.35 * PI, 0.35 * PI, 0.72 * PI] {
        let p = sculpted_fuselage_point(nose_radome_aft_fs(th), th);
        let n = sculpted_fuselage_normal(nose_radome_aft_fs(th), th);
        let tan = Vec3::Y.cross(n).normalize_or(Vec3::Z);
        mesh.casting(
            p + n * 0.006,
            Vec3::Y * 0.045,
            tan * 0.018,
            n * 0.007,
            0.004,
        );
    }

    for th in [-0.62 * PI, -0.22 * PI, 0.22 * PI, 0.62 * PI] {
        let strip: Vec<Vec3> = (0..=10)
            .map(|i| {
                let fs = 114.0 + (nose_radome_aft_fs(th) - 114.0) * (i as f32 / 10.0);
                let p = sculpted_fuselage_point(fs, th);
                let n = sculpted_fuselage_normal(fs, th);
                p + n * 0.003
            })
            .collect();
        mesh.conduit(&strip, 0.0032, 6);
    }

    fixed(
        "/Wp3d/Radome/NoseRadomeHardware",
        Wp3dPartRole::CabinExterior,
        BARE_ALUMINUM,
        mesh,
    )
}

/// Station of the flat paint break between the silver nose cap and the black dielectric shell,
/// traced onto the dome from `user_01` (nine points within 6 in of one station).
const LF_PAINT_BREAK_FS_IN: f32 = 352.0;

fn lf_dome_centre_wl() -> f32 {
    LF_RADOME_BOTTOM_WL_IN + LF_RADOME_HALF_HEIGHT_IN
}

fn lf_dome_point(s: f32, a: f32) -> Vec3 {
    let (fs_fore, fs_aft) = LF_RADOME_FS_IN;
    let s_c = s.clamp(-1.0, 1.0);
    let radial = (1.0 - s_c * s_c).max(0.0).sqrt();
    let (sa, ca) = a.sin_cos();
    station_to_m(
        0.5 * (fs_fore + fs_aft) + 0.5 * (fs_aft - fs_fore) * s_c,
        LF_RADOME_HALF_WIDTH_IN * radial * ca,
        lf_dome_centre_wl() + LF_RADOME_HALF_HEIGHT_IN * radial * sa,
    )
}

/// Lower Fuselage (LF) C-Band surveillance radome: a deep ellipsoid with a satin silver nose
/// cap and gloss black dielectric shell, modelled at its gear-down height, hung from the belly
/// on a rounded fairing with the black aft equipment box behind it.
fn build_lf_belly_radome() -> [Wp3dMeshPrim; 4] {
    let (fs_fore, fs_aft) = LF_RADOME_FS_IN;
    let fs_mid = 0.5 * (fs_fore + fs_aft);
    let segs = 72_usize;
    let split_s = (LF_PAINT_BREAK_FS_IN - fs_mid) / (0.5 * (fs_aft - fs_fore));
    let split_angle = (-split_s).acos();
    let centre = station_to_m(fs_mid, 0.0, lf_dome_centre_wl());
    // Rings at equal angles along the ellipsoid keep both rounded ends smooth.
    let rings = |a0: f32, a1: f32, steps: usize| -> Vec<Vec<Vec3>> {
        (0..=steps)
            .map(|i| {
                let s = -(a0 + (a1 - a0) * i as f32 / steps as f32).cos();
                (0..segs)
                    .map(|j| lf_dome_point(s, TAU * j as f32 / segs as f32))
                    .collect()
            })
            .collect()
    };
    let mut fwd_cap = MeshBuilder::new();
    fwd_cap.loft(&rings(0.0, split_angle, 16), false, Inside::Point(centre));
    let mut aft_shell = MeshBuilder::new();
    aft_shell.loft(&rings(split_angle, PI, 34), false, Inside::Point(centre));

    [
        fixed(
            "/Wp3d/Radome/LfBellyForwardCap",
            Wp3dPartRole::CabinExterior,
            LF_SILVER_CAP,
            fwd_cap,
        ),
        fixed(
            "/Wp3d/Radome/LfBellyAftShell",
            Wp3dPartRole::CabinExterior,
            RADOME_GLOSS_BLACK,
            aft_shell,
        ),
        build_lf_belly_fairing(),
        build_lf_aft_box(),
    ]
}

/// Belly fairing over the radome: rounded in plan at the front, square where it meets the box.
fn build_lf_belly_fairing() -> Wp3dMeshPrim {
    let mut fairing = MeshBuilder::new();
    let (fs_nose, fs_aft, half_w) = (330.0_f32, 477.0_f32, 23.0_f32);
    // One side of the plan outline, nose to square aft corner.
    let mut half: Vec<[f32; 2]> = (0..=12)
        .map(|i| {
            let a = 0.5 * PI * i as f32 / 12.0;
            [fs_nose + 30.0 * (1.0 - a.cos()), half_w * a.sin()]
        })
        .collect();
    half.extend([[400.0, half_w], [440.0, half_w], [fs_aft, half_w]]);
    let outline: Vec<[f32; 2]> = half
        .iter()
        .map(|&[fs, bl]| [fs, -bl])
        .chain(half.iter().rev().map(|&[fs, bl]| [fs, bl]))
        .collect();
    let bottom_wl = |fs: f32| 75.0 - 10.0 * ((fs - fs_nose) / (fs_aft - fs_nose)).clamp(0.0, 1.0);
    let ring = |inset: f32, drop: f32| -> Vec<Vec3> {
        outline
            .iter()
            .map(|&[fs, bl]| {
                let fs_in = fs + inset * if fs < 400.0 { 1.0 } else { -1.0 };
                let bl_in = bl * (1.0 - inset / half_w);
                let belly = 150.0 - (68.0_f32 * 68.0 - bl_in * bl_in).max(0.0).sqrt();
                let wl = if drop <= 0.0 {
                    belly + 3.0
                } else {
                    bottom_wl(fs) + 1.0 - drop
                };
                station_to_m(fs_in, bl_in, wl)
            })
            .collect()
    };
    let rings = [
        ring(0.0, 0.0),
        ring(0.0, 0.1),
        ring(0.35, 0.65),
        ring(1.2, 1.0),
    ];
    let inside = Inside::Point(station_to_m(410.0, 0.0, 77.0));
    fairing.loft(&rings, false, inside);
    if let Some(base) = rings.last() {
        fairing.polygon(base, Vec3::NEG_Z);
    }
    fixed(
        "/Wp3d/Radome/LfBellyCollar",
        Wp3dPartRole::CabinExterior,
        NOAA_GULL_GREY,
        fairing,
    )
}

/// Flat-sided black equipment box aft of the fairing (`FS 477..538`), carrying the blade antenna.
fn build_lf_aft_box() -> Wp3dMeshPrim {
    let mut hull = MeshBuilder::new();
    let half_w = 16.0_f32;
    let section = |fs: f32, bottom: f32| -> Vec<Vec3> {
        [
            [-half_w, 86.5],
            [half_w, 86.5],
            [half_w, bottom + 1.2],
            [half_w - 1.2, bottom],
            [1.2 - half_w, bottom],
            [-half_w, bottom + 1.2],
        ]
        .iter()
        .map(|&[bl, wl]| station_to_m(fs, bl, wl))
        .collect()
    };
    hull.loft(
        &[
            section(475.5, 64.4),
            section(476.5, 64.0),
            section(538.0, 69.0),
        ],
        true,
        Inside::Axis,
    );
    fixed(
        "/Wp3d/Radome/LfAftEquipmentBox",
        Wp3dPartRole::CabinExterior,
        RADOME_GLOSS_BLACK,
        hull,
    )
}

/// Tail Doppler Radar (TDR) X-Band cylindrical-ogive white tail cone (`FS 1240..1441`).
fn build_tdr_tail_cone() -> [Wp3dMeshPrim; 2] {
    let mut cone = MeshBuilder::new();
    let segs = 48_usize;
    let stations = [
        TDR_COLLAR_FS,
        1255.0,
        1280.0,
        1310.0,
        1340.0,
        1365.0,
        1378.0,
        1390.0,
        1402.0,
        1413.0,
        1423.0,
        1431.0,
        1436.5,
        1439.6,
        WP3D_TDR_TIP_FS_IN,
    ];
    let rings: Vec<Vec<Vec3>> = stations
        .iter()
        .map(|&fs| {
            (0..segs)
                .map(|j| sculpted_fuselage_point(fs, -PI + TAU * j as f32 / segs as f32))
                .collect()
        })
        .collect();
    let inner_ref = Vec3::new(0.0, fs_to_y(1320.0), wl_to_z(TDR_CENTER_WL_IN));
    cone.loft(&rings, false, Inside::Point(inner_ref));
    if let Some(first) = rings.first() {
        cone.polygon(first, Vec3::Y);
    }
    [
        fixed(
            "/Wp3d/Radome/TdrTailCone",
            Wp3dPartRole::CabinExterior,
            NOAA_WHITE,
            cone,
        ),
        build_tdr_collar_hardware(segs),
    ]
}

fn build_tdr_collar_hardware(segs: usize) -> Wp3dMeshPrim {
    let mut hw = MeshBuilder::new();
    let ring: Vec<Vec3> = (0..=segs)
        .map(|j| {
            let th = -PI + TAU * j as f32 / segs as f32;
            sculpted_fuselage_point(TDR_COLLAR_FS, th)
        })
        .collect();
    hw.conduit(&ring, 0.005, 8);
    fixed(
        "/Wp3d/Radome/TdrCollarHardware",
        Wp3dPartRole::CabinExterior,
        BARE_ALUMINUM,
        hw,
    )
}
