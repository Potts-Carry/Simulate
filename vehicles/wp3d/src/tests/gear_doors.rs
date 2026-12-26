//! Landing-gear doors against the legs and tyres through the whole gear travel.

use std::collections::BTreeSet;

use glam::{DMat4, DQuat, Vec3};

use crate::articulated::Wp3dGearPose;
use crate::drawing::{INBOARD_NACELLE_BL_IN, x_to_bl, y_to_fs, z_to_wl};
use crate::mesh::Wp3dMeshPrim;
use crate::wp3d_mesh_prims;

const STEPS: u32 = 50;

/// A part's triangles in aircraft metres, with their common bounds.
struct Posed {
    path: String,
    triangles: Vec<[Vec3; 3]>,
    low: Vec3,
    high: Vec3,
}

impl Posed {
    fn new(prim: &Wp3dMeshPrim, delta: DMat4) -> Self {
        let place = prim.rest_to_aircraft * delta;
        let at = |i: &u32| {
            let v = prim.vertices[*i as usize].position;
            place.transform_point3(Vec3::from(v).as_dvec3()).as_vec3()
        };
        let triangles: Vec<[Vec3; 3]> = prim
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.each_ref().map(at))
            .collect();
        let points = || triangles.iter().flatten().copied();
        Self {
            path: prim.prim_path.clone(),
            low: points().fold(Vec3::INFINITY, Vec3::min),
            high: points().fold(Vec3::NEG_INFINITY, Vec3::max),
            triangles,
        }
    }

    fn overlaps(&self, low: Vec3, high: Vec3) -> bool {
        self.low.cmple(high).all() && low.cmple(self.high).all()
    }

    /// Where the surfaces of two parts cross, if they do.
    fn crossing(&self, other: &Self) -> Option<Vec3> {
        self.edge_through(other)
            .or_else(|| other.edge_through(self))
    }

    fn edge_through(&self, other: &Self) -> Option<Vec3> {
        self.triangles
            .iter()
            .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
            .filter(|(a, b)| other.overlaps(a.min(*b), a.max(*b)))
            .find_map(|(a, b)| other.triangles.iter().find_map(|t| pierce(a, b, t)))
    }
}

fn pierce(a: Vec3, b: Vec3, &[p, q, r]: &[Vec3; 3]) -> Option<Vec3> {
    let (dir, e1, e2) = (b - a, q - p, r - p);
    let h = dir.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = a - p;
    let u = s.dot(h) / det;
    let across = s.cross(e1);
    let v = dir.dot(across) / det;
    let t = e2.dot(across) / det;
    let inside = u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t);
    inside.then(|| a + dir * t)
}

/// The simulator's door motion: the recorded hinge axis scaled by the door fraction.
fn door_swing(prim: &Wp3dMeshPrim, extension: f64) -> DMat4 {
    let axis = prim.custom_hinge_axis.unwrap_or_default();
    DMat4::from_quat(DQuat::from_scaled_axis(
        axis * Wp3dGearPose::door_fraction(extension),
    ))
}

fn doors_at(prims: &[Wp3dMeshPrim], extension: f64) -> Vec<Posed> {
    prims
        .iter()
        .filter(|p| p.prim_path.contains("GearDoor"))
        .map(|p| Posed::new(p, door_swing(p, extension)))
        .collect()
}

#[test]
fn legs_and_tyres_never_touch_the_doors() {
    let prims = wp3d_mesh_prims();
    let mut clashes = BTreeSet::new();
    for step in 0..=STEPS {
        let extension = f64::from(step) / f64::from(STEPS);
        let pose = Wp3dGearPose {
            extension,
            ..Default::default()
        };
        let doors = doors_at(&prims, extension);
        assert_eq!(doors.len(), 12, "six doors with a liner each");
        for prim in &prims {
            let Some(delta) = pose.delta(&prim.prim_path) else {
                continue;
            };
            let leg = Posed::new(prim, delta);
            for door in doors.iter().filter(|d| d.overlaps(leg.low, leg.high)) {
                if let Some(at) = leg.crossing(door) {
                    clashes.insert(format!(
                        "{extension:.2} {} x {} at FS {:.1} BL {:.1} WL {:.1}",
                        leg.path.trim_start_matches("/Wp3d/Gear/"),
                        door.path.trim_start_matches("/Wp3d/Gear/"),
                        y_to_fs(at.y),
                        x_to_bl(at.x),
                        z_to_wl(at.z)
                    ));
                }
            }
        }
    }
    let list: Vec<&str> = clashes.iter().map(String::as_str).collect();
    assert!(
        list.is_empty(),
        "{} clashes:\n{}",
        list.len(),
        list.join("\n")
    );
}

/// With the gear down the doors hang below the bay they closed (`ext_03`, `ext_05`).
#[test]
fn doors_hang_open_on_the_ground() {
    let prims = wp3d_mesh_prims();
    for (open, shut) in doors_at(&prims, 1.0).iter().zip(doors_at(&prims, 0.0)) {
        let drop_in = z_to_wl(shut.low.z) - z_to_wl(open.low.z);
        assert!(drop_in > 9.0, "{} drops {drop_in:.1} in", open.path);
        let leg = if open.path.contains("Main") {
            INBOARD_NACELLE_BL_IN
        } else {
            0.0
        };
        let nearest = open.triangles.iter().flatten().map(|p| {
            let off = x_to_bl(p.x).abs() - leg;
            if leg == 0.0 {
                x_to_bl(p.x).abs()
            } else {
                off.abs()
            }
        });
        let gap_in = nearest.fold(f32::INFINITY, f32::min);
        assert!(
            gap_in > 9.0,
            "{} hangs {gap_in:.1} in from the leg",
            open.path
        );
    }
}
