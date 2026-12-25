//! Comprehensive calibration, 3-view silhouette, mesh-surface, gear-sweep, interior-clearance,
//! and classic NOAA skin/livery verification suite for `sim-wp3d`.

mod enclosure;
mod facing;
mod gear_doors;
mod gear_sweep;
mod interior_clearance;
mod measured_parts;
mod silhouette;
mod skin_livery;
mod surfaces;

use glam::Vec3;

use crate::cabin_contract::{
    AFT_PRESSURE_BULKHEAD_FS_IN, CABIN_FLOOR_WL_IN, COCKPIT_AFT_BULKHEAD_FS_IN,
    FLOOR_SEAT_TRACK_BL_IN, wp3d_cockpit_contract,
};
use crate::calibration::verify_wp3d_three_view_and_stations;
use crate::drawing::{
    DATUM_FS_IN, DATUM_WL_IN, ELEVATOR_HINGE_FS_IN, FIN_CAP_STATIC_HEIGHT_IN,
    FUSELAGE_OUTER_RADIUS_IN, HTAIL_SPAN_IN, INBOARD_NACELLE_BL_IN, INCH_M, LF_RADOME_BOTTOM_WL_IN,
    LF_RADOME_FS_IN, LF_RADOME_HALF_WIDTH_IN, MAIN_AXLE_FS_IN, MAIN_AXLE_WL_IN, MAIN_TREAD_IN,
    NOSE_APEX_FS_IN, NOSE_AXLE_FS_IN, NOSE_AXLE_WL_IN, OVERALL_LENGTH_WITH_PROBE_IN,
    PROP_DIAMETER_IN, SPAN_TIP_TO_TIP_IN, STATIC_GROUND_ANGLE_DEG, TDR_CENTER_WL_IN,
    TDR_ROOT_FS_IN, VTAIL_CAP_WL_IN, WHEELBASE_IN, WING_FWD_SPAR_FS_IN, WP3D_HULL_LENGTH_IN,
    WP3D_TDR_TIP_FS_IN, bl_to_x, fs_to_y, model_to_frd, station_to_m, wl_to_z, x_to_bl, y_to_fs,
    z_to_wl,
};
use crate::fuselage::{sculpted_fuselage_point, sculpted_fuselage_section};
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, centroid_glass_prim};
use crate::package::{wp3d_package_source, wp3d_usda};
use crate::skin::{Wp3dLivery, Wp3dSkin};
use crate::stations::{
    CABIN_GLASS_MAT, NACELLE_SPECS, PORT_CABIN_WINDOWS, STARBOARD_CABIN_WINDOWS, WING_AREA_M2,
    fuselage_point, htail_station, interpolate_fuselage, vtail_station, wing_station,
};

#[test]
fn blueprint_calibration_report_matches_nasa_548_hdbk_0001_and_wp3d_callouts() {
    let r = verify_wp3d_three_view_and_stations();
    for (name, actual, expected, tol) in [
        ("span", r.span_in, SPAN_TIP_TO_TIP_IN, 0.5_f32),
        ("hull len", r.hull_length_in, WP3D_HULL_LENGTH_IN, 1.0),
        (
            "overall w/ probe",
            r.overall_length_with_probe_in,
            OVERALL_LENGTH_WITH_PROBE_IN,
            1.5,
        ),
        ("htail span", r.htail_span_in, HTAIL_SPAN_IN, 0.5),
        ("fin top WL", r.fin_top_wl_in, VTAIL_CAP_WL_IN, 0.5),
        (
            "static fin height",
            r.height_above_static_ground_in,
            FIN_CAP_STATIC_HEIGHT_IN,
            2.0,
        ),
        ("main tread", r.main_tread_in, MAIN_TREAD_IN, 0.5),
        ("nose FS", r.nose_axle_fs_in, NOSE_AXLE_FS_IN, 0.25),
        ("main FS", r.main_axle_fs_in, MAIN_AXLE_FS_IN, 0.25),
        ("nose WL", r.nose_axle_wl_in, NOSE_AXLE_WL_IN, 0.25),
        ("main WL", r.main_axle_wl_in, MAIN_AXLE_WL_IN, 0.25),
        ("nose tyre bot", r.nose_tyre_bottom_wl_in, 29.20, 0.3),
        ("main tyre bot", r.main_tyre_bottom_wl_in, 22.10, 0.3),
        (
            "ground angle",
            r.static_ground_angle_deg,
            STATIC_GROUND_ANGLE_DEG,
            0.05,
        ),
    ] {
        assert!(
            (actual - expected).abs() < tol,
            "{name}: {actual} vs {expected}"
        );
    }
    assert_prop_and_radome_callouts(&r);
}

fn assert_prop_and_radome_callouts(r: &crate::Wp3dBlueprintCalibrationReport) {
    for (spec, (ctr, dia)) in NACELLE_SPECS.iter().zip(
        r.prop_disc_centers_in
            .iter()
            .zip(r.prop_disc_diameters_in.iter()),
    ) {
        assert!(
            (ctr[0] - spec.prop_disk_fs_in).abs() < 0.3,
            "prop {} FS",
            spec.prop_name
        );
        assert!(
            (ctr[1] - spec.bl_in).abs() < 0.3,
            "prop {} BL",
            spec.prop_name
        );
        assert!(
            (ctr[2] - spec.thrust_wl_in).abs() < 0.3,
            "prop {} WL",
            spec.prop_name
        );
        assert!(
            (*dia - PROP_DIAMETER_IN).abs() < 0.6,
            "prop {} dia {dia}",
            spec.prop_name
        );
    }
    // Fig 2-2 callouts: 1 ft 9.86 in and 3 ft 0.5 in over the three-point static ground line.
    let clearance = (
        r.inboard_prop_ground_clearance_in,
        r.outboard_prop_ground_clearance_in,
    );
    assert!((clearance.0 - 21.86).abs() < 0.3, "inboard {clearance:?}");
    assert!((clearance.1 - 36.50).abs() < 0.3, "outboard {clearance:?}");
    let step = r.outboard_prop_ground_clearance_in - r.inboard_prop_ground_clearance_in;
    assert!((step - 14.60).abs() < 0.3, "prop dihedral step {step}");
    for (name, actual, expected, tol) in [
        ("LF fore", r.lf_radome_fs_in[0], LF_RADOME_FS_IN.0, 2.0_f32),
        ("LF aft", r.lf_radome_fs_in[1], LF_RADOME_FS_IN.1, 2.0),
        (
            "LF width",
            r.lf_radome_width_in,
            2.0 * LF_RADOME_HALF_WIDTH_IN,
            2.5,
        ),
        (
            "LF bot",
            r.lf_radome_bottom_wl_in,
            LF_RADOME_BOTTOM_WL_IN,
            1.5,
        ),
        ("TDR root", r.tdr_cone_fs_in[0], TDR_ROOT_FS_IN, 3.0),
        ("TDR tip", r.tdr_cone_fs_in[1], WP3D_TDR_TIP_FS_IN, 1.5),
        ("TDR WL", r.tdr_center_wl_in, TDR_CENTER_WL_IN, 1.5),
    ] {
        assert!(
            (actual - expected).abs() < tol,
            "{name}: {actual} vs {expected}"
        );
    }
    assert_eq!(r.port_window_glass_count, 9);
    assert_eq!(r.starboard_window_glass_count, 7);
    assert_eq!(r.observer_bubble_count, 5);
    assert!((r.wing_area_m2 - WING_AREA_M2).abs() < 1.2);
    assert!(r.prim_count >= 500 && r.total_triangles > 300_000);
}

#[test]
fn station_conversions_round_trip_and_match_datum() {
    let origin = station_to_m(DATUM_FS_IN, 0.0, DATUM_WL_IN);
    assert!(origin.length() < 1e-6);

    for (fs, bl, wl) in [
        (NOSE_APEX_FS_IN, 0.0, 134.0),
        (265.0, -187.0, 43.2),
        (621.0, 357.2, 146.5),
        (WP3D_TDR_TIP_FS_IN, 0.0, 182.0),
    ] {
        let p = station_to_m(fs, bl, wl);
        assert!((y_to_fs(p.y) - fs).abs() < 1e-3);
        assert!((x_to_bl(p.x) - bl).abs() < 1e-3);
        assert!((z_to_wl(p.z) - wl).abs() < 1e-3);
        let frd = model_to_frd(p.to_array());
        assert!((frd[0] - p.y).abs() < 1e-6);
        assert!((frd[1] - p.x).abs() < 1e-6);
        assert!((frd[2] + p.z).abs() < 1e-6);
    }
}

#[test]
fn nasa_548_hdbk_0001_wing_and_tail_equations_close() {
    for bl in [0.0_f32, 65.0, 187.0, 254.3, 357.2, 594.0] {
        let (le_y, te_y, ..) = wing_station(bl_to_x(bl));
        let le_fs = y_to_fs(le_y);
        let te_fs = y_to_fs(te_y);
        let c15_fs = le_fs + 0.15 * (te_fs - le_fs);
        assert!((c15_fs - WING_FWD_SPAR_FS_IN).abs() < 0.05);
    }
    let (le_mac, te_mac, ..) = wing_station(bl_to_x(254.3));
    assert!((y_to_fs(le_mac) - 545.9).abs() < 0.15);
    assert!(((le_mac - te_mac) / INCH_M - 168.72).abs() < 0.15);

    for bl in [0.0_f32, 32.0, 150.0, 257.0] {
        let (le_y, te_y, ..) = htail_station(bl_to_x(bl));
        let le_fs = y_to_fs(le_y);
        let te_fs = y_to_fs(te_y);
        let c70_fs = le_fs + 0.70 * (te_fs - le_fs);
        assert!((c70_fs - ELEVATOR_HINGE_FS_IN).abs() < 0.05);
    }
    let (v_le, v_te, _) = vtail_station(wl_to_z(207.0));
    assert!(((v_le - v_te) / INCH_M - 192.96).abs() < 0.2);
}

#[test]
fn nacelle_and_gear_clearances_match_lockheed_fig_2_2() {
    assert_eq!(NACELLE_SPECS.len(), 4);
    assert!(((MAIN_AXLE_FS_IN - NOSE_AXLE_FS_IN) - WHEELBASE_IN).abs() < 1e-3);
    assert!((2.0 * INBOARD_NACELLE_BL_IN - MAIN_TREAD_IN).abs() < 1e-3);
    assert!((STATIC_GROUND_ANGLE_DEG - 0.8137).abs() < 0.002);

    let n1 = NACELLE_SPECS[0];
    let n2 = NACELLE_SPECS[1];
    let dy_bl = (n1.bl_in - n2.bl_in).abs();
    let dz_wl = (n1.thrust_wl_in - n2.thrust_wl_in).abs();
    let tip_gap_in = (dy_bl * dy_bl + dz_wl * dz_wl).sqrt() - PROP_DIAMETER_IN;
    assert!((tip_gap_in - 8.81).abs() < 0.15);

    let barrel = interpolate_fuselage(600.0);
    assert!((barrel.half_width_in - FUSELAGE_OUTER_RADIUS_IN).abs() < 1e-3);
    assert!((z_to_wl(fuselage_point(600.0, 0.0).z) - 218.0).abs() < 1e-3);
    assert_eq!(PORT_CABIN_WINDOWS.len(), 9);
    assert_eq!(STARBOARD_CABIN_WINDOWS.len(), 7);
}

#[test]
fn interior_contract_and_package_manifest_defaults_work() {
    let c = wp3d_cockpit_contract();
    assert_eq!(c.crew_stations.len(), 3);
    assert!((c.floor_z_m - wl_to_z(CABIN_FLOOR_WL_IN)).abs() < 1e-5);
    assert_eq!(c.floor_seat_tracks_x_m.len(), FLOOR_SEAT_TRACK_BL_IN.len());
    assert!(c.design_eyepoint_m[1] < c.main_instrument_panel.center_m[1]);
    assert!(c.design_eyepoint_m[1] > fs_to_y(COCKPIT_AFT_BULKHEAD_FS_IN));
    assert!(c.dropsonde_launcher_m[1] > fs_to_y(AFT_PRESSURE_BULKHEAD_FS_IN));

    let mut b = MeshBuilder::new();
    let centre = Vec3::new(1.5, 4.0, 0.3);
    b.label_quad(centre, Vec3::X * 0.2, Vec3::Z * 0.2);
    let pane = centroid_glass_prim("/Wp3d/Glass/TestPane", CABIN_GLASS_MAT, b);
    assert!((pane.rest_to_aircraft.w_axis.truncate().as_vec3() - centre).length() < 1e-4);

    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(wp3d_package_source()) else {
        panic!("invalid syspack.json");
    };
    assert_eq!(manifest["id"], "wp3d");
    let Ok(stage) = wp3d_usda(crate::Wp3dLivery::N43rf) else {
        panic!("wp3d_usda failed");
    };
    assert!(stage.contains("defaultPrim = \"Wp3d\"") && stage.contains("upAxis = \"Z\""));
    assert_eq!(Wp3dLivery::default(), Wp3dLivery::N43rf);
    assert!(Wp3dSkin::new(&[]).is_ok());
}

/// How far `p` lies beyond the outer skin, inches; negative inside. Follows the flattened
/// windshield as well as the round hull.
fn beyond_skin_in(p: Vec3) -> f32 {
    let (fs, bl, wl) = (y_to_fs(p.y), x_to_bl(p.x), z_to_wl(p.z));
    let st = sculpted_fuselage_section(fs);
    let up = wl - st.center_wl_in;
    let rise = if up >= 0.0 {
        st.upper_wl_in - st.center_wl_in
    } else {
        st.center_wl_in - st.lower_wl_in
    };
    let around = |bl: f32, up: f32| (bl / st.half_width_in.max(1.0)).atan2(up / rise.max(1.0));
    // Flattening shifts skin points round the hull, so step to the one in line with `p`.
    let mut theta = around(bl, up);
    let mut skin = sculpted_fuselage_point(fs, theta);
    for _ in 0..12 {
        theta +=
            0.7 * (around(bl, up) - around(x_to_bl(skin.x), z_to_wl(skin.z) - st.center_wl_in));
        skin = sculpted_fuselage_point(fs, theta);
    }
    bl.hypot(up) - x_to_bl(skin.x).hypot(z_to_wl(skin.z) - st.center_wl_in)
}

/// Fails with the worst point of every prim that pokes out through the fuselage skin.
pub(crate) fn assert_inside_skin(prims: &[Wp3dMeshPrim]) {
    let worst = |prim: &Wp3dMeshPrim| {
        let points = prim.vertices.iter().map(|v| {
            let p = Vec3::from_array(v.position).as_dvec3();
            prim.rest_to_aircraft.transform_point3(p).as_vec3()
        });
        let (beyond, p) = points
            .map(|p| (beyond_skin_in(p), p))
            .max_by(|a, b| a.0.total_cmp(&b.0))?;
        (beyond > 0.0).then(|| {
            let [fs, bl, wl] = [y_to_fs(p.y), x_to_bl(p.x), z_to_wl(p.z)];
            let path = &prim.prim_path;
            format!("{path} by {beyond:.2} in at FS {fs:.1} BL {bl:.1} WL {wl:.1}")
        })
    };
    let outside: Vec<String> = prims.iter().filter_map(worst).collect();
    assert!(outside.is_empty(), "poke through the skin: {outside:#?}");
}
