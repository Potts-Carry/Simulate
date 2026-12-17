//! Measured endpoints on Z-4972 are (492,523), (494,543), and
//! (476,533) for the two knobs and centre fitting. Use the Detrola
//! pattern for the partly obscured tick fan. No serial is legible.

use super::{N, Receiver, U, V, Vec3, at};

pub(super) const PLUG: Vec3 = Vec3::new(-15.6, -18., 0.);
const DIAL: Vec3 = Vec3::new(14.4, -0.6, 0.);

pub(super) fn build(r: &mut Receiver) {
    let centre = at(DIAL.x, DIAL.y, 0.);
    let ring = 0.0403;
    r.plate.tube(centre, centre + N * 0.00072, ring, ring, 88);
    r.plate.tube(
        centre + N * 0.0007,
        centre + N * 0.00112,
        ring - 0.0007,
        ring - 0.0007,
        88,
    );
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            r.trim.screw(
                centre + U * x * 0.033 + V * y * 0.033,
                N,
                0.0025,
                0.7 * x + y,
            );
        }
    }
    scale(r, centre);
    tuner(r, centre);
    volume(r, at(43., -23.5, 0.));
    insert(r, at(12.25, -23., 0.));
    socket(r, at(PLUG.x, PLUG.y, 0.));
}

fn scale(r: &mut Receiver, centre: Vec3) {
    for k in -20..=20 {
        let (s, c) = (k as f32 * 0.0665).sin_cos();
        let radial = V * c + U * s;
        let tangent = U * c - V * s;
        let h = if k % 5 == 0 { 0.0032 } else { 0.0015 };
        let w = if k % 5 == 0 { 0.00055 } else { 0.00032 };
        let p = centre + N * 0.00126 + radial * (0.0324 - h);
        r.scale.slab(p, tangent * w, radial * h, N * 0.00015);
    }
}

fn tuner(r: &mut Receiver, p: Vec3) {
    r.plate.revolve(
        p,
        N,
        &[
            [0.001, 0.],
            [0.001, 0.0104],
            [0.0017, 0.011],
            [0.0025, 0.011],
            [0.003, 0.009],
            [0.0121, 0.0077],
            [0.0121, 0.],
        ],
        28,
    );
    r.grip.fluted(p + N * 0.0117, N, 0.009, 0.0072, 36);
    r.grip.revolve(
        p,
        N,
        &[
            [0.0185, 0.],
            [0.0185, 0.0081],
            [0.0193, 0.00845],
            [0.0201, 0.00785],
            [0.0206, 0.0072],
            [0.0209, 0.0045],
            [0.0209, 0.],
        ],
        34,
    );
    let along = (V - U * 0.125).normalize();
    let across = along.cross(N);
    r.grip.casting(
        p + N * 0.0209,
        along * 0.0078,
        across * 0.0019,
        N * 0.0014,
        0.0019,
    );
    let pointer = [
        (0.003, 0.004),
        (0.021, 0.002),
        (0.024, 0.),
        (0.021, -0.002),
        (0.003, -0.004),
    ];
    let blade = [0.004, 0.0054].map(|z| {
        pointer
            .iter()
            .map(|&(a, b)| p + N * z + along * a + across * b)
            .collect()
    });
    r.scale.loft(&blade, true, crate::mesh::Inside::Axis);
}

fn volume(r: &mut Receiver, p: Vec3) {
    r.plate.tube(p, p + N * 0.0031, 0.0093, 0.008, 6);
    r.plate
        .tube(p + N * 0.0029, p + N * 0.0124, 0.006, 0.0055, 24);
    r.grip.fluted(p + N * 0.0118, N, 0.00655, 0.0088, 27);
    r.grip.revolve(
        p,
        N,
        &[
            [0.0202, 0.],
            [0.0202, 0.006],
            [0.0214, 0.0059],
            [0.0221, 0.0051],
            [0.0223, 0.003],
            [0.0223, 0.],
        ],
        24,
    );
    r.plate.slab(
        p + V * 0.0033 + N * 0.02227,
        V * 0.0026,
        U * 0.00044,
        N * 0.00016,
    );
}

fn insert(r: &mut Receiver, p: Vec3) {
    r.trim.revolve(
        p,
        N,
        &[
            [0.001, 0.],
            [0.001, 0.0064],
            [0.0019, 0.0067],
            [0.003, 0.0058],
            [0.003, 0.],
        ],
        24,
    );
    r.plate
        .tube(p + N * 0.0024, p + N * 0.0036, 0.0052, 0.00465, 24);
    r.grip.screw(p + N * 0.00355, N, 0.0042, 0.56);
}

fn socket(r: &mut Receiver, p: Vec3) {
    r.plate
        .tube(p + N * 0.001, p + N * 0.003, 0.0087, 0.0087, 6);
    r.trim.revolve(
        p,
        N,
        &[
            [0.0025, 0.],
            [0.0025, 0.0064],
            [0.0037, 0.0064],
            [0.0045, 0.0058],
            [0.0045, 0.],
        ],
        22,
    );
    r.lead.revolve(
        p,
        N,
        &[
            [0.0039, 0.],
            [0.0039, 0.0055],
            [0.0057, 0.0064],
            [0.021, 0.0061],
            [0.024, 0.0059],
            [0.025, 0.0046],
            [0.034, 0.0041],
            [0.035, 0.003],
            [0.035, 0.],
        ],
        26,
    );
    r.lead.fluted(p + N * 0.009, N, 0.00775, 0.0095, 32);
    r.trim
        .tube(p + N * 0.023, p + N * 0.0248, 0.0062, 0.0061, 24);
    for k in 0..4 {
        let s = p + N * (0.026 + k as f32 * 0.002);
        r.lead.tube(s, s + N * 0.001, 0.005, 0.0048, 18);
    }
}
