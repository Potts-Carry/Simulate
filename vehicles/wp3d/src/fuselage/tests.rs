//! Verification tests for the WP-3D exterior airframe, true cutouts, centroid glazing,
//! wings/empennage dimensions, and iconic NOAA scientific equipment.

use glam::Vec3;

use crate::drawing::{INCH_M, VTAIL_CAP_WL_IN, WP3D_HULL_LENGTH_IN, x_to_bl, y_to_fs, z_to_wl};
use crate::fuselage::fuselage_prims;
use crate::fuselage::windshield_spec::{EYEBROW_SPECS, NOSE_BAY_FS_IN, NOSE_BAY_HALF_BL_IN};
use crate::mesh::{Wp3dMeshPrim, Wp3dPartRole};
use crate::stations::{
    CABIN_GLASS_MAT, PORT_CABIN_WINDOWS, STARBOARD_CABIN_WINDOWS, interpolate_fuselage,
};

fn world_points(prim: &Wp3dMeshPrim) -> Vec<Vec3> {
    prim.vertices
        .iter()
        .map(|v| {
            prim.rest_to_aircraft
                .transform_point3(Vec3::from_array(v.position).as_dvec3())
                .as_vec3()
        })
        .collect()
}

fn tri_centroids(prim: &Wp3dMeshPrim) -> Vec<Vec3> {
    let pts = world_points(prim);
    prim.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|&[a, b, c]| {
            let pa = *pts.get(a as usize)?;
            let pb = *pts.get(b as usize)?;
            let pc = *pts.get(c as usize)?;
            Some((pa + pb + pc) / 3.0)
        })
        .collect()
}

#[test]
fn exterior_mesh_buffers_are_valid_and_rich() {
    let prims = fuselage_prims();
    assert!(
        prims.len() >= 55,
        "expected rich exterior prim count, got {}",
        prims.len()
    );
    let mut total_verts = 0_usize;
    let mut total_tris = 0_usize;
    for prim in &prims {
        assert!(
            !prim.vertices.is_empty(),
            "empty vertices on {}",
            prim.prim_path
        );
        assert!(
            !prim.indices.is_empty(),
            "empty indices on {}",
            prim.prim_path
        );
        assert_eq!(
            prim.indices.len() % 3,
            0,
            "non-tri indices on {}",
            prim.prim_path
        );
        assert!(
            prim.prim_path.starts_with("/Wp3d/"),
            "bad prim path {}",
            prim.prim_path
        );
        for v in &prim.vertices {
            assert!(
                v.position.iter().all(|x| x.is_finite()),
                "non-finite pos on {}",
                prim.prim_path
            );
            assert!(
                v.normal.iter().all(|x| x.is_finite()),
                "non-finite nrm on {}",
                prim.prim_path
            );
        }
        let n = prim.vertices.len() as u32;
        assert!(
            prim.indices.iter().all(|&i| i < n),
            "oob index on {}",
            prim.prim_path
        );
        total_verts += prim.vertices.len();
        total_tris += prim.indices.len() / 3;
    }
    assert!(
        total_tris > 15_000,
        "expected high exterior triangle fidelity, got {total_tris}"
    );
    assert!(
        total_verts > 10_000,
        "expected high exterior vertex fidelity, got {total_verts}"
    );
}

#[test]
fn all_23_glass_panes_use_centroid_transforms() {
    let prims = fuselage_prims();
    let glass: Vec<&Wp3dMeshPrim> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::CabinGlass)
        .collect();
    assert_eq!(
        glass.len(),
        23,
        "expected 5 windshield + 2 eyebrow + 16 cabin panes"
    );
    for pane in glass {
        assert!(
            pane.double_sided,
            "glass pane {} must be double_sided",
            pane.prim_path
        );
        assert_eq!(
            pane.material, CABIN_GLASS_MAT,
            "wrong glass mat on {}",
            pane.prim_path
        );
        let avg_local: Vec3 = pane
            .vertices
            .iter()
            .map(|v| Vec3::from_array(v.position))
            .sum::<Vec3>()
            / pane.vertices.len() as f32;
        assert!(
            avg_local.length() < 1e-3,
            "glass pane {} not centroid-recentered (local avg = {:?})",
            pane.prim_path,
            avg_local
        );
    }
}

#[test]
fn true_cutouts_leave_no_opaque_skin_behind_windows_or_nose_bay() {
    let prims = fuselage_prims();
    let upper = prims
        .iter()
        .find(|p| p.prim_path == "/Wp3d/Fuselage/UpperWhite")
        .expect("UpperWhite prim");
    let lower = prims
        .iter()
        .find(|p| p.prim_path == "/Wp3d/Fuselage/LowerGrey")
        .expect("LowerGrey prim");

    let upper_tris = tri_centroids(upper);
    for (side, wins) in [
        (-1.0_f32, PORT_CABIN_WINDOWS),
        (1.0, STARBOARD_CABIN_WINDOWS),
    ] {
        for w in wins {
            let blocked = upper_tris.iter().any(|&c| {
                if c.x * side <= 0.4 {
                    return false;
                }
                let dfs = (y_to_fs(c.y) - w.fs_in) / (0.40 * w.width_in);
                let dwl = (z_to_wl(c.z) - w.wl_in) / (0.40 * w.height_in);
                dfs * dfs + dwl * dwl < 1.0
            });
            assert!(
                !blocked,
                "opaque UpperWhite skin detected behind window {}",
                w.id
            );
        }
    }
    for spec in &EYEBROW_SPECS {
        let blocked = upper_tris.iter().any(|&c| {
            let fs = y_to_fs(c.y);
            let wl = z_to_wl(c.z);
            let bl = x_to_bl(c.x);
            fs > spec.fs_range.0 + 2.5
                && fs < spec.fs_range.1 - 2.0
                && bl * spec.side > 26.0
                && bl * spec.side < 34.0
                && wl > 192.0
                && wl < 197.0
        });
        assert!(
            !blocked,
            "opaque UpperWhite skin detected behind eyebrow {}",
            spec.name
        );
    }
    let lower_tris = tri_centroids(lower);
    let bay_blocked = lower_tris.iter().any(|&c| {
        let fs = y_to_fs(c.y);
        let bl = x_to_bl(c.x).abs();
        fs > NOSE_BAY_FS_IN.0 + 2.0
            && fs < NOSE_BAY_FS_IN.1 - 2.0
            && bl < NOSE_BAY_HALF_BL_IN - 2.0
            && z_to_wl(c.z) < 110.0
    });
    assert!(
        !bay_blocked,
        "opaque LowerGrey skin detected inside nose gear bay"
    );
}

#[test]
fn airframe_dimensions_match_blueprint() {
    let prims = fuselage_prims();
    let wing_pts: Vec<Vec3> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::WingStructure)
        .flat_map(world_points)
        .collect();
    let wing_span_in = (wing_pts
        .iter()
        .map(|p| p.x)
        .fold(f32::NEG_INFINITY, f32::max)
        - wing_pts.iter().map(|p| p.x).fold(f32::INFINITY, f32::min))
        / INCH_M;
    assert!(
        (wing_span_in - 1196.0).abs() < 0.2,
        "wing span {wing_span_in} in != 1196.0"
    );

    let hull_pts: Vec<Vec3> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::CabinExterior && !p.prim_path.contains("GustProbe"))
        .flat_map(world_points)
        .collect();
    let hull_len_in = (hull_pts
        .iter()
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max)
        - hull_pts.iter().map(|p| p.y).fold(f32::INFINITY, f32::min))
        / INCH_M;
    assert!(
        (hull_len_in - WP3D_HULL_LENGTH_IN).abs() < 0.2,
        "hull length {hull_len_in} in != {WP3D_HULL_LENGTH_IN}"
    );

    let htail_pts: Vec<Vec3> = prims
        .iter()
        .filter(|p| p.prim_path.contains("HorizontalTail"))
        .flat_map(world_points)
        .collect();
    let htail_span_in = (htail_pts
        .iter()
        .map(|p| p.x)
        .fold(f32::NEG_INFINITY, f32::max)
        - htail_pts.iter().map(|p| p.x).fold(f32::INFINITY, f32::min))
        / INCH_M;
    assert!(
        (htail_span_in - 514.0).abs() < 0.2,
        "htail span {htail_span_in} in != 514.0"
    );

    let fin_pts: Vec<Vec3> = prims
        .iter()
        .filter(|p| p.prim_path.contains("VerticalTail"))
        .flat_map(world_points)
        .collect();
    let fin_top_wl = z_to_wl(
        fin_pts
            .iter()
            .map(|p| p.z)
            .fold(f32::NEG_INFINITY, f32::max),
    );
    assert!(
        (fin_top_wl - VTAIL_CAP_WL_IN).abs() < 0.2,
        "fin top WL {fin_top_wl} != {VTAIL_CAP_WL_IN}"
    );
}

#[test]
fn noaa_gust_probes_match_asymmetric_positions() {
    let prims = fuselage_prims();
    // Starboard nose gust probe is strictly on starboard (+X) and reaches FS 14 (`design/wp3d_photos.json`).
    let nose_probe_tip = prims
        .iter()
        .find(|p| p.prim_path == "/Wp3d/Probes/NoseGustProbeTip")
        .expect("NoseGustProbeTip");
    let tip_pts = world_points(nose_probe_tip);
    assert!(
        tip_pts.iter().all(|p| p.x > 0.3),
        "nose gust probe must be starboard-offset"
    );
    let tip_fs = y_to_fs(
        tip_pts
            .iter()
            .map(|p| p.y)
            .fold(f32::NEG_INFINITY, f32::max),
    );
    assert!(
        (tip_fs - 14.0).abs() < 0.5,
        "nose gust probe tip FS {tip_fs} != 14.0"
    );

    // Port wingtip gust probe is strictly on port (-X).
    let wt_probe = prims
        .iter()
        .find(|p| p.prim_path == "/Wp3d/Probes/PortWingtipGustProbeTip")
        .expect("PortWingtipGustProbeTip");
    assert!(world_points(wt_probe).iter().all(|p| p.x < -14.5));
}

#[test]
fn skin_triangles_beside_the_windows_follow_the_round_hull() {
    // Long ear-cut triangles once cut three inches inside the skin and showed through the
    // cabin lining, and read as flat facets from outside.
    let prims = fuselage_prims();
    let skin = prims
        .iter()
        .find(|p| p.prim_path == "/Wp3d/Fuselage/UpperWhite")
        .expect("upper skin");
    let point = |i: u32| {
        let v = skin.vertices[i as usize].position;
        skin.rest_to_aircraft
            .transform_point3(Vec3::from_array(v).as_dvec3())
            .as_vec3()
    };
    for tri in skin.indices.as_chunks::<3>().0 {
        let centre = tri.map(point).iter().sum::<Vec3>() / 3.0;
        let (fs, bl, wl) = (y_to_fs(centre.y), x_to_bl(centre.x), z_to_wl(centre.z));
        if !(330.0..900.0).contains(&fs) {
            continue;
        }
        let st = interpolate_fuselage(fs);
        let radius = (bl / st.half_width_in).hypot((wl - st.center_wl_in) / st.half_width_in);
        assert!(
            radius > 0.985,
            "skin cuts {:.1} in inside the hull at FS={fs:.1} BL={bl:.1} WL={wl:.1}",
            (1.0 - radius) * st.half_width_in
        );
    }
}
