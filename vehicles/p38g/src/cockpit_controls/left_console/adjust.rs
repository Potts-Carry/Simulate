//! The friction drum and propeller vernier have separate axes (T.O.
//! 01-75FB-1 Fig. 6). The two wing views separate the offset of the
//! drum from the diameter of its face. The vernier is seen end-on
//! from the right only, so the length of the spindle is estimated.

use super::{ALONG, Housing, VERTICAL, Vec3, X, Y};

pub(super) fn controls(h: &mut Housing) {
    bracket(h);
    friction(h);
    vernier(h);
    release(h);
}

fn friction(h: &mut Housing) {
    let axis = Vec3::new(-0.307, 0.3978, 0.1833);
    h.enamel.revolve(
        axis,
        X,
        &[
            [0., 0.],
            [0., 0.0358],
            [0.002, 0.0363],
            [0.0033, 0.0358],
            [0.0041, 0.0321],
            [0.0078, 0.031],
            [0.0088, 0.029],
            [0.0088, 0.023],
            [0.0125, 0.020],
            [0.0125, 0.],
        ],
        64,
    );
    h.plated.revolve(
        axis,
        X,
        &[
            [0.0035, 0.033],
            [0.0038, 0.0338],
            [0.0049, 0.0334],
            [0.0054, 0.031],
            [0.0054, 0.0307],
            [0.0035, 0.0307],
            [0.0035, 0.033],
        ],
        60,
    );
    h.plated
        .tube(axis + X * 0.011, axis + X * 0.015, 0.019, 0.024, 48);
    h.rubber.fluted(axis + X * 0.013, X, 0.0273, 0.010, 72);
    h.plated.revolve(
        axis,
        X,
        &[
            [0.0218, 0.026],
            [0.0227, 0.0262],
            [0.0237, 0.0257],
            [0.0241, 0.025],
            [0.0241, 0.0238],
            [0.0218, 0.0238],
            [0.0218, 0.026],
        ],
        64,
    );
    h.shell
        .tube(axis + X * 0.0228, axis + X * 0.0242, 0.0246, 0.024, 64);
}

fn vernier(h: &mut Housing) {
    let axis = Vec3::new(-0.307, 0.420, 0.135);
    h.enamel.tube(axis, axis + X * 0.004, 0.0198, 0.0194, 44);
    for s in [-1., 1.] {
        let c = axis + Y * (s * 0.0188);
        h.enamel.tube(c, c + X * 0.004, 0.006, 0.0058, 20);
        h.plated.screw(c + X * 0.004, X, 0.0032, 1.35 * s);
    }
    h.plated.revolve(
        axis,
        X,
        &[
            [0.0039, 0.],
            [0.0039, 0.0138],
            [0.005, 0.0138],
            [0.0065, 0.012],
            [0.0065, 0.008],
            [0.0085, 0.0077],
            [0.0095, 0.0063],
            [0.017, 0.0063],
            [0.019, 0.010],
            [0.0205, 0.010],
            [0.0205, 0.],
        ],
        36,
    );
    h.rubber.fluted(axis + X * 0.019, X, 0.0176, 0.0075, 48);
    h.shell.revolve(
        axis,
        X,
        &[
            [0.0256, 0.],
            [0.0256, 0.0164],
            [0.0264, 0.0167],
            [0.027, 0.0163],
            [0.027, 0.],
        ],
        48,
    );
}

fn release(h: &mut Housing) {
    let p = Vec3::new(-0.307, 0.371, 0.0245);
    let bar = Vec3::new(-0.3055, 0.3915, 0.0508);
    h.enamel
        .casting(bar, ALONG * 0.0418, VERTICAL * 0.0096, X * 0.0016, 0.0025);
    h.shell.casting(
        bar + X * 0.00155,
        ALONG * 0.0408,
        VERTICAL * 0.0083,
        X * 0.00065,
        0.002,
    );
    for s in [-1., 1.] {
        let base = bar + ALONG * (s * 0.0326) + X * 0.0022;
        h.enamel.tube(base, base + X * 0.0008, 0.0049, 0.0049, 20);
        h.plated.screw(base + X * 0.0008, X, 0.0039, 0.44 * s);
    }
    let boss = bar - VERTICAL * 0.0186 - ALONG * 0.016;
    h.enamel
        .casting(boss, ALONG * 0.0218, VERTICAL * 0.0096, X * 0.0017, 0.003);
    h.plated.tube(
        boss - ALONG * 0.0245,
        boss + ALONG * 0.022,
        0.002,
        0.002,
        12,
    );
    h.enamel.tube(p, p + X * 0.0055, 0.0178, 0.017, 40);
    h.plated.revolve(
        p,
        X,
        &[
            [0.005, 0.],
            [0.005, 0.014],
            [0.0068, 0.0135],
            [0.0068, 0.008],
            [0.0081, 0.0067],
            [0.0138, 0.0067],
            [0.0152, 0.009],
            [0.0165, 0.009],
            [0.0165, 0.],
        ],
        32,
    );
    h.ivory.revolve(
        p,
        X,
        &[
            [0.014, 0.],
            [0.014, 0.0095],
            [0.015, 0.015],
            [0.016, 0.0178],
            [0.0175, 0.019],
            [0.020, 0.019],
            [0.021, 0.0186],
            [0.0214, 0.0176],
            [0.0214, 0.],
        ],
        56,
    );
}

// The black cheek under the two dials has a narrow lower end and a
// straight inclined edge. Keep the outline clear of the rear binding.
fn bracket(h: &mut Housing) {
    let edge = [
        [0.382, 0.160],
        [0.413, 0.165],
        [0.461, 0.162],
        [0.462, 0.153],
        [0.457, 0.139],
        [0.430, 0.106],
        [0.418, 0.099],
        [0.410, 0.098],
        [0.402, 0.100],
        [0.398, 0.106],
        [0.392, 0.126],
    ];
    h.enamel.folded_channel(
        &[-0.3069, -0.3051].map(|x| edge.map(|[y, z]| Vec3::new(x, y, z)).to_vec()),
    );
    for (y, z) in [(0.455, 0.155), (0.406, 0.111)] {
        let base = Vec3::new(-0.3051, y, z);
        h.plated.screw(base, X, 0.0034, 82. * y);
    }
}
