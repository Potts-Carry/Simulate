//! Geometry, landmark, winding, OpenUSD round-trip, and full 3-axis gimbal /
//! rotor spin sweep clearance contract tests for `sim-x500`.

use std::path::Path;

use glam::{DMat4, DVec3, Vec3};
use openusd::ar::AssetBuffer;
use openusd::usd::Stage;

use crate::dimensions::{
    ARM_XY_M, GIMBAL_PAN_DEG, GIMBAL_ROLL_DEG, GIMBAL_TILT_DEG, GPS_PUCK_TOP_Z_M, PROP_RADIUS_M,
    ROTOR_HUB_Z_M, ROTOR_SPECS, SKID_CONTACT_Z_M, WHEELBASE_DIAGONAL_M,
};
use crate::{X500MeshPrim, X500PartRole, x500_mesh_prims, x500_usda};

fn world_bounds(prims: &[X500MeshPrim], filter: impl Fn(&X500MeshPrim) -> bool) -> (DVec3, DVec3) {
    let mut min = DVec3::splat(f64::INFINITY);
    let mut max = DVec3::splat(f64::NEG_INFINITY);
    for p in prims.iter().filter(|p| filter(p)) {
        for v in &p.vertices {
            let pt = p
                .rest_to_aircraft
                .transform_point3(Vec3::from_array(v.position).as_dvec3());
            min = min.min(pt);
            max = max.max(pt);
        }
    }
    (min, max)
}

#[test]
fn sourced_dimensions_and_landmarks_match_built_geometry() -> Result<(), Box<dyn std::error::Error>>
{
    let prims = x500_mesh_prims();
    assert!(prims.len() >= 45, "prim count: {}", prims.len());

    // Wheelbase diagonal = 500 mm.
    let r0 = ROTOR_SPECS[0].hub();
    let r1 = ROTOR_SPECS[1].hub();
    let diag = Vec3::new(r0.x - r1.x, r0.y - r1.y, 0.0).length();
    assert!((diag - WHEELBASE_DIAGONAL_M).abs() < 1e-4, "diag={diag}");
    assert!((r0.x - ARM_XY_M).abs() < 1e-5 && (r0.z - ROTOR_HUB_Z_M).abs() < 1e-5);

    // Rotor-to-rotor tip clearance (> 90 mm).
    let adj = Vec3::new(
        ROTOR_SPECS[0].hub().x - ROTOR_SPECS[2].hub().x,
        ROTOR_SPECS[0].hub().y - ROTOR_SPECS[2].hub().y,
        0.0,
    )
    .length();
    assert!(
        adj - 2.0 * PROP_RADIUS_M > 0.09,
        "tip clearance={}",
        adj - 2.0 * PROP_RADIUS_M
    );

    // Ground datum: rubber skid feet sit cleanly at Z = -0.215 m.
    let (gear_min, _) = world_bounds(&prims, |p| p.role == X500PartRole::GearStruts);
    assert!(
        (gear_min.z - f64::from(SKID_CONTACT_Z_M)).abs() < 0.001,
        "skid bottom z={}",
        gear_min.z
    );

    // GPS puck apex sits well above rotor disc plane.
    let (_, gps_max) = world_bounds(&prims, |p| {
        p.prim_path.starts_with("/X500/Avionics/GpsPuck")
    });
    assert!(
        (gps_max.z - f64::from(GPS_PUCK_TOP_Z_M)).abs() < 0.002,
        "gps max z={}",
        gps_max.z
    );

    // Bottom plate underside rests at Z = 0.0 m datum.
    let (plate_min, _) = world_bounds(&prims, |p| p.prim_path == "/X500/Frame/BottomPlate");
    assert!(plate_min.z.abs() < 0.000_5, "plate min z={}", plate_min.z);

    let lm: serde_json::Value = serde_json::from_str(include_str!("../geometry/landmarks.json"))?;
    assert_eq!(
        lm.get("landmarks")
            .and_then(serde_json::Value::as_array)
            .map(Vec::len),
        Some(12)
    );
    Ok(())
}

#[test]
fn single_sided_triangles_have_finite_outward_normals_and_valid_indices() {
    let prims = x500_mesh_prims();
    for p in &prims {
        assert!(!p.vertices.is_empty(), "{}", p.prim_path);
        assert!(
            !p.indices.is_empty() && p.indices.len().is_multiple_of(3),
            "{}",
            p.prim_path
        );
        let n_verts = p.vertices.len() as u32;
        for &idx in &p.indices {
            assert!(idx < n_verts, "bad index in {}", p.prim_path);
        }
        for v in &p.vertices {
            assert!(
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.uv)
                    .all(|c| c.is_finite()),
                "non-finite vertex in {}",
                p.prim_path
            );
        }
        if !p.double_sided {
            let (mut good, mut total) = (0_usize, 0_usize);
            for &[ia, ib, ic] in p.indices.as_chunks::<3>().0 {
                let (Some(va), Some(vb), Some(vc)) = (
                    p.vertices.get(ia as usize),
                    p.vertices.get(ib as usize),
                    p.vertices.get(ic as usize),
                ) else {
                    continue;
                };
                let a = Vec3::from_array(va.position);
                let b = Vec3::from_array(vb.position);
                let c = Vec3::from_array(vc.position);
                let face = (b - a).cross(c - a);
                if face.length_squared() < 1e-16 {
                    continue;
                }
                let avg_n = Vec3::from_array(va.normal)
                    + Vec3::from_array(vb.normal)
                    + Vec3::from_array(vc.normal);
                total = total.wrapping_add(1);
                if face.dot(avg_n) > 0.0 {
                    good = good.wrapping_add(1);
                }
            }
            assert!(
                good * 100 >= total * 95,
                "{}: {good}/{total} outward triangles",
                p.prim_path
            );
        }
    }
}

fn gimbal_matrix(prim: &X500MeshPrim, pan_rad: f64, roll_rad: f64, tilt_rad: f64) -> DMat4 {
    prim.control_joints.iter().fold(DMat4::IDENTITY, |m, j| {
        let value = match j.channel {
            "gimbal_pan" => pan_rad,
            "gimbal_roll" => roll_rad,
            "gimbal_tilt" => tilt_rad,
            _ => 0.0,
        };
        let origin = Vec3::from_array(j.origin_m).as_dvec3();
        let axis = Vec3::from_array(j.axis).as_dvec3().normalize_or_zero();
        m * DMat4::from_translation(origin)
            * DMat4::from_axis_angle(axis, (value - f64::from(j.rest)) * f64::from(j.per_unit))
            * DMat4::from_translation(-origin)
    })
}

#[test]
fn full_gimbal_sweep_clears_ground_battery_plates_and_skids() {
    let prims = x500_mesh_prims();
    let moving: Vec<&X500MeshPrim> = prims
        .iter()
        .filter(|p| {
            p.prim_path.starts_with("/X500/Gimbal/Yaw/")
                || p.prim_path.starts_with("/X500/Gimbal/Roll/")
                || p.prim_path.starts_with("/X500/Gimbal/Pitch/")
        })
        .collect();
    assert!(moving.len() >= 9, "moving gimbal prims={}", moving.len());

    let (bat_min, bat_max) = world_bounds(&prims, |p| p.prim_path == "/X500/Power/LipoPack");
    let (_, damper_max) = world_bounds(&prims, |p| p.prim_path == "/X500/Gimbal/Base/DamperPlate");
    let min_clearance_z = f64::from(SKID_CONTACT_Z_M) + 0.045;

    for pan_deg in [GIMBAL_PAN_DEG[0], -60.0, 0.0, 60.0, GIMBAL_PAN_DEG[1]] {
        for roll_deg in [GIMBAL_ROLL_DEG[0], 0.0, GIMBAL_ROLL_DEG[1]] {
            for tilt_deg in [GIMBAL_TILT_DEG[0], -45.0, 0.0, GIMBAL_TILT_DEG[1]] {
                let (pan, roll, tilt) = (
                    f64::from(pan_deg.to_radians()),
                    f64::from(roll_deg.to_radians()),
                    f64::from(tilt_deg.to_radians()),
                );
                for p in &moving {
                    let xf = gimbal_matrix(p, pan, roll, tilt) * p.rest_to_aircraft;
                    for v in &p.vertices {
                        let pt = xf.transform_point3(Vec3::from_array(v.position).as_dvec3());
                        assert!(
                            pt.z >= min_clearance_z,
                            "gimbal too close to ground at ({pan_deg},{roll_deg},{tilt_deg}) {}: z={}",
                            p.prim_path,
                            pt.z
                        );
                        assert!(
                            pt.z <= 0.0,
                            "gimbal clipped bottom plate at ({pan_deg},{roll_deg},{tilt_deg}) {}: z={}",
                            p.prim_path,
                            pt.z
                        );
                        let inside_bat = pt.x > bat_min.x - 0.002
                            && pt.x < bat_max.x + 0.002
                            && pt.y > bat_min.y - 0.002
                            && pt.y < bat_max.y + 0.002
                            && pt.z > bat_min.z - 0.002
                            && pt.z < bat_max.z + 0.002;
                        assert!(
                            !inside_bat,
                            "gimbal intersected battery at ({pan_deg},{roll_deg},{tilt_deg}) {}: {pt:?}",
                            p.prim_path
                        );
                        if !p.prim_path.starts_with("/X500/Gimbal/Yaw/") {
                            assert!(
                                pt.z <= damper_max.z - 0.012,
                                "Roll/Pitch hit damper plate at ({pan_deg},{roll_deg},{tilt_deg}) {}: z={}",
                                p.prim_path,
                                pt.z
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn rotor_spin_sweep_clears_center_plate_and_gps_puck() {
    let prims = x500_mesh_prims();
    let (_, plate_max) = world_bounds(&prims, |p| p.prim_path == "/X500/Frame/BottomPlate");
    let (_, gps_max) = world_bounds(&prims, |p| p.prim_path == "/X500/Avionics/GpsPuck");
    let (gps_min, _) = world_bounds(&prims, |p| p.prim_path == "/X500/Avionics/GpsPuck");
    let plate_corner_r = plate_max.x.hypot(plate_max.y);

    for p in prims
        .iter()
        .filter(|p| p.role == X500PartRole::PropellerBlades)
    {
        let hub = p.rest_to_aircraft.transform_point3(DVec3::ZERO);
        let max_r = p
            .vertices
            .iter()
            .map(|v| {
                let pt = p
                    .rest_to_aircraft
                    .transform_point3(Vec3::from_array(v.position).as_dvec3());
                (pt - hub).truncate().length()
            })
            .fold(0.0_f64, f64::max);
        assert!(
            hub.truncate().length() - max_r > plate_corner_r * 0.85,
            "rotor {} clips center plate",
            p.prim_path
        );
        assert!(
            hub.z < gps_min.z - 0.05 || hub.y.abs() > 0.1,
            "rotor {} too close to GPS puck (gps_max={gps_max:?})",
            p.prim_path
        );
    }
}

struct SingleBufferResolver {
    name: String,
    bytes: AssetBuffer,
}

impl openusd::ar::Resolver for SingleBufferResolver {
    fn create_identifier(
        &self,
        asset_path: &str,
        _anchor: Option<&openusd::ar::ResolvedPath>,
    ) -> String {
        asset_path.to_owned()
    }

    fn resolve(&self, asset_path: &str) -> Option<openusd::ar::ResolvedPath> {
        (asset_path == self.name).then(|| openusd::ar::ResolvedPath::new(self.name.clone()))
    }

    fn resolve_for_new_asset(&self, asset_path: &str) -> Option<openusd::ar::ResolvedPath> {
        Some(openusd::ar::ResolvedPath::new(asset_path.to_owned()))
    }

    fn open_asset(
        &self,
        _resolved: &openusd::ar::ResolvedPath,
    ) -> std::io::Result<Box<dyn openusd::ar::Asset>> {
        Ok(Box::new(std::io::Cursor::new(self.bytes.clone())))
    }

    fn in_memory_identifier<'a>(&self, asset_path: &'a str) -> std::borrow::Cow<'a, str> {
        std::borrow::Cow::Owned(asset_path.to_owned())
    }

    fn get_modification_timestamp(
        &self,
        _path: &str,
        _resolved: &openusd::ar::ResolvedPath,
    ) -> Option<std::time::SystemTime> {
        None
    }

    fn identity(&self) -> String {
        "sim-x500-test".to_owned()
    }
}

#[test]
fn openusd_stage_roundtrips_hierarchy_and_matches_committed_asset()
-> Result<(), Box<dyn std::error::Error>> {
    let text = x500_usda()?;
    let asset_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/x500.usda");
    let stage = Stage::builder()
        .schema_registry(openusd_schemas::schema_registry())
        .resolver(SingleBufferResolver {
            name: "x500.usda".to_owned(),
            bytes: AssetBuffer::from(text.clone().into_bytes()),
        })
        .open("x500.usda")?;
    assert!(stage.prim("/X500").is_ok());
    for i in 0..4 {
        assert!(stage.prim(format!("/X500/Rotors/Rotor{i}/Blades")).is_ok());
    }
    assert!(stage.prim("/X500/Gimbal/Base").is_ok());
    assert!(stage.prim("/X500/Gimbal/Base/Yaw").is_ok());
    assert!(stage.prim("/X500/Gimbal/Base/Yaw/Roll").is_ok());
    assert!(
        stage
            .prim("/X500/Gimbal/Base/Yaw/Roll/Pitch/CameraBody")
            .is_ok()
    );

    if asset_path.exists() {
        let on_disk = std::fs::read_to_string(&asset_path)?;
        assert_eq!(
            text, on_disk,
            "vehicles/x500/assets/x500.usda is stale; rerun write_x500_usda"
        );
    }
    Ok(())
}

#[test]
#[ignore = "writes vehicles/x500/assets/x500.usda from sim-x500"]
fn write_x500_usda() -> Result<(), Box<dyn std::error::Error>> {
    let text = x500_usda()?;
    let asset_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/x500.usda");
    if let Some(parent) = asset_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&asset_path, text)?;
    Ok(())
}
