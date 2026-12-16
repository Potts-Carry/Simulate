//! Curved stay at the right pin, T.O. 01-75F-1 fig. 23 (8).
//! The sleeved arc is visible in Z-4986 and the wing negatives.
//! The far end leaves the frame. Its termination and the folding
//! motion within the clear volume of the closed hood are inferred.

use super::{Hardware, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, fair_curve, fixed, mat, turn};
use glam::Quat;

const PIN: Vec3 = Vec3::new(0.2747, 0.3019, 0.7615);
const FOLD: Vec3 = Vec3::new(0.5, 0., -2.72);
const OPEN_MM: [[f32; 3]; 12] = [
    [277.6, 302.1, 766.],
    [282.3, 306.2, 771.5],
    [283.0, 316.5, 774.6],
    [290.5, 327.8, 780.1],
    [299.0, 340.3, 785.9],
    [304.6, 346.2, 787.9],
    [310., 351.6, 787.4],
    [315.7, 357., 784.5],
    [320.4, 361.6, 781.5],
    [332.2, 371.1, 772.1],
    [343.5, 377.7, 761.1],
    [354.1, 379.8, 746.5],
];

fn sleeve(wrap: &mut MeshBuilder, steel: &mut MeshBuilder, curve: &[Vec3]) {
    let Some((&head, &tip)) = curve.first().zip(curve.last()) else {
        return;
    };
    wrap.conduit(curve, 0.0036, 18);
    let collar = |mesh: &mut MeshBuilder, at: Vec3, axis: Vec3| {
        mesh.revolve(
            at,
            axis,
            &[
                [-0.002, 0.00155],
                [-0.0014, 0.0034],
                [-0.0006, 0.0041],
                [0.0031, 0.0041],
                [0.0035, 0.00345],
                [0.0035, 0.00155],
                [-0.002, 0.00155],
            ],
            24,
        );
    };
    if let Some(&[_, b]) = curve.first_chunk::<2>() {
        collar(steel, head, (b - head).normalize());
    }
    if let Some(&[a, _]) = curve.last_chunk::<2>() {
        collar(steel, tip, (a - tip).normalize());
    }
}

pub(super) fn prims(h: &mut Hardware) -> [P38MeshPrim; 2] {
    let mut link = MeshBuilder::new();
    let mut wrap = MeshBuilder::new();
    let closed = Quat::from_scaled_axis(FOLD);
    let points = OPEN_MM.map(|p| PIN + closed * (Vec3::from(p) * 0.001 - PIN));
    let mut path = vec![PIN];
    path.extend(points);
    let line = fair_curve(&path, 7);
    h.alloy.tube(
        PIN + Vec3::Y * 0.00185,
        PIN + Vec3::Y * 0.0048,
        0.0021,
        0.0029,
        20,
    );
    let ball: Vec<_> = (0..=8)
        .map(|j| {
            let (s, c) = (std::f32::consts::PI * j as f32 / 8.).sin_cos();
            [-0.0018 * c, 0.0018 * s.max(0.)]
        })
        .collect();
    link.revolve(PIN, Vec3::Y, &ball, 18);
    // Carry the narrow stem around the pin before the sheath begins.
    if let Some(start) = line.get(..=26) {
        link.conduit(start, 0.00135, 14);
    }
    if let Some(end) = line.get(26..) {
        sleeve(&mut wrap, &mut link, end);
    }
    [
        ("Link", mat([0.46, 0.46, 0.43], 0.83, 0.31), link),
        ("Sleeve", mat([0.68, 0.64, 0.51], 0.03, 0.49), wrap),
    ]
    .map(|(label, material, mesh)| {
        let mut arm = fixed(
            &format!("/P38g/Canopy/OpenBrace/{label}"),
            P38PartRole::CabinExterior,
            material,
            mesh,
        );
        arm.control_joints.push(turn(
            "canopy_hatch",
            PIN,
            -FOLD.normalize(),
            FOLD.length(),
            0.,
        ));
        arm
    })
}
