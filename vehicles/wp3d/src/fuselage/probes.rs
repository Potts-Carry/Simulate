//! Iconic NOAA WP-3D external scientific probes and underwing research pods:
//! - Starboard-offset nose turbulence gust probe ("Barber Pole"), longer on `N43RF`
//! - Port wingtip gust / aerosol sampling probe ("Barber Pole", PORT ONLY, `BL -596"`, `WL 138"`)
//! - Underwing cloud-physics twin-strut pylon & 3x PMS/DMT optical array canisters (`BL -527"`)
//! - Starboard inboard wing-root SFMR microwave radiometer pod (`BL +86"`, `WL 62"`, `N42RF` only)
//! - Square-cut box pod under the port wing root (`BL -82"`, `N43RF` only)
//!
//! Which airframe carries which part is decided by [`crate::Wp3dLivery::carries`].

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use super::windshield_spec::{fuselage_half_width_m, in_m};
use crate::drawing::{
    INCH_M, NOSE_GUST_PROBE_IN, NOSE_GUST_PROBE_N42RF_TIP_FS_IN, PORT_ROOT_POD_IN,
    PORT_WINGTIP_PROBE_IN, bl_to_x, fs_to_y, station_to_m, wl_to_z,
};
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim, Wp3dPartRole, aerofoil, fixed};
use crate::stations::{
    BARE_ALUMINUM, GUST_PROBE_RED, NOAA_GULL_GREY, NOAA_WHITE, RADOME_GLOSS_BLACK,
    wing_surface_point,
};

/// Builds the starboard nose gust probe, port wingtip probe, cloud-physics pylon, and SFMR pod.
pub(crate) fn probe_and_pod_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(16);
    prims.extend(build_starboard_nose_gust_probe());
    prims.extend(build_port_wingtip_gust_probe());
    prims.extend(build_port_cloud_physics_pylon());
    prims.extend(build_sfmr_radiometer_pod());
    prims.push(build_port_root_pod());
    prims
}

/// Starboard-offset nose gust probe (`BL +50"`, `WL 150"`). Both airframes share the boom back to
/// the end of `N42RF`'s; `N43RF` carries a further length ahead of it.
fn build_starboard_nose_gust_probe() -> [Wp3dMeshPrim; 8] {
    let [root_fs, long_tip_fs, bl, wl] = NOSE_GUST_PROBE_IN;
    let short_tip_fs = NOSE_GUST_PROBE_N42RF_TIP_FS_IN;
    let [long_end_fs, short_end_fs] = [long_tip_fs, short_tip_fs].map(|fs| fs + NOSE_TIP_LEN_IN);
    let [r_root, r_end] = [3.4, 2.1].map(in_m);
    let along = (short_end_fs - root_fs) / (long_end_fs - root_fs);
    let r_short = r_root + (r_end - r_root) * along;
    let (red, white) = build_barber_pole_boom(bl, wl, root_fs, short_end_fs, r_root, r_short, 23);
    let (red_ahead, white_ahead) =
        build_barber_pole_boom(bl, wl, short_end_fs, long_end_fs, r_short, r_end, 3);
    let boom = |path: &str, paint, mesh| fixed(path, Wp3dPartRole::CabinExterior, paint, mesh);
    [
        build_nose_probe_fairing(root_fs, bl, wl),
        build_nose_probe_strut(bl, wl),
        boom("/Wp3d/Probes/NoseGustProbeBoomRed", GUST_PROBE_RED, red),
        boom("/Wp3d/Probes/NoseGustProbeBoomWhite", NOAA_WHITE, white),
        boom(
            "/Wp3d/Probes/NoseGustProbeN43rfBoomRed",
            GUST_PROBE_RED,
            red_ahead,
        ),
        boom(
            "/Wp3d/Probes/NoseGustProbeN43rfBoomWhite",
            NOAA_WHITE,
            white_ahead,
        ),
        build_nose_probe_tip("/Wp3d/Probes/NoseGustProbeTip", long_tip_fs, r_end, bl, wl),
        build_nose_probe_tip(
            "/Wp3d/Probes/NoseGustProbeN42rfTip",
            short_tip_fs,
            r_short,
            bl,
            wl,
        ),
    ]
}

/// Length of the bare metal tip ahead of the painted boom, inches.
const NOSE_TIP_LEN_IN: f32 = 7.0;

/// Long rounded fairing lying along the starboard nose skin (`FS 156..292`), carrying the boom
/// clear of the radome (`ext_07`, `ext_08`).
fn build_nose_probe_fairing(root_fs: f32, bl: f32, wl: f32) -> Wp3dMeshPrim {
    let mut fairing = MeshBuilder::new();
    // `(fs, centre height above the boom, half-width, half-height)`.
    let profile = [
        (292.0_f32, 1.6_f32, 0.6_f32, 0.8_f32),
        (284.0, 1.5, 3.4, 4.6),
        (268.0, 1.2, 5.4, 6.6),
        (240.0, 0.9, 6.2, 7.2),
        (210.0, 0.5, 6.3, 7.0),
        (184.0, 0.2, 5.8, 6.2),
        (168.0, 0.0, 4.8, 5.0),
        (root_fs - 4.0, 0.0, 3.9, 3.9),
    ];
    let rings: Vec<Vec<Vec3>> = profile
        .iter()
        .map(|&(fs, lift, rx, rz)| {
            // The centreline toes outboard with the skin so only the outer half stands proud.
            let skin_bl = fuselage_half_width_m(fs.max(172.0), wl + lift) / INCH_M;
            let c_bl = bl.max(skin_bl + 0.25 * rx);
            (0..28)
                .map(|j| {
                    let a = TAU * j as f32 / 28.0;
                    station_to_m(fs, c_bl + rx * a.cos(), wl + lift + rz * a.sin())
                })
                .collect()
        })
        .collect();
    fairing.loft(&rings, true, Inside::Axis);
    fixed(
        "/Wp3d/Probes/NoseGustProbeFairing",
        Wp3dPartRole::CabinExterior,
        NOAA_WHITE,
        fairing,
    )
}

/// Blunt grey side arm bridging the boom root to the radome shoulder (`ext_07`).
fn build_nose_probe_strut(bl: f32, wl: f32) -> Wp3dMeshPrim {
    let mut strut = MeshBuilder::new();
    let root = station_to_m(166.0, bl - 1.0, wl - 2.6);
    let end = station_to_m(141.0, bl - 11.5, wl - 2.2);
    strut.tube(root, end, in_m(2.7), in_m(2.7), 20);
    strut.ellipsoid(end, Vec3::splat(in_m(2.68)), 18, 10);
    fixed(
        "/Wp3d/Probes/NoseGustProbeStrut",
        Wp3dPartRole::CabinExterior,
        NOAA_GULL_GREY,
        strut,
    )
}

fn build_nose_probe_tip(path: &str, tip_fs: f32, r_tip: f32, bl: f32, wl: f32) -> Wp3dMeshPrim {
    let mut tip = MeshBuilder::new();
    let tip_base = station_to_m(tip_fs + NOSE_TIP_LEN_IN, bl, wl);
    let tip_len = in_m(NOSE_TIP_LEN_IN);
    tip.revolve(
        tip_base,
        Vec3::Y,
        &[
            [0.0, r_tip],
            [tip_len * 0.25, r_tip * 1.02],
            [tip_len * 0.55, r_tip * 0.96],
            [tip_len * 0.78, r_tip * 0.78],
            [tip_len * 0.92, r_tip * 0.45],
            [tip_len, 0.0],
        ],
        24,
    );
    tip.tube(
        tip_base - Vec3::Y * 0.015,
        tip_base + Vec3::Y * 0.012,
        r_tip * 1.08,
        r_tip * 1.05,
        20,
    );
    fixed(path, Wp3dPartRole::CabinExterior, BARE_ALUMINUM, tip)
}

/// Port wingtip gust / aerosol sampling boom (`BL -596"`, `WL 138"`, PORT WINGTIP ONLY!).
fn build_port_wingtip_gust_probe() -> [Wp3dMeshPrim; 4] {
    let [root_fs, tip_fs, bl, wl] = PORT_WINGTIP_PROBE_IN;
    let boom_end_fs = tip_fs + 16.0;
    let (red_boom, white_boom) =
        build_barber_pole_boom(bl, wl, root_fs, boom_end_fs, in_m(1.75), in_m(1.25), 23);
    let mut pod = MeshBuilder::new();
    // Slab-sided fairing on the underside of the tip, cut off square behind: `(FS, half width,
    // half height)`, inches (`7943727` and the NOAA take-off photograph of `N43RF`).
    let rings: Vec<Vec<Vec3>> = [
        (root_fs - 1.0, 1.9_f32, 1.9_f32),
        (root_fs + 4.0, 2.8, 2.9),
        (root_fs + 12.0, 3.2, 3.6),
        (root_fs + 48.0, 3.2, 3.6),
    ]
    .iter()
    .map(|&(fs, half_w, half_h)| {
        (0..24)
            .map(|j| {
                let (up, out) = (TAU * j as f32 / 24.0).sin_cos();
                let square = |v: f32| v.signum() * v.abs().powf(0.4);
                station_to_m(fs, bl + half_w * square(out), wl + half_h * square(up))
            })
            .collect()
    })
    .collect();
    pod.loft(&rings, true, Inside::Axis);

    let mut tip = MeshBuilder::new();
    let len = in_m(boom_end_fs - tip_fs);
    let r0 = in_m(1.25);
    tip.revolve(
        station_to_m(boom_end_fs, bl, wl),
        Vec3::Y,
        &[
            [0.0, r0],
            [len * 0.45, r0 * 0.80],
            [len * 0.85, r0 * 0.35],
            [len, 0.0],
        ],
        20,
    );

    [
        fixed(
            "/Wp3d/Probes/PortWingtipGustProbePod",
            Wp3dPartRole::WingStrut,
            NOAA_WHITE,
            pod,
        ),
        fixed(
            "/Wp3d/Probes/PortWingtipGustProbeBoomRed",
            Wp3dPartRole::WingStrut,
            GUST_PROBE_RED,
            red_boom,
        ),
        fixed(
            "/Wp3d/Probes/PortWingtipGustProbeBoomWhite",
            Wp3dPartRole::WingStrut,
            NOAA_WHITE,
            white_boom,
        ),
        fixed(
            "/Wp3d/Probes/PortWingtipGustProbeTip",
            Wp3dPartRole::WingStrut,
            BARE_ALUMINUM,
            tip,
        ),
    ]
}

/// Red share of each stripe pitch on the probes: narrow red rings on a white boom (`ext_02`,
/// `ext_03`, `ext_04`).
const RED_SHARE: f32 = 0.25;

fn build_barber_pole_boom(
    bl_in: f32,
    wl_in: f32,
    root_fs: f32,
    end_fs: f32,
    r_root: f32,
    r_end: f32,
    pitches: usize,
) -> (MeshBuilder, MeshBuilder) {
    let mut red = MeshBuilder::new();
    let mut white = MeshBuilder::new();
    for i in 0..pitches.max(1) {
        let share = |along: f32| (i as f32 + along) / pitches.max(1) as f32;
        let band = |target: &mut MeshBuilder, t0: f32, t1: f32| {
            let [p0, p1] =
                [t0, t1].map(|t| station_to_m(root_fs + (end_fs - root_fs) * t, bl_in, wl_in));
            let [r0, r1] = [t0, t1].map(|t| r_root + (r_end - r_root) * t);
            target.tube(p0, p1, r0, r1, 20);
        };
        band(&mut white, share(0.0), share(1.0 - RED_SHARE));
        band(&mut red, share(1.0 - RED_SHARE), share(1.0));
    }
    (red, white)
}

/// Port outboard underwing cloud-physics twin-strut pylon & 3x PMS/DMT optical array canisters.
fn build_port_cloud_physics_pylon() -> [Wp3dMeshPrim; 3] {
    let mut pylon = MeshBuilder::new();
    let mut bodies = MeshBuilder::new();
    let mut optics = MeshBuilder::new();
    // Triangulated from `ext_02` and `ext_06`, `+-8 in`.
    let center_bl = -527.0_f32;
    let bar_wl = 109.0_f32;
    let bar_fs = 578.0_f32;

    for &(top_bl, bot_bl) in &[(-496.0_f32, -521.0_f32), (-530.0, -528.0)] {
        let top_pt = wing_surface_point(bl_to_x(top_bl), 0.34, false) + Vec3::Z * 0.02;
        let bot_pt = station_to_m(bar_fs, bot_bl, bar_wl);
        let chord = Vec3::NEG_Y * in_m(26.0);
        let thick = Vec3::X * in_m(1.8);
        let strut_rings = [
            aerofoil(top_pt + Vec3::Y * in_m(10.0), chord, thick),
            aerofoil(bot_pt + Vec3::Y * in_m(10.0), chord * 0.85, thick * 0.85),
        ];
        pylon.loft(&strut_rings, true, Inside::Axis);
    }
    pylon.tube(
        station_to_m(bar_fs, center_bl - 33.0, bar_wl),
        station_to_m(bar_fs, center_bl + 33.0, bar_wl),
        in_m(2.4),
        in_m(2.4),
        16,
    );

    for &(can_bl, can_wl) in &[
        (center_bl - 30.0, bar_wl - 6.0),
        (center_bl, bar_wl - 8.5),
        (center_bl + 30.0, bar_wl - 6.0),
    ] {
        add_pms_canister(
            &mut pylon,
            &mut bodies,
            &mut optics,
            bar_fs,
            bar_wl,
            can_bl,
            can_wl,
        );
    }

    [
        fixed(
            "/Wp3d/MissionPods/PortCloudPhysicsPylon",
            Wp3dPartRole::WingStrut,
            NOAA_WHITE,
            pylon,
        ),
        fixed(
            "/Wp3d/MissionPods/PortPmsCanisterBodies",
            Wp3dPartRole::WingStrut,
            NOAA_WHITE,
            bodies,
        ),
        fixed(
            "/Wp3d/MissionPods/PortPmsCanistersHardware",
            Wp3dPartRole::WingStrut,
            BARE_ALUMINUM,
            optics,
        ),
    ]
}

fn add_pms_canister(
    pylon: &mut MeshBuilder,
    bodies: &mut MeshBuilder,
    optics: &mut MeshBuilder,
    bar_fs: f32,
    bar_wl: f32,
    can_bl: f32,
    can_wl: f32,
) {
    let aft = station_to_m(bar_fs + 18.0, can_bl, can_wl);
    let fwd = station_to_m(bar_fs - 14.0, can_bl, can_wl);
    let r = in_m(3.5);
    bodies.tube(aft, fwd, r, r, 20);
    bodies.ellipsoid(aft, Vec3::new(r, in_m(4.0), r), 16, 10);
    pylon.tube(
        station_to_m(bar_fs, can_bl, bar_wl),
        station_to_m(bar_fs, can_bl, can_wl + 3.0),
        in_m(1.3),
        in_m(1.3),
        12,
    );
    optics.revolve(
        fwd,
        Vec3::Y,
        &[
            [0.0, r],
            [in_m(4.5), r * 0.72],
            [in_m(7.0), r * 0.25],
            [in_m(8.0), 0.0],
        ],
        18,
    );
    for fork_sign in [-1.0_f32, 1.0] {
        let f0 = fwd + Vec3::new(fork_sign * in_m(2.2), in_m(3.0), 0.0);
        let f1 = f0 + Vec3::Y * in_m(10.5);
        optics.tube(f0, f1, in_m(0.55), in_m(0.42), 10);
        optics.ellipsoid(f1, Vec3::new(in_m(0.5), in_m(0.9), in_m(0.5)), 10, 6);
    }
}

/// Starboard inboard wing-root SFMR (Stepped Frequency Microwave Radiometer) pod.
fn build_sfmr_radiometer_pod() -> [Wp3dMeshPrim; 3] {
    let bl = 86.0_f32;
    let wl = 62.0_f32;
    let r_max = in_m(17.0);
    let len = in_m(665.0 - 525.0);

    let mut pod = MeshBuilder::new();
    pod.revolve(
        station_to_m(525.0, bl, wl),
        Vec3::NEG_Y,
        &[
            [0.0, 0.0],
            [len * 0.04, r_max * 0.48],
            [len * 0.12, r_max * 0.84],
            [len * 0.22, r_max],
            [len * 0.72, r_max],
            [len * 0.86, r_max * 0.82],
            [len * 0.95, r_max * 0.42],
            [len, 0.0],
        ],
        32,
    );

    let mut pylon = MeshBuilder::new();
    let wing_pt = wing_surface_point(bl_to_x(bl), 0.28, false) + Vec3::Z * 0.03;
    let pod_top = station_to_m(595.0, bl, wl + 15.5);
    let chord = Vec3::NEG_Y * in_m(52.0);
    let thick = Vec3::X * in_m(3.8);
    pylon.loft(
        &[
            aerofoil(wing_pt + Vec3::Y * in_m(18.0), chord, thick),
            aerofoil(pod_top + Vec3::Y * in_m(18.0), chord * 0.92, thick * 0.92),
        ],
        true,
        Inside::Axis,
    );

    let mut window = MeshBuilder::new();
    let w_mid = Vec3::new(bl_to_x(bl), fs_to_y(592.0), wl_to_z(wl - 16.6));
    window.tube(
        w_mid + Vec3::Z * 0.012,
        w_mid - Vec3::Z * 0.008,
        in_m(7.8),
        in_m(7.4),
        24,
    );

    [
        fixed(
            "/Wp3d/MissionPods/SfmrPod",
            Wp3dPartRole::WingStrut,
            NOAA_WHITE,
            pod,
        ),
        fixed(
            "/Wp3d/MissionPods/SfmrPylon",
            Wp3dPartRole::WingStrut,
            NOAA_WHITE,
            pylon,
        ),
        fixed(
            "/Wp3d/MissionPods/SfmrWindowHardware",
            Wp3dPartRole::WingStrut,
            RADOME_GLOSS_BLACK,
            window,
        ),
    ]
}

/// Box pod under the port wing root of `N43RF`: round leading edge, flat sides, cut off square
/// behind (`ext_05`, `7943727` and the two NOAA photographs).
fn build_port_root_pod() -> Wp3dMeshPrim {
    let [fwd_fs, aft_fs, bl, half_w, bottom_wl] = PORT_ROOT_POD_IN;
    let outline: Vec<(f32, f32)> = (0..=12)
        .map(|j| {
            let (across, along) = (PI * (j as f32 / 12.0 - 0.5)).sin_cos();
            (fwd_fs + half_w * (1.0 - along), bl + half_w * across)
        })
        .chain([(aft_fs, bl + half_w), (aft_fs, bl - half_w)])
        .collect();
    // The top ring ends inside the wing, clear of both skins.
    let [upper, lower] = [true, false].map(|side| wing_surface_point(bl_to_x(bl), 0.3, side).z);
    let top_z = 0.5 * (upper + lower);
    let rings = [wl_to_z(bottom_wl), top_z].map(|z| {
        outline
            .iter()
            .map(|&(fs, bl)| Vec3::new(bl_to_x(bl), fs_to_y(fs), z))
            .collect::<Vec<Vec3>>()
    });
    let mut pod = MeshBuilder::new();
    pod.loft(&rings, true, Inside::Axis);
    fixed(
        "/Wp3d/MissionPods/PortRootPod",
        Wp3dPartRole::WingStrut,
        NOAA_GULL_GREY,
        pod,
    )
}
