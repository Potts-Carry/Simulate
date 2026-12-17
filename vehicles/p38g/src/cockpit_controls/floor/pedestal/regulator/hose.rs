//! The bright collars locate the ends of the corrugated section. Cubic
//! bends share the collar tangents. A turn tighter than the outside radius
//! would fold the inside of the elbow through itself.

use super::{Inside, MeshBuilder, Vec3, X, Y, Z};
use std::f32::consts::TAU;

const OUTLET: Vec3 = Vec3::new(-0.004, 0.544, -0.0965);
const CLAMP: Vec3 = Vec3::new(0.0025, 0.512, -0.109);

fn curve(a: Vec3, b: Vec3, na: Vec3, nb: Vec3, steps: i32) -> Vec<(Vec3, Vec3)> {
    let c = a + na;
    let d = b - nb;
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let p = a.lerp(c, t).lerp(c.lerp(d, t), t);
            let q = c.lerp(d, t).lerp(d.lerp(b, t), t);
            (p.lerp(q, t), (q - p).normalize())
        })
        .collect()
}

fn clamp_axis() -> Vec3 {
    Vec3::new(0.61, -0.56, -0.58).normalize()
}

pub(super) fn socket(cast: &mut MeshBuilder, duct: &mut MeshBuilder, screws: &mut MeshBuilder) {
    let n = Vec3::new(-0.407, -0.909, -0.093).normalize();
    cast.tube(OUTLET - n * 0.026, OUTLET - n * 0.012, 0.0193, 0.0193, 6);
    cast.revolve(
        OUTLET,
        n,
        &[
            [-0.013, 0.],
            [-0.013, 0.019],
            [-0.006, 0.020],
            [-0.005, 0.0215],
            [0., 0.0215],
            [0.001, 0.020],
            [0.001, 0.0155],
            [0.005, 0.0155],
            [0.005, 0.],
        ],
        36,
    );
    let joint = curve(OUTLET, CLAMP, n * 0.0137, clamp_axis() * 0.0122, 24);
    let points: Vec<_> = joint.iter().map(|&(p, _)| p).collect();
    duct.conduit(&points, 0.0145, 32);
    band(screws, CLAMP, clamp_axis(), Z);
}

fn band(metal: &mut MeshBuilder, base: Vec3, n: Vec3, lug_dir: Vec3) {
    metal.revolve(
        base,
        n,
        &[
            [-0.0035, 0.0149],
            [-0.0035, 0.0169],
            [-0.003, 0.0175],
            [0.003, 0.0175],
            [0.0035, 0.0169],
            [0.0035, 0.0149],
            [-0.0035, 0.0149],
        ],
        32,
    );
    let u = n.cross(lug_dir).normalize();
    let v = u.cross(n);
    let lug = base + v * 0.017;
    metal.casting(lug, u * 0.0065, n * 0.0035, v * 0.0025, 0.0012);
    metal.tube(lug - u * 0.007, lug + u * 0.007, 0.0028, 0.0028, 12);
    metal.screw(lug + u * 0.007, u, 0.003, 0.7);
}

// Index the folds by distance along the bend. The control points lie
// at image landmarks, with uneven spacing around the two collars.
fn bellows(hose: &mut MeshBuilder, points: &[(Vec3, Vec3)]) {
    let mut distance = 0.;
    let mut tangent = Vec3::ZERO;
    let mut along = 0.;
    let mut rings = Vec::new();
    for pair in points.windows(2) {
        let &[(a, na), (b, nb)] = pair else { continue };
        let length = a.distance(b);
        while along <= distance + length {
            let t = (along - distance) / length;
            let p = a.lerp(b, t);
            let n = na.lerp(nb, t).normalize();
            tangent = (tangent - n * n.dot(tangent)).normalize_or(n.any_orthonormal_vector());
            let v = n.cross(tangent);
            let alpha = TAU * along / 0.0048;
            let r = 0.0153 - 0.00106 * alpha.cos() - 0.00018 * (alpha * 2.).cos();
            rings.push(
                (0..24)
                    .map(|i| {
                        let a = TAU * i as f32 / 24.;
                        p + (tangent * a.cos() + v * a.sin()) * r
                    })
                    .collect(),
            );
            along += 0.0008;
        }
        distance += length;
    }
    hose.loft(&rings, true, Inside::Axis);
}

pub(super) fn feed(hose: &mut MeshBuilder, duct: &mut MeshBuilder, screws: &mut MeshBuilder) {
    let end = Vec3::new(0.051, 0.364, -0.128);
    let n = Vec3::new(0., -1., 0.055).normalize();
    let bend = Vec3::new(0.026, 0.479, -0.127);
    let mid = Vec3::new(0.33, -1., -0.08).normalize();
    let mut points = curve(CLAMP, bend, clamp_axis() * 0.00855, mid * 0.0212, 32);
    points.extend(
        curve(bend, end, mid * 0.0268, n * 0.0531, 64)
            .into_iter()
            .skip(1),
    );
    bellows(hose, &points);
    band(screws, end, n, X);
    duct.revolve(
        end,
        n,
        &[
            [-0.001, 0.],
            [-0.001, 0.016],
            [0.006, 0.016],
            [0.007, 0.017],
            [0.012, 0.017],
            [0.013, 0.015],
            [0.016, 0.015],
            [0.016, 0.],
        ],
        32,
    );
    screws.casting(
        end + X * 0.007 - Z * 0.014 - Y * 0.003,
        X * 0.025,
        Y * 0.012,
        Z * 0.002,
        0.005,
    );
    screws.screw(end + X * 0.024 - Z * 0.012 - Y * 0.003, Z, 0.003, 1.66);
}

// The brighter sleeve is seen nearly end on from the port wing. The
// other photograph resolves both ferrules. The bend behind the sleeve
// is hidden and stays inboard of the moving pedal links.
pub(super) fn inlet(line: &mut MeshBuilder, metal: &mut MeshBuilder, mount: Vec3) {
    let axis = Vec3::new(0.367, 0.928, 0.069).normalize();
    let at = |s| mount + axis * s;
    line.revolve(
        mount,
        axis,
        &[
            [0.006, 0.],
            [0.006, 0.0072],
            [0.012, 0.0072],
            [0.014, 0.0056],
            [0.035, 0.0056],
            [0.036, 0.0062],
            [0.0405, 0.0062],
            [0.0405, 0.],
        ],
        24,
    );
    metal.revolve(
        mount,
        axis,
        &[
            [0.0401, 0.],
            [0.0401, 0.0063],
            [0.041, 0.0072],
            [0.0448, 0.0072],
            [0.0454, 0.0065],
            [0.046, 0.0065],
            [0.0466, 0.0072],
            [0.05, 0.0072],
            [0.05, 0.006],
            [0.058, 0.006],
            [0.058, 0.008],
            [0.0602, 0.008],
            [0.0614, 0.006],
            [0.062, 0.0055],
            [0.063, 0.004],
            [0.090, 0.004],
            [0.090, 0.],
        ],
        32,
    );
    metal.tube(at(0.04996), at(0.05814), 0.0087, 0.0087, 6);
    let joint = at(0.0898);
    let drop = joint + axis * 0.014 - Z * 0.023;
    let elbow = Vec3::new(0.076, 0.742, -0.158);
    let side = Vec3::new(0.0354, 0.699, -0.185);
    let mut samples = curve(joint, drop, axis * 0.010, -Z * 0.014, 10);
    samples.extend(
        curve(drop, elbow, -Z * 0.023, -Z * 0.014 - Y * 0.009, 10)
            .into_iter()
            .skip(1),
    );
    samples.extend(
        curve(elbow, side, -Z * 0.025 - Y * 0.016, -X * 0.024, 14)
            .into_iter()
            .skip(1),
    );
    let path = samples.iter().map(|v| v.0).collect::<Vec<_>>();
    line.conduit(&path, 0.00425, 16);
    line.tube(side - X * 0.00025, side + X * 0.0075, 0.008, 0.0062, 16);
}
