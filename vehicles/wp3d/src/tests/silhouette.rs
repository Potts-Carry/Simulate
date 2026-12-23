//! Three-view (Side, Plan, Front) rasterized silhouette comparison between the built
//! WP-3D mesh (`wp3d_mesh_prims`) and the NASA `548-HDBK-0001` + NOAA WP-3D general
//! arrangement (`design/wp3d_general_arrangement.json`).
//!
//! Set `SIMULATE_VERIFY_OUT=<dir>` to emit `wp3d_silhouette_{side,plan,front}.png` and
//! `wp3d_silhouette_metrics.txt` alongside the assertions.

mod raster;

use std::fmt::Write as _;
use std::path::PathBuf;

use glam::{DVec3, Vec2, Vec3};
use serde_json::Value;

use crate::drawing::{
    FIN_CAP_STATIC_HEIGHT_IN, FUSELAGE_OUTER_RADIUS_IN, GENERAL_ARRANGEMENT_JSON, HTAIL_SPAN_IN,
    INCH_M, LF_RADOME_BOTTOM_WL_IN, LF_RADOME_FS_IN, LF_RADOME_HALF_HEIGHT_IN,
    LF_RADOME_HALF_WIDTH_IN, OVERALL_LENGTH_WITH_PROBE_IN, SPAN_AERO_IN, SPAN_TIP_TO_TIP_IN,
    VTAIL_CAP_WL_IN, WP3D_HULL_LENGTH_IN, bl_to_x, wl_to_z, x_to_bl, y_to_fs, z_to_wl,
};
use crate::stations::{DORSAL_FIN_PROFILE, htail_station, vtail_station, wing_station};
use crate::{Wp3dPartRole, wp3d_mesh_prims};

use raster::{Grid, Metrics, compare, diff_image, fill_rings_union, fill_triangles};

/// Raster resolution in Lockheed factory inches per cell.
const RES_IN: f32 = 1.5;
/// Half-width of the jet pipe where it leaves the nacelle, inches (`ext_09`).
const TAILPIPE_HALF_WIDTH_IN: f32 = 9.0;

#[derive(Clone, Copy, Debug)]
enum View {
    Side,
    Plan,
    Front,
}

impl View {
    const ALL: [Self; 3] = [Self::Side, Self::Plan, Self::Front];

    fn key(self) -> &'static str {
        match self {
            Self::Side => "side",
            Self::Plan => "plan",
            Self::Front => "front",
        }
    }

    /// Projects aircraft-frame point `p` (metres) onto view `(right, up)` in inches.
    fn project(self, p: Vec3) -> Vec2 {
        let (bl, fs, wl) = (x_to_bl(p.x), y_to_fs(p.y), z_to_wl(p.z));
        match self {
            Self::Side => Vec2::new(fs, wl),
            Self::Plan => Vec2::new(bl, -fs),
            Self::Front => Vec2::new(-bl, wl),
        }
    }

    /// Excludes propellers, landing gear, interior, and thin probes/antennas/pylons so the
    /// orthographic silhouette measures the primary aerodynamic airframe + WP-3D radomes.
    fn excludes(self, path: &str, role: Wp3dPartRole) -> bool {
        let hidden_everywhere = matches!(
            role,
            Wp3dPartRole::PropellerBlades
                | Wp3dPartRole::PropellerDisc
                | Wp3dPartRole::PropellerSpinner
                | Wp3dPartRole::GearStruts
                | Wp3dPartRole::NoseWheel
                | Wp3dPartRole::WheelLeft
                | Wp3dPartRole::WheelRight
                | Wp3dPartRole::CabinInterior
                | Wp3dPartRole::PilotFigure
                | Wp3dPartRole::DisplaySurface
                | Wp3dPartRole::CockpitControl
                | Wp3dPartRole::WingStrut
                | Wp3dPartRole::BeaconLight
                | Wp3dPartRole::LandingLight
        ) || [
            "/Gear/",
            "/Probes/",
            "/MissionPods/",
            "/Hardware/",
            "/Wipers/",
            "FowlerCanoes",
            "FowlerRail",
            "Hinges",
            "NavLight",
            "WingtipStrobes",
            "DrainMasts",
            "StaticWicks",
            "LfAftEquipmentBox",
        ]
        .iter()
        .any(|s| path.contains(s));
        let side_wing_nacelles = matches!(self, Self::Side)
            && (path.starts_with("/Wp3d/Wing/")
                || path.starts_with("/Wp3d/Nacelles/")
                || path.starts_with("/Wp3d/Powerplant/")
                || path.contains("HorizontalTail")
                || path.contains("Elevator"));
        hidden_everywhere || side_wing_nacelles
    }

    /// Acceptance floor `(min_iou, max_dev_in, p95_dev_in)` calibrated to NASA Fig 2-2 + WP-3D.
    fn limits(self) -> (f32, f32, f32) {
        match self {
            Self::Side => (0.97, 13.0, 3.0),
            Self::Plan => (0.96, 20.0, 5.0),
            Self::Front => (0.89, 12.0, 5.0),
        }
    }
}

fn json_f32(v: &Value, key: &str) -> f32 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32
}

fn fuselage_side_ring(doc: &Value) -> Vec<Vec2> {
    let Some(stations) = doc.get("fuselage_stations").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut ring = Vec::with_capacity(stations.len() * 2);
    for st in stations {
        ring.push(Vec2::new(
            json_f32(st, "fs_in"),
            json_f32(st, "upper_wl_in"),
        ));
    }
    for st in stations.iter().rev() {
        ring.push(Vec2::new(
            json_f32(st, "fs_in"),
            json_f32(st, "lower_wl_in"),
        ));
    }
    ring
}

/// Ellipse ring about `centre` with half-axes `half`.
fn oval(centre: [f32; 2], half: [f32; 2]) -> Vec<Vec2> {
    (0..64)
        .map(|i| {
            let around = Vec2::from_angle(std::f32::consts::TAU * (i as f32 / 64.0));
            Vec2::from(centre) + Vec2::from(half) * around
        })
        .collect()
}

fn side_reference_rings(doc: &Value) -> Vec<Vec<Vec2>> {
    let mut rings = vec![fuselage_side_ring(doc)];
    // Vertical tail + dorsal fin profile from NASA 548-HDBK-0001 Sec 2.2.7.
    let mut fin = Vec::new();
    for &[fs, wl] in DORSAL_FIN_PROFILE {
        fin.push(Vec2::new(fs, wl));
    }
    for step in 0..=80 {
        let wl = 360.0 + (VTAIL_CAP_WL_IN - 360.0) * (step as f32 / 80.0);
        let (le_y, _, _) = vtail_station(wl_to_z(wl));
        fin.push(Vec2::new(y_to_fs(le_y), wl));
    }
    for step in (0..=240).rev() {
        let wl = 207.0 + (VTAIL_CAP_WL_IN - 207.0) * (step as f32 / 240.0);
        let (_, te_y, _) = vtail_station(wl_to_z(wl));
        fin.push(Vec2::new(y_to_fs(te_y), wl));
    }
    // The base sinks into the hull so the union has no gap along the root.
    fin.push(Vec2::new(y_to_fs(vtail_station(wl_to_z(207.0)).1), 200.0));
    fin.push(Vec2::new(896.0, 200.0));
    rings.push(fin);
    // Lower Fuselage (LF) C-band belly radome and the fairing over it (`ext_14`).
    let (fs0, fs1) = LF_RADOME_FS_IN;
    let wl_c = LF_RADOME_BOTTOM_WL_IN + LF_RADOME_HALF_HEIGHT_IN;
    rings.push(oval(
        [0.5 * (fs0 + fs1), wl_c],
        [0.5 * (fs1 - fs0), LF_RADOME_HALF_HEIGHT_IN],
    ));
    rings.push(vec![
        Vec2::new(330.0, 84.0),
        Vec2::new(477.0, 84.0),
        Vec2::new(477.0, 65.0),
        Vec2::new(330.0, 75.0),
    ]);
    rings
}

fn plan_reference_rings(doc: &Value) -> Vec<Vec<Vec2>> {
    let mut rings = Vec::new();
    // Fuselage planform from digitized fuselage_stations.
    if let Some(stations) = doc.get("fuselage_stations").and_then(Value::as_array) {
        let mut hull = Vec::with_capacity(stations.len() * 2);
        for st in stations {
            hull.push(Vec2::new(
                json_f32(st, "half_width_in"),
                -json_f32(st, "fs_in"),
            ));
        }
        for st in stations.iter().rev() {
            hull.push(Vec2::new(
                -json_f32(st, "half_width_in"),
                -json_f32(st, "fs_in"),
            ));
        }
        rings.push(hull);
    }
    // Wing planform (`BL -598..+598`).
    let half_w = 0.5 * SPAN_TIP_TO_TIP_IN;
    let mut wing = Vec::new();
    for i in 0..=400 {
        let bl = -half_w + SPAN_TIP_TO_TIP_IN * (i as f32 / 400.0);
        let (le_y, ..) = wing_station(bl_to_x(bl));
        wing.push(Vec2::new(bl, -y_to_fs(le_y)));
    }
    for i in (0..=400).rev() {
        let bl = -half_w + SPAN_TIP_TO_TIP_IN * (i as f32 / 400.0);
        let (_, te_y, ..) = wing_station(bl_to_x(bl));
        wing.push(Vec2::new(bl, -y_to_fs(te_y)));
    }
    rings.push(wing);
    // Horizontal tail planform (`BL -257..+257`).
    let half_h = 0.5 * HTAIL_SPAN_IN;
    let mut htail = Vec::new();
    for i in 0..=24 {
        let bl = -half_h + HTAIL_SPAN_IN * (i as f32 / 24.0);
        let (le_y, ..) = htail_station(bl_to_x(bl));
        htail.push(Vec2::new(bl, -y_to_fs(le_y)));
    }
    for i in (0..=24).rev() {
        let bl = -half_h + HTAIL_SPAN_IN * (i as f32 / 24.0);
        let (_, te_y, ..) = htail_station(bl_to_x(bl));
        htail.push(Vec2::new(bl, -y_to_fs(te_y)));
    }
    rings.push(htail);
    let (fs0, fs1) = LF_RADOME_FS_IN;
    rings.push(oval(
        [0.0, -0.5 * (fs0 + fs1)],
        [LF_RADOME_HALF_WIDTH_IN, 0.5 * (fs1 - fs0)],
    ));
    // 4 Allison T56-A-14 overwing nacelles from nacelles_and_propulsion.
    if let Some(nacs) = doc
        .get("nacelles_and_propulsion")
        .and_then(|n| n.get("nacelle_positions"))
        .and_then(Value::as_array)
    {
        for nac in nacs {
            let bl = json_f32(nac, "bl_in");
            let mut outline = nacelle_outline(nac);
            let tailpipe_fs = json_f32(nac, "exhaust_tailpipe_exit_fs_in");
            outline.push([tailpipe_fs, TAILPIPE_HALF_WIDTH_IN, 0.0, 0.0]);
            let edge = |side: f32| {
                let at = move |s: &[f32; 4]| Vec2::new(bl + side * s[1], -s[0]);
                outline.iter().map(at).collect::<Vec<_>>()
            };
            let mut ring = edge(-1.0);
            ring.extend(edge(1.0).into_iter().rev());
            rings.push(ring);
        }
    }
    rings
}

fn front_reference_rings(doc: &Value) -> Vec<Vec<Vec2>> {
    let mut rings = Vec::new();
    // Fuselage constant barrel circle (`R68` at `WL 150`).
    rings.push(oval([0.0, 150.0], [FUSELAGE_OUTER_RADIUS_IN; 2]));
    // Vertical fin front projection.
    rings.push(vec![
        Vec2::new(-11.5, 207.0),
        Vec2::new(11.5, 207.0),
        Vec2::new(3.2, VTAIL_CAP_WL_IN),
        Vec2::new(-3.2, VTAIL_CAP_WL_IN),
    ]);
    // Wing front projection with 5-deg outer dihedral.
    let half_w = 0.5 * SPAN_TIP_TO_TIP_IN;
    let mut wing = Vec::new();
    for i in 0..=400 {
        let bl = -half_w + SPAN_TIP_TO_TIP_IN * (i as f32 / 400.0);
        let (le_y, te_y, z_25c, _, thick) = wing_station(bl_to_x(bl));
        let half_t = 0.5 * thick * (le_y - te_y) / INCH_M;
        wing.push(Vec2::new(-bl, z_to_wl(z_25c) + half_t));
    }
    for i in (0..=400).rev() {
        let bl = -half_w + SPAN_TIP_TO_TIP_IN * (i as f32 / 400.0);
        let (le_y, te_y, z_25c, _, thick) = wing_station(bl_to_x(bl));
        let half_t = 0.5 * thick * (le_y - te_y) / INCH_M;
        wing.push(Vec2::new(-bl, z_to_wl(z_25c) - half_t));
    }
    rings.push(wing);
    // Horizontal tail front projection (`8.5 deg` dihedral).
    let half_h = 0.5 * HTAIL_SPAN_IN;
    let mut htail = Vec::new();
    for i in 0..=24 {
        let bl = -half_h + HTAIL_SPAN_IN * (i as f32 / 24.0);
        let (le_y, te_y, z_m, thick) = htail_station(bl_to_x(bl));
        let half_t = 0.5 * thick * (le_y - te_y) / INCH_M;
        htail.push(Vec2::new(-bl, z_to_wl(z_m) + half_t));
    }
    for i in (0..=24).rev() {
        let bl = -half_h + HTAIL_SPAN_IN * (i as f32 / 24.0);
        let (le_y, te_y, z_m, thick) = htail_station(bl_to_x(bl));
        let half_t = 0.5 * thick * (le_y - te_y) / INCH_M;
        htail.push(Vec2::new(-bl, z_to_wl(z_m) - half_t));
    }
    rings.push(htail);
    // LF belly radome front oval and its belly mounting collar.
    let wl_c = LF_RADOME_BOTTOM_WL_IN + LF_RADOME_HALF_HEIGHT_IN;
    rings.push(oval(
        [0.0, wl_c],
        [LF_RADOME_HALF_WIDTH_IN, LF_RADOME_HALF_HEIGHT_IN],
    ));
    rings.push(vec![
        Vec2::new(-58.0, 96.0),
        Vec2::new(58.0, 96.0),
        Vec2::new(64.0, 62.0),
        Vec2::new(-64.0, 62.0),
    ]);
    append_front_nacelle_rings(doc, &mut rings);
    rings
}

fn append_front_nacelle_rings(doc: &Value, rings: &mut Vec<Vec<Vec2>>) {
    if let Some(nacs) = doc
        .get("nacelles_and_propulsion")
        .and_then(|n| n.get("nacelle_positions"))
        .and_then(Value::as_array)
    {
        for nac in nacs {
            // Every station's oval, so the union gives the frontal outline.
            let bl = json_f32(nac, "bl_in");
            for [_, half_w, top, bottom] in nacelle_outline(nac) {
                let centre = [-bl, 0.5 * (top + bottom)];
                rings.push(oval(centre, [half_w, 0.5 * (top - bottom)]));
            }
        }
    }
}

/// Measured nacelle stations `[fs, half width, top WL, bottom WL]`, inches.
fn nacelle_outline(nac: &Value) -> Vec<[f32; 4]> {
    let rows = nac.get("outline_fs_half_width_top_bottom_wl_in");
    serde_json::from_value(rows.cloned().unwrap_or_default()).unwrap_or_default()
}

fn reference_rings(doc: &Value, view: View) -> Vec<Vec<Vec2>> {
    match view {
        View::Side => side_reference_rings(doc),
        View::Plan => plan_reference_rings(doc),
        View::Front => front_reference_rings(doc),
    }
}

fn model_triangles(view: View) -> Vec<[Vec2; 3]> {
    let mut tris = Vec::new();
    for prim in wp3d_mesh_prims() {
        if view.excludes(&prim.prim_path, prim.role) {
            continue;
        }
        let pts: Vec<Vec2> = prim
            .vertices
            .iter()
            .map(|v| {
                let p = prim
                    .rest_to_aircraft
                    .transform_point3(Vec3::from(v.position).as_dvec3());
                view.project(DVec3::as_vec3(p))
            })
            .collect();
        for &[a, b, c] in prim.indices.as_chunks::<3>().0 {
            if let (Some(&pa), Some(&pb), Some(&pc)) = (
                pts.get(a as usize),
                pts.get(b as usize),
                pts.get(c as usize),
            ) {
                tris.push([pa, pb, pc]);
            }
        }
    }
    tris
}

fn bounds(points: impl Iterator<Item = Vec2>) -> (Vec2, Vec2) {
    points.fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(p), hi.max(p)),
    )
}

fn measure(doc: &Value, view: View, out: Option<&PathBuf>) -> Metrics {
    let rings = reference_rings(doc, view);
    let tris = model_triangles(view);
    let (rlo, rhi) = bounds(rings.iter().flatten().copied());
    let (mlo, mhi) = bounds(tris.iter().flatten().copied());
    let grid = Grid::covering(rlo.min(mlo), rhi.max(mhi), RES_IN, 6.0);
    let reference = fill_rings_union(&grid, &rings);
    let model = fill_triangles(&grid, &tris);
    if let Some(dir) = out {
        let path = dir.join(format!("wp3d_silhouette_{}.png", view.key()));
        if let Err(err) = diff_image(&grid, &reference, &model).save(&path) {
            panic!("failed to save silhouette diff {}: {err}", path.display());
        }
    }
    compare(&grid, &reference, &model)
}

#[test]
fn mesh_silhouettes_match_nasa_548_hdbk_0001_three_view() {
    let Ok(doc) = serde_json::from_str::<Value>(GENERAL_ARRANGEMENT_JSON) else {
        panic!("invalid wp3d_general_arrangement.json");
    };
    let out = std::env::var_os("SIMULATE_VERIFY_OUT").map(PathBuf::from);
    let mut report = String::new();
    let mut failures = Vec::new();
    for view in View::ALL {
        let m = measure(&doc, view, out.as_ref());
        let (min_iou, max_dev, p95_lim) = view.limits();
        if let Err(err) = writeln!(
            report,
            "{:<5} IoU {:.4}  max deviation {:5.1} in  p95 {:5.2} in  (limits: >= {:.2}, <= {:.1}, <= {:.1})",
            view.key(),
            m.iou,
            m.max_dev_in,
            m.p95_dev_in,
            min_iou,
            max_dev,
            p95_lim,
        ) {
            panic!("failed to format silhouette report: {err}");
        }
        if m.iou < min_iou || m.max_dev_in > max_dev || m.p95_dev_in > p95_lim {
            failures.push(view.key());
        }
    }
    if let Some(dir) = out
        && let Err(err) = std::fs::write(dir.join("wp3d_silhouette_metrics.txt"), &report)
    {
        panic!("failed to write silhouette metrics: {err}");
    }
    assert!(
        failures.is_empty(),
        "{failures:?} outside limits:\n{report}"
    );
}

#[test]
fn drawing_constants_match_general_arrangement_callouts() {
    let Ok(doc) = serde_json::from_str::<Value>(GENERAL_ARRANGEMENT_JSON) else {
        panic!("invalid wp3d_general_arrangement.json");
    };
    let overall = |k: &str| {
        doc.get("overall_dimensions")
            .and_then(|o| o.get(k))
            .and_then(|e| e.get("value"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as f32
    };
    for (label, expected, actual) in [
        (
            "wingspan_tip_to_tip_in",
            overall("wingspan_tip_to_tip_in"),
            SPAN_TIP_TO_TIP_IN,
        ),
        (
            "wingspan_aerodynamic_in",
            overall("wingspan_aerodynamic_in"),
            SPAN_AERO_IN,
        ),
        (
            "length_wp3d_radome_to_tdr_tip_in",
            overall("length_wp3d_radome_to_tdr_tip_in"),
            WP3D_HULL_LENGTH_IN,
        ),
        (
            "length_wp3d_gust_probe_to_tdr_tip_in",
            overall("length_wp3d_gust_probe_to_tdr_tip_in"),
            OVERALL_LENGTH_WITH_PROBE_IN,
        ),
        (
            "height_top_of_fin_static_in",
            overall("height_top_of_fin_static_in"),
            FIN_CAP_STATIC_HEIGHT_IN,
        ),
        (
            "horizontal_tail_span_in",
            overall("horizontal_tail_span_in"),
            HTAIL_SPAN_IN,
        ),
        (
            "fuselage_max_diameter_outer_in",
            overall("fuselage_max_diameter_outer_in"),
            2.0 * FUSELAGE_OUTER_RADIUS_IN,
        ),
    ] {
        assert!(
            (expected - actual).abs() < 0.05,
            "{label}: json={expected} vs const={actual}"
        );
    }
}
