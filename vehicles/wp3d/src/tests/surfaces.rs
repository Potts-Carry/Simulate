//! Mesh quality, surface continuity, centroid-sorted glazing, rain-free interior glass,
//! true window cutouts, control-surface hinge axes, and OpenUSD `.usda` round-trip tests
//! across all 564+ WP-3D prims.

use std::collections::HashSet;

use glam::{DVec3, Vec3};

use crate::drawing::{INCH_M, x_to_bl, y_to_fs, z_to_wl};
use crate::mesh::{Wp3dMeshPrim, Wp3dPartRole};
use crate::stations::{PORT_CABIN_WINDOWS, STARBOARD_CABIN_WINDOWS, WindowAperture};
use crate::{Wp3dLivery, wp3d_airframe_prims, wp3d_mesh_prims, wp3d_usda};

fn world_pts(prim: &Wp3dMeshPrim) -> Vec<Vec3> {
    prim.vertices
        .iter()
        .map(|v| {
            prim.rest_to_aircraft
                .transform_point3(Vec3::from(v.position).as_dvec3())
                .as_vec3()
        })
        .collect()
}

#[test]
fn all_prims_have_unique_paths_finite_geometry_and_valid_materials() {
    let prims = wp3d_mesh_prims();
    assert!(
        prims.len() >= 500,
        "expected >= 500 WP-3D prims, got {}",
        prims.len()
    );
    let mut seen = HashSet::with_capacity(prims.len());
    let mut total_tris = 0_usize;
    for prim in &prims {
        assert!(
            prim.prim_path.starts_with("/Wp3d/"),
            "bad root: {}",
            prim.prim_path
        );
        assert!(
            seen.insert(prim.prim_path.clone()),
            "duplicate {}",
            prim.prim_path
        );
        total_tris = total_tris.wrapping_add(assert_valid_prim(prim));
    }
    assert!(
        total_tris > 300_000,
        "expected >300k total triangles, got {total_tris}"
    );
}

fn assert_valid_prim(prim: &Wp3dMeshPrim) -> usize {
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
    let n = prim.vertices.len() as u32;
    for &idx in &prim.indices {
        assert!(idx < n, "oob index {idx} >= {n} on {}", prim.prim_path);
    }
    for v in &prim.vertices {
        assert!(
            v.position.iter().all(|c| c.is_finite()),
            "pos {}",
            prim.prim_path
        );
        assert!(
            v.normal.iter().all(|c| c.is_finite()),
            "nrm {}",
            prim.prim_path
        );
        assert!(v.uv.iter().all(|c| c.is_finite()), "uv {}", prim.prim_path);
        let nlen = Vec3::from(v.normal).length();
        assert!(
            nlen > 0.5 && nlen < 1.5,
            "normal ({nlen}) on {}",
            prim.prim_path
        );
    }
    for &[a, b, c] in prim.indices.as_chunks::<3>().0 {
        assert!(
            a != b && b != c && c != a,
            "degenerate tri on {}",
            prim.prim_path
        );
    }
    let m = prim.material;
    assert!(
        m.diffuse_rgb
            .iter()
            .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
    );
    assert!((0.0..=1.0).contains(&m.metallic) && (0.0..=1.0).contains(&m.roughness));
    assert!(m.opacity > 0.0 && m.opacity <= 1.0);
    prim.indices.len() / 3
}

#[test]
fn cabin_glass_uses_centroid_origins_and_interior_glass_is_rain_exempt() {
    let prims = wp3d_mesh_prims();
    let glass: Vec<&Wp3dMeshPrim> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::CabinGlass)
        .collect();
    assert!(
        glass.len() >= 30,
        "expected >= 30 glass prims (24 exterior + interior CoverGlass)"
    );
    let mut exterior_panes = 0_usize;
    let mut interior_covers = 0_usize;
    for pane in glass {
        assert!(
            pane.double_sided,
            "CabinGlass {} must be double_sided",
            pane.prim_path
        );
        if pane.prim_path.starts_with("/Wp3d/Glass/") {
            exterior_panes = exterior_panes.wrapping_add(1);
            let avg = pane
                .vertices
                .iter()
                .map(|v| Vec3::from(v.position))
                .sum::<Vec3>()
                / pane.vertices.len() as f32;
            assert!(
                avg.length() < 0.015,
                "exterior glass {} must be centroid-centered (|avg|={:.4} m)",
                pane.prim_path,
                avg.length()
            );
        } else {
            interior_covers = interior_covers.wrapping_add(1);
            // sim-maplibre excludes interior cover glass from raindrop rendering via path token.
            let rain_exempt =
                pane.prim_path.contains("CoverGlass") || pane.prim_path.contains("InstrumentPanel");
            assert!(
                rain_exempt,
                "interior CabinGlass {} must carry CoverGlass/InstrumentPanel to avoid indoor rain",
                pane.prim_path
            );
        }
    }
    assert_eq!(
        exterior_panes, 23,
        "expected 5 windscreens + 2 eyebrows + 16 cabin panes"
    );
    assert!(
        interior_covers >= 8,
        "expected flight-deck + mission-cabin CoverGlass prims"
    );
}

fn inside_aperture(fs: f32, wl: f32, w: &WindowAperture) -> bool {
    let dx = (fs - w.fs_in) / (0.5 * w.width_in);
    let dz = (wl - w.wl_in) / (0.5 * w.height_in);
    if w.oval {
        dx * dx + dz * dz < 0.85
    } else {
        // The corners are rounded, so test against a superellipse rather than the full box.
        dx.powi(4) + dz.powi(4) < 0.85_f32.powi(4)
    }
}

#[test]
fn exterior_fuselage_skin_has_true_cutouts_at_all_16_cabin_windows() {
    let prims = wp3d_mesh_prims();
    let hull_prims: Vec<&Wp3dMeshPrim> = prims
        .iter()
        .filter(|p| {
            p.prim_path == "/Wp3d/Fuselage/UpperWhite" || p.prim_path == "/Wp3d/Fuselage/LowerGrey"
        })
        .collect();
    assert_eq!(
        hull_prims.len(),
        2,
        "expected UpperWhite + LowerGrey fuselage shells"
    );
    for prim in hull_prims {
        let pts = world_pts(prim);
        for &[i0, i1, i2] in prim.indices.as_chunks::<3>().0 {
            let (Some(&a), Some(&b), Some(&c)) = (
                pts.get(i0 as usize),
                pts.get(i1 as usize),
                pts.get(i2 as usize),
            ) else {
                continue;
            };
            let centroid = (a + b + c) / 3.0;
            let (fs, bl, wl) = (
                y_to_fs(centroid.y),
                x_to_bl(centroid.x),
                z_to_wl(centroid.z),
            );
            if bl.abs() < 40.0 {
                continue;
            }
            let list = if bl < 0.0 {
                PORT_CABIN_WINDOWS
            } else {
                STARBOARD_CABIN_WINDOWS
            };
            for w in list {
                assert!(
                    !inside_aperture(fs, wl, w),
                    "{} triangle centroid at FS={fs:.1} BL={bl:.1} WL={wl:.1} blocks window {}",
                    prim.prim_path,
                    w.id
                );
            }
        }
    }
}

#[test]
fn articulated_surfaces_propellers_and_landmarks_match_contracts() {
    let prims = wp3d_mesh_prims();
    // Rudder swings about vertical +Z hinge axis.
    let rudders: Vec<&Wp3dMeshPrim> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::Rudder)
        .collect();
    assert!(!rudders.is_empty(), "missing Rudder prims");
    for r in rudders {
        assert_eq!(r.custom_hinge_axis, Some(DVec3::Z), "{}", r.prim_path);
    }
    // 4 propeller discs (/Wp3d/PropDisc1..4) and pitchable 4-blade props with +X hinge axis.
    let discs: Vec<&Wp3dMeshPrim> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::PropellerDisc)
        .collect();
    assert_eq!(discs.len(), 4, "expected 4 PropDisc prims");
    for idx in 1..=4 {
        let path = format!("/Wp3d/PropDisc{idx}");
        assert!(discs.iter().any(|p| p.prim_path == path), "missing {path}");
    }
    // Verify /Wp3d/PropDisc2 matches geometry/landmarks.json (FS 427.0, BL -187.0, WL 131.9).
    let Some(disc2) = discs.iter().find(|p| p.prim_path == "/Wp3d/PropDisc2") else {
        panic!("missing /Wp3d/PropDisc2");
    };
    let pts = world_pts(disc2);
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for p in pts {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let ctr = 0.5 * (lo + hi);
    assert!(
        (y_to_fs(ctr.y) - 427.0).abs() < 0.25,
        "PropDisc2 FS={}",
        y_to_fs(ctr.y)
    );
    assert!(
        (x_to_bl(ctr.x) + 187.0).abs() < 0.25,
        "PropDisc2 BL={}",
        x_to_bl(ctr.x)
    );
    assert!(
        (z_to_wl(ctr.z) - 131.9).abs() < 0.25,
        "PropDisc2 WL={}",
        z_to_wl(ctr.z)
    );
    assert!(
        ((hi.z - lo.z) / INCH_M - 162.0).abs() < 0.5,
        "PropDisc2 diameter"
    );

    let blades: Vec<&Wp3dMeshPrim> = prims
        .iter()
        .filter(|p| p.role == Wp3dPartRole::PropellerBlades)
        .collect();
    assert!(
        blades.len() >= 16,
        "expected >= 16 propeller blade prims (4x4)"
    );
    for b in blades {
        assert_eq!(
            b.custom_hinge_axis,
            Some(DVec3::X),
            "blade pitch axis {}",
            b.prim_path
        );
    }
    // Verify 4 Fowler flaps + 2 ailerons + 2 elevators exist with proper roles.
    assert!(prims.iter().any(|p| p.role == Wp3dPartRole::FlapLeft));
    assert!(prims.iter().any(|p| p.role == Wp3dPartRole::FlapRight));
    assert!(prims.iter().any(|p| p.role == Wp3dPartRole::AileronLeft));
    assert!(prims.iter().any(|p| p.role == Wp3dPartRole::AileronRight));
    assert!(prims.iter().any(|p| p.role == Wp3dPartRole::Elevator));
}

#[test]
fn openusd_stage_round_trips_through_parser_with_exact_bindings()
-> Result<(), Box<dyn std::error::Error>> {
    use openusd::sdf::{AbstractData, Path, Value};

    let stage_text = wp3d_usda(Wp3dLivery::N43rf)?;
    let stage = openusd::usda::parse(&stage_text)?;
    let default = stage.get_field(&Path::new("/")?, "defaultPrim")?;
    assert!(matches!(default.as_ref(), Value::Token(t) if t.as_str() == "Wp3d"));
    let up = stage.get_field(&Path::new("/")?, "upAxis")?;
    assert!(matches!(up.as_ref(), Value::Token(t) if t.as_str() == "Z"));

    let prims = wp3d_airframe_prims(Wp3dLivery::N43rf);
    for (idx, prim) in prims.iter().enumerate() {
        let name = prim
            .prim_path
            .trim_start_matches("/Wp3d/")
            .replace('/', "_");
        let mesh = format!("/Wp3d/{name}");
        let mat = format!("{mesh}/Mat_{idx}");
        assert!(
            stage.has_spec(&Path::new(&mesh)?),
            "missing USD Mesh {mesh}"
        );
        assert!(
            stage.has_spec(&Path::new(&mat)?),
            "missing USD Material {mat}"
        );
        let pts = stage.get_field(&Path::new(&format!("{mesh}.points"))?, "default")?;
        let Value::Vec3fVec(points) = pts.as_ref() else {
            return Err(format!("missing points on {mesh}").into());
        };
        assert_eq!(
            points.len(),
            prim.vertices.len(),
            "vertex count mismatch on {mesh}"
        );
        if prim.role == Wp3dPartRole::PropellerDisc {
            let vis = stage.get_field(&Path::new(&format!("{mesh}.visibility"))?, "default")?;
            assert!(matches!(vis.as_ref(), Value::Token(t) if t.as_str() == "invisible"));
        }
    }
    Ok(())
}

/// Nose half-widths, crown, and keel triangulated from `ext_02`, `ext_03`, `ext_04`, and `ext_06`.
/// The former nose was 7 in too wide at each side of the radome joint.
#[test]
fn nose_sections_match_the_photographs() {
    for (fs, half_width, crown, keel) in [
        (118.0_f32, 18.8_f32, 147.4_f32, 115.2_f32),
        (125.0, 24.6, 153.3, 111.2),
        (158.0, 38.7, 169.2, 98.9),
        (172.0, 39.2, 174.0, 94.5),
        (215.0, 51.9, 208.6, 85.9),
    ] {
        let st = crate::fuselage::sculpted_fuselage_section(fs);
        for (name, model, photo) in [
            ("half width", st.half_width_in, half_width),
            ("crown", st.upper_wl_in, crown),
            ("keel", st.lower_wl_in, keel),
        ] {
            assert!(
                (model - photo).abs() < 1.5,
                "FS {fs} {name}: model {model:.1} in, photographs {photo:.1} in"
            );
        }
    }
    // The radome's edge leans aft at the chin, as the canted pressure bulkhead behind it does.
    let edge = crate::fuselage::nose_radome_edge_fs;
    assert!((edge(170.0) - 157.0).abs() < 3.0 && (edge(95.0) - 182.0).abs() < 3.0);
}
