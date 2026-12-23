//! Blueprint and station calibration measurements read directly off the built WP-3D mesh
//! in Lockheed factory inches (`FS`, `BL`, `WL`) for comparison against NASA `548-HDBK-0001`
//! and calibrated NOAA WP-3D multi-angle photography.

use glam::{DVec3, Vec3};

use crate::drawing::{
    INCH_M, MAIN_ROLLING_RADIUS_IN, NOSE_ROLLING_RADIUS_IN, PROP_DIAMETER_IN, x_to_bl, y_to_fs,
    z_to_wl,
};
use crate::mesh::{Wp3dMeshPrim, Wp3dPartRole};
use crate::package::wp3d_mesh_prims;
use crate::stations::{AERO_SEMI_SPAN_M, wing_station};

/// Dimensions measured off the built WP-3D mesh (`wp3d_mesh_prims`), in Lockheed factory
/// inches (`FS`, `BL`, `WL`) unless noted otherwise.
#[derive(Clone, Debug, PartialEq)]
pub struct Wp3dBlueprintCalibrationReport {
    /// Wingtip-to-wingtip span (excluding wingtip gust probe), inches.
    pub span_in: f32,
    /// Airframe length from nose radome apex to TDR tail cone tip, inches.
    pub hull_length_in: f32,
    /// Overall length from starboard nose gust probe tip to TDR tail cone tip, inches.
    pub overall_length_with_probe_in: f32,
    /// Main-gear axle-to-axle tread, inches.
    pub main_tread_in: f32,
    /// Nose-gear axle station (`FS`), inches.
    pub nose_axle_fs_in: f32,
    /// Main-gear axle station (`FS`), inches.
    pub main_axle_fs_in: f32,
    /// Nose-gear axle waterline (`WL`), inches.
    pub nose_axle_wl_in: f32,
    /// Main-gear axle waterline (`WL`), inches.
    pub main_axle_wl_in: f32,
    /// Unloaded nose tyre lowest waterline (`WL`), inches (matches `wp3d.xml` NOSE BOGEY).
    pub nose_tyre_bottom_wl_in: f32,
    /// Unloaded main tyre lowest waterline (`WL`), inches (matches `wp3d.xml` MAIN BOGEY).
    pub main_tyre_bottom_wl_in: f32,
    /// Static ground line angle relative to horizontal, degrees.
    pub static_ground_angle_deg: f32,
    /// Vertical fin top waterline (`WL`), inches.
    pub fin_top_wl_in: f32,
    /// Highest vertical fin point above the static ground line, square to ground, inches.
    pub height_above_static_ground_in: f32,
    /// Horizontal tail tip-to-tip span, inches.
    pub htail_span_in: f32,
    /// Propeller disc centres `[fs_in, bl_in, wl_in]` for `/Wp3d/PropDisc1..4`.
    pub prop_disc_centers_in: [[f32; 3]; 4],
    /// Propeller disc diameters measured from `/Wp3d/PropDisc1..4`, inches.
    pub prop_disc_diameters_in: [f32; 4],
    /// Inboard propeller (`#2/#3`) lowest tip clearance above static ground line, inches.
    pub inboard_prop_ground_clearance_in: f32,
    /// Outboard propeller (`#1/#4`) lowest tip clearance above static ground line, inches.
    pub outboard_prop_ground_clearance_in: f32,
    /// Lower Fuselage (LF) C-band belly radome `[fore_fs, aft_fs]`, inches.
    pub lf_radome_fs_in: [f32; 2],
    /// Lower Fuselage (LF) C-band belly radome full lateral width, inches.
    pub lf_radome_width_in: f32,
    /// Lower Fuselage (LF) C-band belly radome lowest keel waterline (`WL`), inches.
    pub lf_radome_bottom_wl_in: f32,
    /// Tail Doppler Radar (TDR) cone `[root_fs, tip_fs]`, inches.
    pub tdr_cone_fs_in: [f32; 2],
    /// Tail Doppler Radar (TDR) cone vertical centre waterline (`WL`), inches.
    pub tdr_center_wl_in: f32,
    /// Count of port-side exterior cabin window glass prims (`8` asymmetric).
    pub port_window_glass_count: usize,
    /// Count of starboard-side exterior cabin window glass prims (`7` asymmetric).
    pub starboard_window_glass_count: usize,
    /// Count of outward-bulging observer bubble dome glass prims (`4`).
    pub observer_bubble_count: usize,
    /// Planform wing area integrated from [`wing_station`], square metres.
    pub wing_area_m2: f32,
    /// Total authored USD mesh prims.
    pub prim_count: usize,
    /// Total vertices across all prims.
    pub total_vertices: usize,
    /// Total triangles across all prims.
    pub total_triangles: usize,
}

fn points(prim: &Wp3dMeshPrim) -> impl Iterator<Item = Vec3> + '_ {
    prim.vertices.iter().map(|v| {
        prim.rest_to_aircraft
            .transform_point3(Vec3::from(v.position).as_dvec3())
            .as_vec3()
    })
}

fn gather(prims: &[Wp3dMeshPrim], select: impl Fn(&Wp3dMeshPrim) -> bool) -> Vec<Vec3> {
    prims
        .iter()
        .filter(|p| select(p))
        .flat_map(points)
        .collect()
}

fn extent(pts: &[Vec3], axis: fn(Vec3) -> f32) -> (f32, f32) {
    if pts.is_empty() {
        return (0.0, 0.0);
    }
    pts.iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &p| {
            (lo.min(axis(p)), hi.max(axis(p)))
        })
}

fn translation(prims: &[Wp3dMeshPrim], role: Wp3dPartRole) -> DVec3 {
    prims
        .iter()
        .find(|p| p.role == role && !p.prim_path.ends_with("Hub"))
        .map_or(DVec3::ZERO, |p| p.rest_to_aircraft.w_axis.truncate())
}

struct StaticGround {
    main: (f32, f32),
    slope: f32,
}

impl StaticGround {
    fn under(nose_axle: (f32, f32), main_axle: (f32, f32)) -> Self {
        let nose = (nose_axle.0, nose_axle.1 - NOSE_ROLLING_RADIUS_IN);
        let main = (main_axle.0, main_axle.1 - MAIN_ROLLING_RADIUS_IN);
        let dx = (main.0 - nose.0).abs().max(1.0);
        Self {
            main,
            slope: (main.1 - nose.1) / dx,
        }
    }

    fn height_at(&self, fs: f32) -> f32 {
        self.main.1 + (fs - self.main.0) * self.slope
    }

    fn height_of(&self, fs: f32, wl: f32) -> f32 {
        (wl - self.height_at(fs)) * self.slope.atan().cos()
    }
}

fn measure_prop_discs(prims: &[Wp3dMeshPrim]) -> ([[f32; 3]; 4], [f32; 4]) {
    let paths = [
        "/Wp3d/PropDisc1",
        "/Wp3d/PropDisc2",
        "/Wp3d/PropDisc3",
        "/Wp3d/PropDisc4",
    ];
    let mut centers = [[0.0_f32; 3]; 4];
    let mut diameters = [0.0_f32; 4];
    for ((path, center_out), dia_out) in paths
        .iter()
        .zip(centers.iter_mut())
        .zip(diameters.iter_mut())
    {
        if let Some(prim) = prims.iter().find(|p| p.prim_path == *path) {
            let pts: Vec<Vec3> = points(prim).collect();
            let (x0, x1) = extent(&pts, |p| p.x);
            let (y0, y1) = extent(&pts, |p| p.y);
            let (z0, z1) = extent(&pts, |p| p.z);
            *center_out = [
                y_to_fs(0.5 * (y0 + y1)),
                x_to_bl(0.5 * (x0 + x1)),
                z_to_wl(0.5 * (z0 + z1)),
            ];
            *dia_out = 0.5 * ((x1 - x0) + (z1 - z0)) / INCH_M;
        }
    }
    (centers, diameters)
}

fn measure_radomes(prims: &[Wp3dMeshPrim]) -> ([f32; 2], f32, f32, [f32; 2], f32) {
    let lf = gather(prims, |p| {
        p.prim_path.contains("LfBellyForwardCap") || p.prim_path.contains("LfBellyAftShell")
    });
    let (lf_x0, lf_x1) = extent(&lf, |p| p.x);
    let (lf_y0, lf_y1) = extent(&lf, |p| p.y);
    let (lf_z0, _) = extent(&lf, |p| p.z);
    let tdr = gather(prims, |p| p.prim_path.contains("TdrTailCone"));
    let (tdr_y0, tdr_y1) = extent(&tdr, |p| p.y);
    let (tdr_z0, tdr_z1) = extent(&tdr, |p| p.z);
    (
        [y_to_fs(lf_y1), y_to_fs(lf_y0)],
        (lf_x1 - lf_x0) / INCH_M,
        z_to_wl(lf_z0),
        [y_to_fs(tdr_y1), y_to_fs(tdr_y0)],
        z_to_wl(0.5 * (tdr_z0 + tdr_z1)),
    )
}

fn count_cabin_glass(prims: &[Wp3dMeshPrim]) -> (usize, usize, usize) {
    let mut port = 0_usize;
    let mut stbd = 0_usize;
    let mut bubbles = 0_usize;
    for prim in prims.iter().filter(|p| p.role == Wp3dPartRole::CabinGlass) {
        if prim.prim_path.starts_with("/Wp3d/Glass/Port") {
            port = port.wrapping_add(1);
        } else if prim.prim_path.starts_with("/Wp3d/Glass/Stbd") {
            stbd = stbd.wrapping_add(1);
        }
        if prim.prim_path.starts_with("/Wp3d/Glass/") && prim.prim_path.contains("Bubble") {
            bubbles = bubbles.wrapping_add(1);
        }
    }
    (port, stbd, bubbles)
}

/// Measures the built WP-3D mesh against NASA `548-HDBK-0001` & NOAA WP-3D callouts.
#[must_use]
pub fn verify_wp3d_three_view_and_stations() -> Wp3dBlueprintCalibrationReport {
    let prims = wp3d_mesh_prims();
    let wing = gather(&prims, |p| p.role == Wp3dPartRole::WingStructure);
    let hull = gather(&prims, |p| {
        p.role == Wp3dPartRole::CabinExterior && !p.prim_path.contains("GustProbe")
    });
    let hull_with_probe = gather(&prims, |p| {
        p.role == Wp3dPartRole::CabinExterior || p.prim_path.contains("NoseGustProbe")
    });
    let fin = gather(&prims, |p| {
        p.prim_path.contains("VerticalTail") || p.role == Wp3dPartRole::Rudder
    });
    let htail = gather(&prims, |p| {
        p.prim_path.contains("HorizontalTail") || p.role == Wp3dPartRole::Elevator
    });
    let nose_tyres = gather(&prims, |p| p.role == Wp3dPartRole::NoseWheel);
    let main_tyres = gather(&prims, |p| {
        matches!(p.role, Wp3dPartRole::WheelLeft | Wp3dPartRole::WheelRight)
    });
    let nose = translation(&prims, Wp3dPartRole::NoseWheel);
    let left = translation(&prims, Wp3dPartRole::WheelLeft);
    let right = translation(&prims, Wp3dPartRole::WheelRight);
    let (nose_fs, main_fs) = (y_to_fs(nose.y as f32), y_to_fs(right.y as f32));
    let (nose_wl, main_wl) = (z_to_wl(nose.z as f32), z_to_wl(right.z as f32));
    let ground = StaticGround::under((nose_fs, nose_wl), (main_fs, main_wl));
    let (prop_centers, prop_dias) = measure_prop_discs(&prims);
    let (lf_fs, lf_w, lf_bot, tdr_fs, tdr_wl) = measure_radomes(&prims);
    let (port_win, stbd_win, bubbles) = count_cabin_glass(&prims);
    let (span_lo, span_hi) = extent(&wing, |p| p.x);
    let (tail_y, nose_y) = extent(&hull, |p| p.y);
    let (probe_tail_y, probe_nose_y) = extent(&hull_with_probe, |p| p.y);
    let (_, fin_hi_z) = extent(&fin, |p| p.z);
    let (ht_lo, ht_hi) = extent(&htail, |p| p.x);
    let fin_ground_h = fin
        .iter()
        .map(|p| ground.height_of(y_to_fs(p.y), z_to_wl(p.z)))
        .fold(f32::NEG_INFINITY, f32::max);
    let prop_r = 0.5 * PROP_DIAMETER_IN;
    let inbd_clear = (prop_centers[1][2] - prop_r) - ground.height_at(prop_centers[1][0]);
    let outbd_clear = (prop_centers[0][2] - prop_r) - ground.height_at(prop_centers[0][0]);
    Wp3dBlueprintCalibrationReport {
        span_in: (span_hi - span_lo) / INCH_M,
        hull_length_in: (nose_y - tail_y) / INCH_M,
        overall_length_with_probe_in: (probe_nose_y - probe_tail_y) / INCH_M,
        main_tread_in: (right.x - left.x) as f32 / INCH_M,
        nose_axle_fs_in: nose_fs,
        main_axle_fs_in: main_fs,
        nose_axle_wl_in: nose_wl,
        main_axle_wl_in: main_wl,
        nose_tyre_bottom_wl_in: z_to_wl(extent(&nose_tyres, |p| p.z).0),
        main_tyre_bottom_wl_in: z_to_wl(extent(&main_tyres, |p| p.z).0),
        static_ground_angle_deg: (-ground.slope).atan().to_degrees(),
        fin_top_wl_in: z_to_wl(fin_hi_z),
        height_above_static_ground_in: fin_ground_h,
        htail_span_in: (ht_hi - ht_lo) / INCH_M,
        prop_disc_centers_in: prop_centers,
        prop_disc_diameters_in: prop_dias,
        inboard_prop_ground_clearance_in: inbd_clear,
        outboard_prop_ground_clearance_in: outbd_clear,
        lf_radome_fs_in: lf_fs,
        lf_radome_width_in: lf_w,
        lf_radome_bottom_wl_in: lf_bot,
        tdr_cone_fs_in: tdr_fs,
        tdr_center_wl_in: tdr_wl,
        port_window_glass_count: port_win,
        starboard_window_glass_count: stbd_win,
        observer_bubble_count: bubbles,
        wing_area_m2: planform_wing_area(),
        prim_count: prims.len(),
        total_vertices: prims.iter().map(|p| p.vertices.len()).sum(),
        total_triangles: prims.iter().map(|p| p.indices.len() / 3).sum(),
    }
}

fn planform_wing_area() -> f32 {
    let steps = 400_u16;
    let dx = 2.0 * AERO_SEMI_SPAN_M / f32::from(steps);
    (0..steps)
        .map(|i| {
            let xa = -AERO_SEMI_SPAN_M + f32::from(i) * dx;
            let chord = |x: f32| {
                let (le, te, ..) = wing_station(x);
                (le - te).max(0.0)
            };
            0.5 * (chord(xa) + chord(xa + dx)) * dx
        })
        .sum()
}
