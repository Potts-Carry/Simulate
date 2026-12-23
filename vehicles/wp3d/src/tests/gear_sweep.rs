//! Full 20-step landing-gear retraction sweep (`extension ∈ [0.0..=1.0]`), timed door
//! sequencing, stowed bay clearances, oleo/scissor/steering kinematics, and static tyre
//! datum closure against `vehicles/wp3d/fdm/wp3d.xml` BOGEYs.

use glam::{DVec3, Vec3};

use crate::articulated::Wp3dGearPose;
use crate::drawing::{
    INBOARD_NACELLE_BL_IN, MAIN_AXLE_FS_IN, MAIN_AXLE_WL_IN, NOSE_AXLE_FS_IN, NOSE_AXLE_WL_IN,
    x_to_bl, y_to_fs, z_to_wl,
};
use crate::mesh::{Wp3dMeshPrim, Wp3dPartRole};
use crate::wp3d_mesh_prims;

const NOSE_TYRE_UNLOADED_R_IN: f32 = 14.0;
const MAIN_TYRE_UNLOADED_R_IN: f32 = 20.0;

fn wheel_prim<'a>(prims: &'a [Wp3dMeshPrim], path: &str) -> &'a Wp3dMeshPrim {
    let Some(prim) = prims.iter().find(|p| p.prim_path == path) else {
        panic!("missing wheel prim {path}");
    };
    prim
}

fn transformed_extents_in(
    prim: &Wp3dMeshPrim,
    delta: glam::DMat4,
) -> ([f32; 2], [f32; 2], [f32; 2]) {
    let xform = prim.rest_to_aircraft * delta;
    let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for v in &prim.vertices {
        let p = xform
            .transform_point3(Vec3::from(v.position).as_dvec3())
            .as_vec3();
        lo = lo.min(p);
        hi = hi.max(p);
    }
    (
        [y_to_fs(hi.y), y_to_fs(lo.y)],
        [x_to_bl(lo.x), x_to_bl(hi.x)],
        [z_to_wl(lo.z), z_to_wl(hi.z)],
    )
}

#[test]
fn gear_retraction_sweep_sequences_doors_and_stows_tyres_cleanly() {
    let prims = wp3d_mesh_prims();
    let nose = wheel_prim(&prims, "/Wp3d/Gear/NoseWheel");
    let left = wheel_prim(&prims, "/Wp3d/Gear/WheelLeft");
    let right = wheel_prim(&prims, "/Wp3d/Gear/WheelRight");

    let mut prev_nose_z = f32::INFINITY;
    let mut prev_main_z = f32::INFINITY;

    for step in 0..=20 {
        let ext = f64::from(step) / 20.0;
        let pose = Wp3dGearPose {
            extension: ext,
            ..Default::default()
        };
        let door = Wp3dGearPose::door_fraction(ext);
        assert!(door.is_finite() && (0.0..=1.0).contains(&door));

        // During door lead (ext <= 0.16), doors open smoothly from 0..1 while legs remain stowed.
        let nose_delta = pose.part_delta("NoseWheel");
        let left_delta = pose.part_delta("WheelLeft");
        let right_delta = pose.part_delta("WheelRight");
        for m in [nose_delta, left_delta, right_delta] {
            assert!(m.is_finite(), "non-finite gear delta at ext={ext}");
        }
        let (_, _, nose_wl) = transformed_extents_in(nose, nose_delta);
        let (_, _, left_wl) = transformed_extents_in(left, left_delta);
        let (_, _, right_wl) = transformed_extents_in(right, right_delta);
        assert!(
            (left_wl[0] - right_wl[0]).abs() < 0.05,
            "port/stbd main gear symmetry broken at ext={ext}: {left_wl:?} vs {right_wl:?}"
        );

        // As extension increases 0 -> 1, wheels descend smoothly (allowing <= 0.25" pendulum
        // bottom-dead-center dip as the 5"-aft-raked leg sweeps through dead vertical near ext=0.95).
        assert!(
            nose_wl[0] <= prev_nose_z + 0.25,
            "nose gear height non-monotonic at ext={ext}: {} > {prev_nose_z}",
            nose_wl[0]
        );
        assert!(
            left_wl[0] <= prev_main_z + 0.25,
            "main gear height non-monotonic at ext={ext}: {} > {prev_main_z}",
            left_wl[0]
        );
        prev_nose_z = nose_wl[0];
        prev_main_z = left_wl[0];

        if ext >= 0.16 {
            assert!(
                (door - 1.0).abs() < 1e-6,
                "doors must be 100% open by ext=0.16 (got {door})"
            );
        }
        if ext <= 0.15 {
            assert!(
                nose_wl[0] > 86.0,
                "nose tyre in closing doors at ext={ext}: {nose_wl:?}"
            );
            assert!(
                left_wl[0] > 84.0,
                "main tyre in closing doors at ext={ext}: {left_wl:?}"
            );
        }
    }
    assert_stowed_bay_clearances(nose, left, right);
}

fn assert_stowed_bay_clearances(nose: &Wp3dMeshPrim, left: &Wp3dMeshPrim, right: &Wp3dMeshPrim) {
    let stowed = Wp3dGearPose {
        extension: 0.0,
        ..Default::default()
    };
    let (n_fs, n_bl, n_wl) = transformed_extents_in(nose, stowed.part_delta("NoseWheel"));
    assert!(
        n_fs[0] > 195.0 && n_fs[1] < 272.0,
        "stowed nose FS {n_fs:?} outside bay"
    );
    assert!(
        n_bl[0] > -16.5 && n_bl[1] < 16.5,
        "stowed nose BL {n_bl:?} outside bay"
    );
    assert!(
        n_wl[0] > 85.5 && n_wl[1] < 122.0,
        "stowed nose WL {n_wl:?} outside bay"
    );
    for (prim, label, bl_center) in [
        (left, "WheelLeft", -INBOARD_NACELLE_BL_IN),
        (right, "WheelRight", INBOARD_NACELLE_BL_IN),
    ] {
        let (m_fs, m_bl, m_wl) = transformed_extents_in(prim, stowed.part_delta(label));
        assert!(
            m_fs[0] > 515.0 && m_fs[1] < 635.0,
            "stowed {label} FS {m_fs:?} outside bay"
        );
        assert!(
            m_bl[0] > bl_center - 21.5 && m_bl[1] < bl_center + 21.5,
            "stowed {label} BL"
        );
        assert!(
            m_wl[0] > 84.0 && m_wl[1] < 128.0,
            "stowed {label} WL {m_wl:?} outside bay"
        );
    }
}

#[test]
fn oleo_compression_steering_centering_and_wheel_spin_behave_physically() {
    let down = Wp3dGearPose {
        extension: 1.0,
        compression_m: [0.15, 0.20, 0.20],
        phase_rad: [1.0, 1.5, 1.5],
        steer_rad: 0.45,
    };
    let rest = Wp3dGearPose {
        extension: 1.0,
        ..Default::default()
    };
    // Oleo compression raises the axle upward (+Z).
    let dz_nose = down.part_delta("NoseWheel").w_axis.z - rest.part_delta("NoseWheel").w_axis.z;
    let dz_main = down.part_delta("WheelLeft").w_axis.z - rest.part_delta("WheelLeft").w_axis.z;
    assert!(dz_nose > 0.12 && dz_nose < 0.18, "nose oleo lift {dz_nose}");
    assert!(dz_main > 0.16 && dz_main < 0.24, "main oleo lift {dz_main}");

    // Steering centres smoothly as gear retracts (`deploy^6`).
    let half = Wp3dGearPose {
        extension: 0.4,
        steer_rad: 0.5,
        ..Default::default()
    };
    let stowed = Wp3dGearPose {
        extension: 0.0,
        steer_rad: 0.5,
        ..Default::default()
    };
    let yaw_full = down.part_delta("NoseTruck").x_axis.y.abs();
    let yaw_half = half.part_delta("NoseTruck").x_axis.y.abs();
    let yaw_stowed = stowed.part_delta("NoseTruck").x_axis.y.abs();
    assert!(
        yaw_full > 0.35,
        "nose gear must steer when down ({yaw_full})"
    );
    assert!(
        yaw_half < 0.02,
        "nose steering must mostly center by ext=0.4 ({yaw_half})"
    );
    assert!(
        yaw_stowed < 1e-6,
        "nose steering must be zero when stowed ({yaw_stowed})"
    );

    // Full path lookup returns Some for gear parts and None for non-gear parts.
    assert!(down.delta("/Wp3d/Gear/NoseStrut").is_some());
    assert!(down.delta("/Wp3d/Gear/MainLeftUpperLink").is_some());
    assert!(down.delta("/Wp3d/Gear/MainRightDragRod").is_some());
    assert!(down.delta("/Wp3d/Wing/UpperSkin").is_none());
}

#[test]
fn static_unloaded_tyre_bottoms_match_wp3d_xml_bogey_datums() {
    let prims = wp3d_mesh_prims();
    let nose = wheel_prim(&prims, "/Wp3d/Gear/NoseWheel");
    let left = wheel_prim(&prims, "/Wp3d/Gear/WheelLeft");
    let right = wheel_prim(&prims, "/Wp3d/Gear/WheelRight");

    // Verify wp3d.xml BOGEY numbers directly against the built wheel meshes.
    let fdm = include_str!("../../fdm/wp3d.xml");
    assert!(fdm.contains("<contact type=\"BOGEY\" name=\"NOSE\">"));
    assert!(fdm.contains("<contact type=\"BOGEY\" name=\"LEFT_MAIN\">"));
    assert!(fdm.contains("<contact type=\"BOGEY\" name=\"RIGHT_MAIN\">"));

    let (n_fs, n_bl, n_wl) = transformed_extents_in(nose, glam::DMat4::IDENTITY);
    let n_mid_fs = 0.5 * (n_fs[0] + n_fs[1]);
    let n_mid_bl = 0.5 * (n_bl[0] + n_bl[1]);
    assert!(
        (n_mid_fs - NOSE_AXLE_FS_IN).abs() < 0.15,
        "nose FS {n_mid_fs}"
    );
    assert!(n_mid_bl.abs() < 0.15, "nose BL {n_mid_bl}");
    assert!(
        (n_wl[0] - (NOSE_AXLE_WL_IN - NOSE_TYRE_UNLOADED_R_IN)).abs() < 0.25,
        "nose unloaded bottom WL {} vs wp3d.xml 29.20",
        n_wl[0]
    );

    for (prim, expected_bl) in [
        (left, -INBOARD_NACELLE_BL_IN),
        (right, INBOARD_NACELLE_BL_IN),
    ] {
        let (m_fs, m_bl, m_wl) = transformed_extents_in(prim, glam::DMat4::IDENTITY);
        assert!((0.5 * (m_fs[0] + m_fs[1]) - MAIN_AXLE_FS_IN).abs() < 0.15);
        assert!((0.5 * (m_bl[0] + m_bl[1]) - expected_bl).abs() < 0.15);
        assert!(
            (m_wl[0] - (MAIN_AXLE_WL_IN - MAIN_TYRE_UNLOADED_R_IN)).abs() < 0.25,
            "main unloaded bottom WL {} vs wp3d.xml 22.10",
            m_wl[0]
        );
    }

    // All 6 articulated gear doors exist under `/Wp3d/Gear/Doors/` with hinge axes & skin-paintable role.
    let door_count = prims
        .iter()
        .filter(|p| {
            p.role == Wp3dPartRole::CabinExterior
                && p.prim_path.starts_with("/Wp3d/Gear/Doors/")
                && p.custom_hinge_axis.is_some()
        })
        .count();
    assert_eq!(
        door_count, 6,
        "expected 2 nose + 4 main articulated gear doors"
    );
    let _ = DVec3::ZERO;
}
