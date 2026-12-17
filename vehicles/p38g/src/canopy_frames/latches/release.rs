//! The rollers, external tabs and serrated thumb pieces are paired
//! across the open wing negatives and Z-4986. The pad depth, bracket
//! returns and the fluting between visible ridges are estimates.

use glam::Vec3;

use super::{Hardware, MeshBuilder, bow_section};

pub(super) fn build(h: &mut Hardware, y: f32, side: f32) {
    let (p, _, _) = bow_section(y, side * 0.64);
    let axis = Vec3::new(0.77 * side, 0., -0.638).normalize();
    let aft = Vec3::NEG_Y;
    let normal = Vec3::Y.cross(axis) * side;
    let pin = Vec3::new(side * 0.184, 0.3184, 0.856);
    let anchor = pin - aft * 0.014;
    h.cast
        .casting(anchor, axis * 0.032, normal * 0.011, aft * 0.005, 0.006);
    h.cast.tube(anchor, p + normal * 0.020, 0.013, 0.011, 18);
    h.alloy.revolve(
        pin,
        axis,
        &[
            [-0.027, 0.0069],
            [-0.027, 0.015],
            [-0.026, 0.0175],
            [-0.024, 0.018],
            [-0.0235, 0.0157],
            [-0.0225, 0.0141],
            [-0.020, 0.0138],
            [0.0245, 0.0138],
            [0.0255, 0.0135],
            [0.026, 0.0125],
            [0.026, 0.0115],
            [0.024, 0.011],
            [0.024, 0.0069],
            [-0.027, 0.0069],
        ],
        40,
    );
    h.steel
        .tube(pin - axis * 0.029, pin + axis * 0.026, 0.0068, 0.0068, 24);
    h.steel
        .tube(pin + axis * 0.0225, pin + axis * 0.0245, 0.0113, 0.0113, 28);
    for sign in [-1., 1.] {
        let q = anchor + axis * (sign * 0.029) + aft * 0.004;
        h.steel.screw(q, aft, 0.0037, sign * 0.9);
    }
    let lip = Vec3::new(side * 0.204, 0.3258, 0.8294);
    h.cast.casting(
        lip,
        Vec3::X * 0.0148,
        Vec3::Z * 0.0049,
        aft * 0.0032,
        0.0035,
    );
    h.cast.casting(
        lip - Vec3::X * side * 0.008 + Vec3::Z * 0.005,
        axis * 0.010,
        normal * 0.0055,
        aft * 0.003,
        0.003,
    );
    h.rubber.revolve(
        pin,
        axis,
        &[
            [0.024, 0.007],
            [0.024, 0.0115],
            [0.0256, 0.0115],
            [0.0256, 0.007],
            [0.024, 0.007],
        ],
        32,
    );
    thumb(&mut h.alloy, pin, axis, normal);
}

fn thumb(mesh: &mut MeshBuilder, p: Vec3, axis: Vec3, n: Vec3) {
    let at = |s: f32| p + axis * (0.010 + s * 0.017);
    let depth = |s: f32| 0.025 - 0.006 * s.powi(2);
    let ribs: Vec<_> = (-11_i32..=11)
        .map(|i| {
            let s = i as f32 / 11.;
            let peak = depth(s) + if i % 2 == 0 { 0.0013 } else { -0.0009 };
            let b = at(s);
            [
                (0.010, 0.007),
                (0.014, 0.008),
                (0.016, 0.007),
                (depth(s) - 0.002, 0.0054),
                (peak, 0.005),
                (peak, -0.0088),
                (0.016, -0.009),
                (0.010, -0.008),
            ]
            .map(|(inset, y)| b + n * inset + Vec3::Y * y)
            .to_vec()
        })
        .collect();
    mesh.loft(&ribs, true, crate::mesh::Inside::Axis);
    mesh.casting(
        p + n * 0.0135 + axis * 0.010,
        axis * 0.0185,
        Vec3::Y * 0.009,
        n * 0.0015,
        0.002,
    );
}

pub(super) fn tabs() -> super::P38MeshPrim {
    let mut tabs = MeshBuilder::new();
    for side in [-1., 1.] {
        let along = Vec3::new(0.77 * side, 0., -0.638).normalize();
        external(&mut tabs, side, along, Vec3::Y.cross(along) * side);
    }
    super::fixed(
        "/P38g/Canopy/OuterTabs",
        super::P38PartRole::CabinExterior,
        super::mat([0.27, 0.25, 0.21], 0.52, 0.36),
        tabs,
    )
}

fn external(mesh: &mut MeshBuilder, side: f32, along: Vec3, n: Vec3) {
    let at = Vec3::new(side * 0.185, 0.359, 0.883);
    mesh.casting(
        at + n * 0.003,
        along * 0.010,
        Vec3::Y * 0.004,
        n * 0.0025,
        0.003,
    );
    mesh.casting(
        at - n * 0.005,
        Vec3::Y * 0.008,
        n * 0.0085,
        along * 0.0021,
        0.0048,
    );
    mesh.casting(
        at - n * 0.005 + along * 0.010,
        along * 0.009,
        Vec3::Y * 0.007,
        n * 0.0017,
        0.0028,
    );
    mesh.screw(at - along * 0.002 + n * 0.002, -along, 0.0023, 0.27 * side);
}
