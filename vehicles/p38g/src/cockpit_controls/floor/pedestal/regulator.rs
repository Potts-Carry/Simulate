//! Both wing photographs resolve eight sectors at the centre of the
//! cap. The bends below the outlet and the cone under the handwheel
//! are inferred. The knob finish follows the Pioneer A-12 example.

use super::{
    CADMIUM, GRIP_BLACK, GRIP_WORN, Inside, KNOB_IVORY, MeshBuilder, P38Material, P38MeshPrim,
    P38PartRole, Vec3, X, Y, Z, fair_curve, fixed, mat,
};
use std::f32::consts::TAU;

const CAP: Vec3 = Vec3::new(0.0226, 0.599, -0.0633);
const OUTLET: Vec3 = Vec3::new(-0.004, 0.544, -0.091);
const CLAMP: Vec3 = Vec3::new(-0.0015, 0.517, -0.104);
const BYPASS: Vec3 = Vec3::new(0.042, 0.637, -0.051);
const PADDLE: Vec3 = Vec3::new(0.072, 0.573, -0.078);

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut body = MeshBuilder::new();
    let mut cast = MeshBuilder::new();
    let mut screws = MeshBuilder::new();
    let mut crown = MeshBuilder::new();
    let mut hose = MeshBuilder::new();
    housing(&mut body, &mut cast, &mut screws);
    thumbwheel(&mut crown, &mut body, &mut screws);
    let tab = diluter(&mut cast, &mut screws);
    socket(&mut cast, &mut body, &mut screws);
    feed(&mut hose, &mut body, &mut screws);
    let rubber = mat([0.205, 0.176, 0.125], 0., 0.68);
    let oxide = mat([0.33, 0.038, 0.022], 0.22, 0.19);
    vec![
        part("Regulator", GRIP_WORN, body),
        part("Couplings", CADMIUM, cast),
        part("Bypass", oxide, crown),
        part("Diluter", KNOB_IVORY, tab),
        part("Studs", super::WORN_STEEL, screws),
        part("Grid", GRIP_BLACK, slots()),
        part("RegulatorHose", rubber, hose),
    ]
}

fn part(name: &str, finish: P38Material, b: MeshBuilder) -> P38MeshPrim {
    fixed(
        &format!("/P38g/CockpitInterior/Pedestal/{name}"),
        P38PartRole::CabinInterior,
        finish,
        b,
    )
}

fn housing(shell: &mut MeshBuilder, cast: &mut MeshBuilder, screws: &mut MeshBuilder) {
    cast.revolve(
        CAP,
        Z,
        &[
            [-0.053, 0.],
            [-0.053, 0.037],
            [-0.049, 0.041],
            [-0.044, 0.041],
            [-0.041, 0.039],
            [-0.036, 0.041],
            [-0.022, 0.043],
            [-0.021, 0.0455],
            [-0.016, 0.0455],
            [-0.015, 0.043],
            [-0.015, 0.],
        ],
        56,
    );
    shell.revolve(
        CAP,
        Z,
        &[
            [-0.017, 0.0455],
            [-0.014, 0.046],
            [-0.012, 0.045],
            [-0.011, 0.0435],
            [-0.010, 0.0435],
            [-0.007, 0.041],
            [-0.005, 0.036],
            [-0.004, 0.029],
            [-0.001, 0.026],
            [0., 0.024],
            [-0.0004, 0.023],
            [-0.005, 0.022],
            [-0.005, 0.],
        ],
        72,
    );
    // A recessed spun sheet catches a separate reflection through each opening.
    cast.revolve(
        CAP,
        Z,
        &[
            [-0.0045, 0.023],
            [-0.0035, 0.022],
            [-0.0033, 0.021],
            [-0.0039, 0.019],
            [-0.0038, 0.016],
            [-0.002, 0.014],
            [-0.002, 0.012],
            [-0.0032, 0.010],
            [-0.0039, 0.008],
            [-0.0039, 0.0058],
            [-0.0039, 0.],
        ],
        56,
    );
    for (i, theta) in [1.64_f32, 2.853, 4.714, 5.59].into_iter().enumerate() {
        let (s, c) = theta.sin_cos();
        let axis = X * s + Y * c;
        let base = CAP + axis * 0.034 - Z * 0.0058;
        shell.tube(base, base + Z * 0.002, 0.0049, 0.0047, 24);
        screws.screw(
            base + Z * 0.002,
            Z,
            if i == 1 { 0.0038 } else { 0.0028 },
            theta * 3.,
        );
    }
    screws.screw(CAP + Z * 0.0013, Z, 0.0043, -0.37);
}

fn slots() -> MeshBuilder {
    let mut grid = MeshBuilder::new();
    grid.revolve(
        CAP,
        Z,
        &[
            [-0.005, 0.0069],
            [0., 0.0069],
            [0.0013, 0.006],
            [0.0013, 0.],
        ],
        32,
    );
    for i in 0..8 {
        let (s, c) = (TAU * i as f32 / 8.).sin_cos();
        let axis = X * s + Y * c;
        let side = Z.cross(axis);
        let rows = [
            (0.0056, 0.0022),
            (0.007, 0.0017),
            (0.009, 0.00155),
            (0.0175, 0.00175),
            (0.021, 0.002),
            (0.0227, 0.0031),
            (0.0236, 0.0045),
        ]
        .map(|(r, w)| {
            let at = CAP + axis * r;
            [
                (-1., -0.0038),
                (-1., -0.00075),
                (-0.79, -0.00008),
                (0., 0.00029),
                (0.79, -0.00008),
                (1., -0.00075),
                (1., -0.0038),
            ]
            .map(|(x, z)| at + side * (w * x) + Z * z)
            .to_vec()
        });
        grid.loft(&rows, false, Inside::Axis);
    }
    grid
}

fn thumbwheel(knob: &mut MeshBuilder, body: &mut MeshBuilder, metal: &mut MeshBuilder) {
    body.revolve(
        BYPASS,
        Z,
        &[
            [-0.052, 0.010],
            [-0.047, 0.014],
            [-0.019, 0.014],
            [-0.016, 0.013],
            [-0.015, 0.012],
            [-0.015, 0.],
        ],
        36,
    );
    metal.tube(BYPASS - Z * 0.016, BYPASS - Z * 0.013, 0.0125, 0.0125, 32);
    let steps = [
        (-0.013, 0.011, 0.0008),
        (-0.011, 0.014, 0.001),
        (-0.006, 0.015, 0.0015),
        (-0.004, 0.0145, 0.0015),
        (-0.001, 0.010, 0.0015),
        (0.002, 0.004, 0.00035),
        (0.0023, 0.0028, 0.),
    ];
    let rings = steps.map(|(z, r, d)| {
        (0..80)
            .map(|i| {
                let a = TAU * i as f32 / 80.;
                let w = r + ((8. * a).cos() - 1.) * d;
                BYPASS + Z * z + (X * a.cos() + Y * a.sin()) * w
            })
            .collect()
    });
    knob.loft(&rings, true, Inside::Axis);
    metal.screw(BYPASS + Z * 0.0022, Z, 0.0027, 0.84);
}

fn diluter(cast: &mut MeshBuilder, screws: &mut MeshBuilder) -> MeshBuilder {
    let pot = Vec3::new(0.0565, 0.558, -0.098);
    let axis = Vec3::new(0.66, -0.751, 0.).normalize();
    let lateral = Z.cross(axis);
    cast.tube(pot - axis * 0.020, pot - axis * 0.006, 0.012, 0.011, 6);
    cast.revolve(
        pot,
        axis,
        &[
            [-0.009, 0.008],
            [-0.003, 0.009],
            [0., 0.009],
            [0.002, 0.007],
            [0.002, 0.],
        ],
        32,
    );
    screws.screw(pot + axis * 0.002, axis, 0.004, 0.9);
    let pivot = pot - axis * 0.003;
    cast.tube(
        pivot - lateral * 0.010,
        pivot + lateral * 0.012,
        0.0065,
        0.0065,
        18,
    );
    screws.screw(pivot + lateral * 0.012, lateral, 0.0043, 0.41);
    screws.tube(
        pivot + lateral * 0.010,
        PADDLE - Z * 0.003,
        0.0033,
        0.0025,
        14,
    );
    let mut tab = MeshBuilder::new();
    let normal = (axis + Z * 0.38).normalize();
    let v = normal.cross(lateral);
    tab.casting(
        PADDLE,
        lateral * 0.0076,
        v * 0.0095,
        normal * 0.0034,
        0.0069,
    );
    tab
}

fn socket(cast: &mut MeshBuilder, duct: &mut MeshBuilder, screws: &mut MeshBuilder) {
    let n = Vec3::new(-0.407, -0.909, -0.093).normalize();
    cast.tube(OUTLET - n * 0.026, OUTLET - n * 0.012, 0.022, 0.022, 6);
    cast.revolve(
        OUTLET,
        n,
        &[
            [-0.013, 0.019],
            [-0.006, 0.020],
            [-0.005, 0.0215],
            [0., 0.0215],
            [0.001, 0.020],
            [0.001, 0.0155],
            [0.005, 0.0155],
        ],
        36,
    );
    let joint = fair_curve(
        &[
            OUTLET - n * 0.002,
            OUTLET + n * 0.008,
            Vec3::new(-0.008, 0.53, -0.095),
            CLAMP,
            CLAMP + Vec3::new(0.006, -0.007, -0.007),
        ],
        8,
    );
    duct.conduit(&joint, 0.0153, 28);
    band(
        screws,
        CLAMP + Vec3::new(0.004, -0.005, -0.005),
        Vec3::new(0.60, -0.554, -0.575).normalize(),
        Z,
    );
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
fn bellows(hose: &mut MeshBuilder, points: &[Vec3]) {
    let mut distance = 0.;
    let mut tangent = Vec3::ZERO;
    let mut along = 0.;
    let mut rings = Vec::new();
    for pair in points.windows(2) {
        let &[a, b] = pair else { continue };
        let n = (b - a).normalize();
        let length = a.distance(b);
        while along <= distance + length {
            let p = a + n * (along - distance);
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

fn feed(hose: &mut MeshBuilder, duct: &mut MeshBuilder, screws: &mut MeshBuilder) {
    let end = Vec3::new(0.051, 0.364, -0.128);
    let n = Vec3::new(0., -1., 0.055).normalize();
    let points = fair_curve(
        &[
            CLAMP + Vec3::new(0.003, -0.004, -0.004),
            Vec3::new(0.0172, 0.501, -0.123),
            Vec3::new(0.024, 0.483, -0.1268),
            Vec3::new(0.034, 0.456, -0.128),
            Vec3::new(0.045, 0.411, -0.131),
            Vec3::new(0.0495, 0.384, -0.130),
            end + n * 0.004,
        ],
        16,
    );
    bellows(hose, &points);
    band(screws, end, n, X);
    duct.revolve(
        end,
        n,
        &[
            [0., 0.016],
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
